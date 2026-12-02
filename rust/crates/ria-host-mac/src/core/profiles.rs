// Ported from ardia packages/ardiacore/ios/ArdiaProfiles.mm at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The `ArdiaCoreEngine` and `ArdiaCoreProfile` side of the profile registry: `ria-engine`'s `ProfileRegistry` holds
//! the names, and these types reach the running engine for it.
//!
//! Changes from Ardia: the registry reads the engine through `CoreEngine`; with no running engine, a load gets no
//! profile and a delete fails, as `ArdiaHost` does when `ArdiaCoreEngine.sharedEngine` is nil.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_foundation::NSString;
use ria_engine::domains::data::host::{CoreEngine, CoreProfile, Profile as RegistryProfile};

use super::bindings::{Engine, Profile};

/// One `ArdiaCoreProfile` of the engine.
pub struct MacProfile(pub Retained<Profile>);

/// The engine profile behind a registry profile.
pub fn engine_profile(profile: &RegistryProfile) -> Option<Retained<Profile>> {
    (&**profile as &dyn Any)
        .downcast_ref::<MacProfile>()
        .map(|mac| mac.0.clone())
}

fn wrap(profile: Option<Retained<Profile>>) -> Option<RegistryProfile> {
    profile.map(|profile| Rc::new(MacProfile(profile)) as RegistryProfile)
}

/// The engine completions are `Fn`; each registry completion runs once.
fn once<T>(done: Box<dyn FnOnce(T)>) -> impl Fn(T) {
    let done = RefCell::new(Some(done));
    move |value| {
        if let Some(done) = done.take() {
            done(value);
        }
    }
}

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
        self.0
            .fetch_icon(&NSString::from_str(url), max_bytes, once(done));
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

/// `ArdiaCoreEngine.sharedEngine` for the registry.
pub struct MacEngine;

impl CoreEngine for MacEngine {
    fn default_profile(&self) -> Option<RegistryProfile> {
        wrap(Engine::shared().map(|engine| engine.default_profile()))
    }
    fn load_profile(&self, directory: &str, done: Box<dyn FnOnce(Option<RegistryProfile>)>) {
        let Some(engine) = Engine::shared() else {
            return done(None);
        };
        let done = once(done);
        engine.load_profile(&NSString::from_str(directory), move |profile| {
            done(wrap(profile))
        });
    }
    fn off_the_record_profile_for(
        &self,
        base: &RegistryProfile,
        done: Box<dyn FnOnce(Option<RegistryProfile>, Option<String>)>,
    ) {
        let (Some(engine), Some(base)) = (Engine::shared(), engine_profile(base)) else {
            return done(None, Some("the engine is not running".into()));
        };
        let done = once(Box::new(move |(profile, error)| done(wrap(profile), error))
            as Box<dyn FnOnce((Option<Retained<Profile>>, Option<String>))>);
        engine.off_the_record_profile_for(&base, move |profile, error| done((profile, error)));
    }
    fn release_profile(&self, profile: &RegistryProfile) {
        if let (Some(engine), Some(profile)) = (Engine::shared(), engine_profile(profile)) {
            engine.release_profile(&profile);
        }
    }
    fn delete_profile(&self, profile: &RegistryProfile, done: Box<dyn FnOnce(bool)>) {
        let (Some(engine), Some(profile)) = (Engine::shared(), engine_profile(profile)) else {
            return done(false);
        };
        let done = once(done);
        engine.delete_profile(
            &profile,
            Some(&RcBlock::new(move |deleted: Bool| done(deleted.as_bool()))),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn an_engine_completion_that_fires_twice_settles_once() {
        let count = Rc::new(Cell::new(0));
        let seen = count.clone();
        let done = once(Box::new(move |deleted: bool| {
            assert!(deleted);
            seen.set(seen.get() + 1);
        }));
        done(true);
        done(true);
        assert_eq!(count.get(), 1);
    }
}
