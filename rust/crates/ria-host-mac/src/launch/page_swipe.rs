// Ported from ardia apps/browser/src/components/window/SwipeOverlay.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The swipe area over each page view (issue #575): the native `SwipeArea` of `SwipeOverlay.tsx:235-242`, whose
//! `onSwipe` goes back or forward in the tab's history. Adding the area registers it with `ardia_swipe`, which
//! installs the scroll and swipe event monitor.
//!
//! Changes from Ardia: the navigation follows the rule of `SwipeOverlay.tsx` here: a swipe that travels one
//! `SWIPE_UNIT` is confirmed and navigates on lift, a flick navigates at once. The capsule of
//! `ria_ui::window::swipe::overlay` gets each event and draws in the overlay layer above the page (issue #579); it
//! shows no history list.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, Message};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView, NSWindow};
use ria_surface::WindowHost as Surface;
use ria_ui::window::swipe::motion::swipe_progress;
use ria_ui::window::swipe::overlay::NativeSwipe;
use ria_ui::window::swipe::{Direction, Phase, SwipeEvent};
use serde_json::Value;

use super::host_launch::after;
use super::strip_layer::{BROWSERS, ChromeState};
use crate::core::bindings::Tab;
use crate::swipe::swipe_area::SwipeArea;

/// How long the capsule stays after the fingers lift: the flick delay and the dismiss fade.
const CAPSULE_FADE: Duration = Duration::from_millis(600);

/// One `onSwipe` event of the native swipe area over a page of `window`, `height` points tall: the overlay layer
/// shows the capsule above the page while the gesture runs and until it faded (`SwipeOverlay.tsx`, issue #579).
fn native_swipe(window: &NSWindow, e: &SwipeEvent, height: f32) {
    let surface = BROWSERS.with_borrow(|list| {
        list.iter()
            .find(|(_, w)| w.load().is_some_and(|w| std::ptr::eq(&*w, window)))
            .and_then(|(s, _)| s.upgrade())
    });
    let Some(surface) = surface else {
        return;
    };
    let now = surface.presentation_time().unwrap_or(0.0);
    show_capsule(&surface, |swipe| swipe.step(e, height, now));
    if matches!(e.phase, Phase::Ended | Phase::Cancelled | Phase::Swipe) {
        let surface = Rc::downgrade(&surface);
        after(CAPSULE_FADE, move || {
            if let Some(surface) = surface.upgrade() {
                show_capsule(&surface, NativeSwipe::clear_faded);
            }
        });
    }
}

/// Runs `edit` on the capsule of the overlay layer and shows the layer while the capsule or a context menu shows.
fn show_capsule(surface: &Surface<ChromeState>, edit: impl FnOnce(&mut NativeSwipe)) {
    let Some(shown) = surface.edit_overlay(|overlay| {
        edit(&mut overlay.swipe);
        overlay.swipe.shown()
    }) else {
        return;
    };
    let menu = ria_ui::menus::source::read(|m| m.open.is_some());
    surface.set_overlay_visible(shown || menu);
    surface.mark_dirty(true, true);
}

/// `onSwipe` (`SwipeOverlay.tsx:187-216`) without the capsule: whether the event navigates, given whether the
/// gesture is `confirmed` so far.
fn navigates(confirmed: &Cell<bool>, phase: &str, distance: f64) -> bool {
    match phase {
        "began" | "cancelled" => confirmed.set(false),
        "changed" => confirmed.set(swipe_progress(distance as f32) >= 1.0),
        "ended" => return confirmed.replace(false),
        "swipe" => return true,
        _ => {}
    }
    false
}

/// The `SwipeEvent` of the capsule from the `onSwipe` payload of `ardia_swipe::emit`.
fn swipe_event(event: &Value) -> Option<SwipeEvent> {
    let phase = match event["phase"].as_str()? {
        "began" => Phase::Began,
        "changed" => Phase::Changed,
        "ended" => Phase::Ended,
        "cancelled" => Phase::Cancelled,
        "swipe" => Phase::Swipe,
        _ => return None,
    };
    let back = event["direction"] == "back";
    let distance = event["distance"].as_f64().unwrap_or_default() as f32;
    Some(SwipeEvent {
        phase,
        direction: if back {
            Direction::Back
        } else {
            Direction::Forward
        },
        distance,
        dx: if back { distance } else { -distance },
        dy: event["dy"].as_f64().unwrap_or_default() as f32,
        width: event["width"].as_f64().unwrap_or_default() as f32,
    })
}

/// Adds a swipe area over `page` that navigates `tab`.
pub fn add(mtm: MainThreadMarker, page: &NSView, tab: &Tab) {
    let area = SwipeArea::new(mtm, page.bounds());
    area.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    update(&area, Some(tab));
    let tab = Weak::from_retained(&tab.retain());
    let confirmed = Rc::new(Cell::new(false));
    let weak_area = Weak::from_retained(&area);
    area.set_events(Some(Rc::new(move |name, event: Value| {
        let Some(tab) = tab.load().filter(|_| name == "onSwipe") else {
            return;
        };
        if let Some(area) = weak_area.load()
            && let Some(window) = area.window()
            && let Some(e) = swipe_event(&event)
        {
            native_swipe(&window, &e, area.bounds().size.height as f32);
        }
        let phase = event["phase"].as_str().unwrap_or_default();
        let distance = event["distance"].as_f64().unwrap_or_default();
        if navigates(&confirmed, phase, distance) {
            if event["direction"] == "back" {
                tab.go_back();
            } else {
                tab.go_forward();
            }
        }
    })));
    page.addSubview(&area);
}

/// The swipe area of `page`, when it has one.
fn area_of(page: &NSView) -> Option<Retained<SwipeArea>> {
    page.subviews()
        .iter()
        .find_map(|view| view.downcast::<SwipeArea>().ok())
}

/// `canSwipeBack` and `canSwipeForward` (`SwipeOverlay.tsx:238-239`) of the area over `page`, from `tab`'s history.
pub fn refresh(page: &NSView, tab: &Tab) {
    if let Some(area) = area_of(page) {
        update(&area, Some(tab));
    }
}

fn update(area: &SwipeArea, tab: Option<&Tab>) {
    let ivars = area.ivars();
    ivars.can_swipe_back.set(tab.is_some_and(Tab::can_go_back));
    ivars
        .can_swipe_forward
        .set(tab.is_some_and(Tab::can_go_forward));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigates_on_lift_after_one_unit_or_at_once_on_a_flick() {
        let confirmed = Cell::new(false);
        let run = |steps: &[(&str, f64)]| {
            steps
                .iter()
                .map(|&(phase, distance)| navigates(&confirmed, phase, distance))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            run(&[("began", 0.0), ("changed", 80.0), ("ended", 0.0)]),
            [false, false, true]
        );
        assert_eq!(
            run(&[
                ("began", 0.0),
                ("changed", 80.0),
                ("changed", 20.0),
                ("ended", 0.0)
            ]),
            [false, false, false, false]
        );
        assert_eq!(
            run(&[
                ("began", 0.0),
                ("changed", 90.0),
                ("cancelled", 0.0),
                ("ended", 0.0)
            ]),
            [false, false, false, false]
        );
        assert_eq!(run(&[("swipe", 0.0)]), [true]);
    }
}
