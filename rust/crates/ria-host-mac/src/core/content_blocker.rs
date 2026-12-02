// Ported from ardia packages/ardiacore/ios/ArdiaContentBlockerCalls.mm at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// The tab delegate also uses ArdiaContentBlockerPage.mm.

//! The Mac host of the content blocker (issue #558): [`BlockerHost`] and [`ExtensionScripts`] over `ArdiaCore.h`, and
//! the one [`ContentBlocker`] of the app. The launch adds each loaded profile with [`profile_loaded`]; the app reaches
//! the blocker with [`blocker`] and its changes with [`on_change`].
//!
//! Changes from Ardia:
//! - A profile is keyed by its profile name (`""` for `Default`, `<id>` for `Profile <id>`), as the session file keys it.
//! - `did_change` and `emit` go to the [`on_change`] listeners of the app; Ria has no `ArdiaContentBlockerDidChange`
//!   observer.
//! - Ria loads no profile other than the launch profile yet, so `with_profile` answers from the loaded ones only.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, DefinedClass, Message, class, define_class, msg_send};
use objc2_foundation::{NSBundle, NSPoint, NSRect, NSSize, NSString};
use ria_engine::call::main_queue;
use ria_engine::domains::data::content_blocker::{BlockerHost, ContentBlocker};
use ria_engine::domains::data::content_blocker_page::{
    ExtensionScripts, ExtensionTab, PageDelegate,
};
use ria_engine::domains::data::host::{CoreProfile, Profile};
use serde_json::Value;

use crate::core::bindings::{Profile as NativeProfile, Tab, Window};

type Listener = Rc<dyn Fn(&str, &Value)>;

thread_local! {
    static BLOCKER: RefCell<Option<(ContentBlocker, Rc<MacHost>)>> = const { RefCell::new(None) };
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
}

/// The content blocker of the app, once a profile has loaded.
pub fn blocker() -> Option<ContentBlocker> {
    BLOCKER.with_borrow(|b| b.as_ref().map(|(blocker, _)| blocker.clone()))
}

/// Run `listener` for each change of the blocker (`ArdiaContentBlockerDidChange` and its events).
pub fn on_change(listener: impl Fn(&str, &Value) + 'static) {
    LISTENERS.with_borrow_mut(|l| l.push(Rc::new(listener)));
}

/// `ardia_host::LoadContentBlocker`: add `profile` under `name` and load uBlock Origin into it. The first call makes
/// the blocker; `data_directory` is the data folder of the app.
pub fn profile_loaded(name: &str, profile: &NativeProfile, data_directory: PathBuf) {
    let blocker = BLOCKER.with_borrow_mut(|b| {
        let (blocker, host) = b.get_or_insert_with(|| {
            let host = Rc::new(MacHost {
                profiles: RefCell::default(),
                data_directory,
                start: Instant::now(),
            });
            let scripts = Rc::new(MacScripts {
                host: host.clone(),
                windows: RefCell::default(),
            });
            let blocker = ContentBlocker::new(host.clone(), scripts);
            blocker.prepare();
            (blocker, host)
        });
        let wrapped = Rc::new(MacProfile(profile.retain()));
        host.profiles.borrow_mut().insert(name.to_owned(), wrapped);
        blocker.clone()
    });
    blocker.load(name);
}

fn notify(name: &str, data: &Value) {
    for listener in LISTENERS.with_borrow(Clone::clone) {
        listener(name, data);
    }
}

/// `ArdiaCoreProfile` as the data domains see it.
struct MacProfile(Retained<NativeProfile>);

impl CoreProfile for MacProfile {
    fn path(&self) -> String {
        self.0.path().to_string()
    }
    fn directory_name(&self) -> String {
        self.0.name().to_string()
    }
    fn off_the_record(&self) -> bool {
        self.0.off_the_record()
    }
    fn destroyed(&self) -> bool {
        self.0.destroyed()
    }
    fn fetch_icon(&self, url: &str, max_bytes: usize, done: Box<dyn FnOnce(Option<Vec<u8>>)>) {
        let done = Cell::new(Some(done));
        self.0
            .fetch_icon(&NSString::from_str(url), max_bytes, move |bytes| {
                if let Some(done) = done.take() {
                    done(bytes);
                }
            });
    }
    fn load_component_extension(&self, path: &str) -> String {
        self.0
            .load_component_extension(&NSString::from_str(path))
            .map(|id| id.to_string())
            .unwrap_or_default()
    }
    fn hold_navigations_until_rulesets_of(&self, extension_id: &str) {
        self.0
            .hold_navigations_until_rulesets_of(&NSString::from_str(extension_id));
    }
    fn release_navigation_hold_ready(&self) {
        self.0.release_navigation_hold_ready();
    }
    fn release_navigation_hold(&self, reason: &str) {
        self.0.release_navigation_hold(&NSString::from_str(reason));
    }
}

struct MacHost {
    profiles: RefCell<HashMap<String, Rc<MacProfile>>>,
    data_directory: PathBuf,
    start: Instant,
}

impl BlockerHost for MacHost {
    fn is_started(&self) -> bool {
        true
    }
    fn loaded_profile(&self, name: &str) -> Option<Profile> {
        self.profiles
            .borrow()
            .get(name)
            .filter(|p| !p.destroyed())
            .cloned()
            .map(|p| p as Profile)
    }
    fn is_deleted_profile(&self, _: &str) -> bool {
        false
    }
    fn is_private_profile(&self, name: &str) -> bool {
        ria_engine::domains::data::profiles::is_private_session_id(name)
    }
    fn with_profile(&self, name: &str, done: Box<dyn FnOnce(Option<Profile>)>) {
        done(self.loaded_profile(name));
    }
    fn resource_path(&self) -> Option<PathBuf> {
        NSBundle::mainBundle()
            .resourcePath()
            .map(|path| PathBuf::from(path.to_string()))
    }
    fn data_directory(&self) -> PathBuf {
        self.data_directory.clone()
    }
    fn unload_component_extension(&self, profile: &Profile, extension_id: &str) {
        if let Some(native) = self.native_of(profile) {
            native.unload_component_extension(&NSString::from_str(extension_id));
        }
    }
    fn did_change(&self, change: Value) {
        notify("contentBlocker.didChange", &change);
    }
    fn emit(&self, name: &str, data: Value) {
        notify(name, &data);
    }
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
    fn after(&self, delay: Duration, work: Box<dyn FnOnce()>) {
        main_queue::after(delay, work);
    }
    fn post(&self, work: Box<dyn FnOnce()>) {
        main_queue::post(work);
    }
}

impl MacHost {
    /// The native profile of a profile that this host gave out.
    fn native_of(&self, profile: &Profile) -> Option<Retained<NativeProfile>> {
        let profiles = self.profiles.borrow();
        let found = profiles
            .values()
            .find(|p| std::ptr::addr_eq(Rc::as_ptr(p), Rc::as_ptr(profile)))?;
        Some(found.0.clone())
    }
}

/// The hidden internal windows of the pages, one for each window key (`PageWindows`).
struct MacScripts {
    host: Rc<MacHost>,
    windows: RefCell<HashMap<String, Retained<Window>>>,
}

impl ExtensionScripts for MacScripts {
    fn open_tab(
        &self,
        window_key: &str,
        profile: &Profile,
        url: &str,
    ) -> Option<Rc<dyn ExtensionTab>> {
        let native = self.host.native_of(profile)?;
        let window = self
            .windows
            .borrow_mut()
            .entry(window_key.to_owned())
            .or_insert_with(|| {
                let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(400.0, 300.0));
                // SAFETY: `ArdiaCoreWindow` is in the loaded framework; `initWithContentRect:` is its initializer.
                let window: Retained<Window> = unsafe {
                    Window::init_with_content_rect(msg_send![class!(ArdiaCoreWindow), alloc], rect)
                };
                window.set_internal(true);
                window
            })
            .clone();
        window.prepare_profile(&native);
        let tab = window.open_tab(&NSString::from_str(url), &native, true);
        Some(Rc::new(MacTab {
            tab,
            delegate: RefCell::default(),
        }))
    }
}

/// `ArdiaCoreTab` as a hidden page uses it. It keeps its delegate, which the tab holds weakly.
struct MacTab {
    tab: Retained<Tab>,
    delegate: RefCell<Option<Retained<TabDelegate>>>,
}

impl ExtensionTab for MacTab {
    fn url(&self) -> String {
        self.tab.url().to_string()
    }
    fn loading(&self) -> bool {
        self.tab.loading()
    }
    fn closed(&self) -> bool {
        self.tab.closed()
    }
    fn set_delegate(&self, delegate: PageDelegate) {
        let delegate = TabDelegate::new(delegate);
        // SAFETY: `TabDelegate` answers the `ArdiaCoreTabDelegate` methods that a hidden page needs; `self` keeps it.
        let object: &AnyObject = &delegate;
        unsafe { self.tab.set_delegate(Some(object)) };
        *self.delegate.borrow_mut() = Some(delegate);
    }
    fn evaluate(&self, script: &str, done: Box<dyn FnOnce(String)>) {
        let done = Cell::new(Some(done));
        self.tab.evaluate(&NSString::from_str(script), move |json| {
            if let Some(done) = done.take() {
                done(json.unwrap_or_default());
            }
        });
    }
    fn close_now(&self) {
        self.tab.close_now();
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "RiaContentBlockerTabDelegate"]
    #[ivars = PageDelegate]
    struct TabDelegate;

    impl TabDelegate {
        #[unsafe(method(tabDidChangeLoading:))]
        fn loading_changed(&self, _tab: &Tab) {
            self.ivars().did_change_loading();
        }

        #[unsafe(method(tabDidChangeURL:))]
        fn url_changed(&self, _tab: &Tab) {
            self.ivars().did_change_url();
        }

        #[unsafe(method(tabDidCommitDocument:))]
        fn document_committed(&self, _tab: &Tab) {
            self.ivars().did_commit_document();
        }

        #[unsafe(method(tabWillClose:))]
        fn will_close(&self, _tab: &Tab) {
            self.ivars().will_close();
        }
    }
);

impl TabDelegate {
    fn new(page: PageDelegate) -> Retained<Self> {
        let this = Self::alloc().set_ivars(page);
        // SAFETY: ivars are set and NSObject's initializer takes no arguments.
        unsafe { msg_send![super(this), init] }
    }
}
