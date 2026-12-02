// Ported from ardia apps/browser/src/components/window/ProfileSwipe.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profile swipe area over the sidebar of the browser window (issue #584): the native `SwipeArea` of
//! `ProfileSwipeArea` (`ProfileSwipe.tsx:22-63`), with its `nativePager` from `usePagerNativeConfig`
//! (`profilePager.ts:209-223`). A swipe steps the pager one profile; when the pager settles on another profile, the
//! window shows that profile, as `ProfilePager.commitNative` (`profilePager.ts:83-95`) pages the window.
//!
//! Changes from Ardia:
//! - The profile order is the loaded data profiles of the registry, by name; Ria has no `profileOrder` store yet.
//! - The pager is configured again each time a data profile loads ([`refresh`]), as the profile order changes.
//! - The area covers the default sidebar width. shortcut: a resized sidebar keeps the default area, upgrade when the
//!   window layout reaches the host.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, Message};
use objc2_app_kit::NSAutoresizingMaskOptions;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use ria_engine::domains::data::profiles::profile_name_of_directory_name;
use ria_state::shared::window_layout::DEFAULT_SIDEBAR_WIDTH;
use serde_json::Value;

use super::system_signals;
use crate::core::bindings::Window;
use crate::core::profiles::engine_profile;
use crate::swipe::pager_config::PagerConfig;
use crate::swipe::swipe_area::SwipeArea;

/// The pager key of `window`: `ProfileSwipeArea` keys the pager by window ID.
pub fn pager_key(window: &Window) -> String {
    format!("window-{}", window.window().windowNumber())
}

thread_local! {
    /// The profile swipe areas and their windows, for [`refresh`].
    static AREAS: RefCell<Vec<(Weak<SwipeArea>, Weak<Window>)>> = RefCell::default();
}

/// Configures each profile swipe area again; call when a data profile loads.
pub fn refresh() {
    let areas = AREAS.with_borrow_mut(|areas| {
        areas.retain(|(area, window)| area.load().is_some() && window.load().is_some());
        areas
            .iter()
            .filter_map(|(area, window)| Some((area.load()?, window.load()?)))
            .collect::<Vec<_>>()
    });
    for (area, window) in areas {
        configure(&area, &window);
    }
}

/// Adds the profile swipe area over the sidebar of `window`.
pub fn add(mtm: MainThreadMarker, window: &Window) {
    let host = window.host_view();
    let height = host.bounds().size.height;
    let frame = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(DEFAULT_SIDEBAR_WIDTH, height),
    );
    let area = SwipeArea::new(mtm, frame);
    area.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
    configure(&area, window);
    let weak_window = Weak::from_retained(&window.retain());
    let weak_area = Weak::from_retained(&area);
    area.set_events(Some(Rc::new(move |name, event: Value| {
        let (Some(window), Some(area)) = (weak_window.load(), weak_area.load()) else {
            return;
        };
        match (name, event["phase"].as_str()) {
            // `onSwipe` (`ProfileSwipe.tsx:33-41`): a flick steps the pager one profile.
            ("onSwipe", Some("swipe")) => {
                if let Some(pager) = area.pager() {
                    let delta = if event["direction"] == "back" { -1 } else { 1 };
                    pager.borrow_mut().step(delta, false, None);
                }
            }
            ("onPagerState", _) => {
                if let Some(id) = event["profileId"].as_str() {
                    show_profile(&window, id);
                }
            }
            _ => {}
        }
    })));
    host.addSubview(&area);
    AREAS.with_borrow_mut(|areas| {
        areas.push((
            Weak::from_retained(&area),
            Weak::from_retained(&window.retain()),
        ))
    });
}

/// `usePagerNativeConfig`: the profile order, the index of the window's profile in it, and the pager key.
fn configure(area: &SwipeArea, window: &Window) {
    let Some(signals) = system_signals::current() else {
        return;
    };
    // The launch profile is the engine's default one, which the registry has not loaded, so it joins the order here.
    let Some(active) = window
        .active_profile()
        .filter(|profile| !profile.off_the_record())
    else {
        // `usePagerNativeConfig` gives no pager to a private window.
        return area.configure_pager(None);
    };
    let path = active.path().to_string();
    let directory = std::path::Path::new(&path).file_name().unwrap_or_default();
    let shown = profile_name_of_directory_name(&directory.to_string_lossy());
    let mut order = signals.profiles().loaded_data_profile_names();
    if !order.contains(&shown) {
        order.push(shown.clone());
    }
    order.sort();
    let selected = order
        .iter()
        .position(|name| *name == shown)
        .unwrap_or_default();
    let ivars = area.ivars();
    let multiple = order.len() > 1;
    ivars.can_swipe_back.set(selected > 0);
    ivars.can_swipe_forward.set(selected + 1 < order.len());
    ivars.tracks_unavailable_directions.set(multiple);
    ivars.is_pager.set(multiple);
    area.configure_pager(Some(&PagerConfig {
        key: pager_key(window),
        selected: selected as i64,
        count: order.len() as i64,
        order: Some(order),
        ..PagerConfig::default()
    }));
}

/// `commitNative`: the window shows the profile `id` once the pager settled on it.
fn show_profile(window: &Window, id: &str) {
    let Some(signals) = system_signals::current() else {
        return;
    };
    let window: Retained<Window> = window.retain();
    signals.profiles().with_profile(id, move |profile| {
        let Some(profile) = profile.as_ref().and_then(engine_profile) else {
            return;
        };
        if window
            .active_profile()
            .is_none_or(|active| !std::ptr::eq(&*active, &*profile))
        {
            window.set_active_profile(Some(&profile));
        }
    });
}
