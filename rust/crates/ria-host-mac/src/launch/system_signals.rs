// Ported from ardia packages/shell/ios/SystemSignalsModule.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The product host of the `ArdiaSystemSignals` functions that reach the download mover:
//! `setApprovedDownloadFolders` and `moveCompletedDownload` (`SystemSignalsModule.swift:100-108`), which JS calls at
//! `decideHooks.ts:116`.
//!
//! Changes from Ardia:
//! - Ardia has an Expo module that JS calls. Ria has no page layer yet, so [`SystemSignals::call`] takes the
//!   function name and its positional arguments as JSON, as the module bridge would pass them. No page layer calls it until issue 101.
//! - `ArdiaEvents.emit` has no consumer in the app yet. [`ProductHost::emit`] hands each event to the emit
//!   callback that the launch gives to [`SystemSignals::start`].
//! - `ACFieldTiming.setEnabled` goes through the same entry and reaches `ardia_page_hooks::set_field_timing`.
//! - The other module functions (`watchIdle`, `holdsIncomingLinks`, ...) are not here; each answers `Err`.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use ria_engine::call::{ActionQueue, Engine as CallEngine, main_queue};
use ria_engine::domains::data::host::{EventSink, ProfileLoadHooks};
use ria_engine::domains::data::profiles::{ProfileRegistry, original_profile_name};
use serde_json::Value;

use crate::core::bindings::Profile;
use crate::core::profiles::{MacEngine, engine_profile};
use crate::core::services::{Reply, ServiceHost, Services};
use crate::tabs::ardia_page_hooks::set_field_timing;

thread_local! {
    static CURRENT: RefCell<Option<Rc<SystemSignals>>> = const { RefCell::new(None) };
}

/// The running app's system-signals host, after `engineDidStart` and before `engineWillShutDown`.
pub fn current() -> Option<Rc<SystemSignals>> {
    CURRENT.with_borrow(Clone::clone)
}

type Emit = Rc<dyn Fn(&str, Value)>;

/// `ArdiaEvents emit:data:` for the registry.
struct Events(Emit);

impl EventSink for Events {
    fn emit(&self, name: &str, data: Value) {
        (self.0)(name, data);
    }
}

/// `WithProfile`'s load step (`ArdiaProfiles.mm`): a loaded data profile starts its download feed.
struct LoadHooks;

impl ProfileLoadHooks for LoadHooks {
    fn profile_loaded(&self, name: &str) {
        if let Some(signals) = current() {
            signals.watch_downloads(name);
            super::profile_swipe::refresh();
        }
    }
}

/// What `ArdiaServices` reads from the rest of the host, for the app: the profile registry; no app tabs yet.
struct ProductHost {
    emit: Emit,
    profiles: ProfileRegistry,
}

impl ServiceHost for ProductHost {
    fn is_private(&self, profile: &str) -> bool {
        self.profiles.is_private_profile(profile)
    }
    fn original_name(&self, profile: &str) -> String {
        original_profile_name(profile)
    }
    fn with_profile(&self, name: &str, done: Box<dyn FnOnce(Option<Retained<Profile>>)>) {
        self.profiles.with_profile(name, move |profile| {
            done(profile.as_ref().and_then(engine_profile))
        });
    }
    fn emit(&self, topic: &str, data: Value) {
        (self.emit)(topic, data);
    }
    fn app_tab_ids(&self, _chrome_tab_id: i64) -> Vec<Value> {
        Vec::new()
    }
    fn forget_early_window_pictures(&self) {}
}

pub struct SystemSignals {
    services: Services,
    profiles: ProfileRegistry,
}

impl SystemSignals {
    /// Call on `engineDidStart`, on the main thread. Makes the call engine and the services, and starts the
    /// `downloads.changed` feed that the mover reads.
    pub(super) fn start(emit: Emit) {
        let queue = ActionQueue::new();
        let weak = Rc::downgrade(&queue);
        queue.set_waker(move || {
            let weak = weak.clone();
            main_queue::post(Box::new(move || _ = weak.upgrade().map(|q| q.drain())));
        });
        let engine = CallEngine::new(queue);
        engine.did_start();
        let profiles = ProfileRegistry::new(Rc::new(MacEngine), Rc::new(Events(emit.clone())));
        profiles.set_load_hooks(Rc::new(LoadHooks));
        let services = Services::new(
            engine,
            Rc::new(ProductHost {
                emit,
                profiles: profiles.clone(),
            }),
        );
        services.watch_download_events();
        CURRENT.set(Some(Rc::new(Self { services, profiles })));
    }

    /// Call on `engineWillShutDown`.
    pub(super) fn stop() {
        CURRENT.set(None);
    }

    /// `ArdiaServices watchDownloads:` for a loaded profile: emits its listed downloads and starts its events.
    pub(super) fn watch_downloads(&self, profile: &str) {
        self.services.watch_downloads(profile);
    }

    /// `ardia_host::LoadedProfiles`: the engine profiles of the loaded registry profiles.
    pub fn loaded_profiles(&self) -> Vec<Retained<Profile>> {
        self.profiles
            .loaded_profiles()
            .iter()
            .filter_map(engine_profile)
            .collect()
    }

    /// The profile registry of the app (`ArdiaHost` profile load, delete and release).
    pub fn profiles(&self) -> &ProfileRegistry {
        &self.profiles
    }

    /// The engine call layer of the app: the one whose event sink is live.
    pub fn engine(&self) -> &CallEngine {
        self.services.engine()
    }

    /// One function of the module. `args` is the positional argument array of the JS call. `reply` runs once: the
    /// synchronous function `setApprovedDownloadFolders` answers `null` at once.
    pub fn call(&self, name: &str, args: &Value, reply: Reply) {
        match (name, args.as_array().map(Vec::as_slice)) {
            ("setApprovedDownloadFolders", Some([folders])) => match strings(folders) {
                Some(folders) => {
                    self.services.set_approved_download_folders(&folders);
                    reply(Ok(Value::Null));
                }
                None => reply(Err("folders must be an array of strings".into())),
            },
            ("moveCompletedDownload", Some([Value::String(path), Value::String(folder)])) => {
                self.services.move_completed_download(path, folder, reply);
            }
            // `ACFieldTiming.setEnabled` (`ArdiaFieldTiming.mm:109`), a React Native module in Ardia.
            ("ACFieldTiming.setEnabled", Some([Value::Bool(on)])) => {
                set_field_timing(*on);
                reply(Ok(Value::Null));
            }
            (
                "setApprovedDownloadFolders" | "moveCompletedDownload" | "ACFieldTiming.setEnabled",
                _,
            ) => {
                reply(Err(format!("{name}: bad arguments")));
            }
            _ => reply(Err(format!("{name}: not a system signal of this host"))),
        }
    }
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|v| v.as_str().map(str::to_owned))
        .collect()
}
