// Ported from ardia apps/browser/src/components/onboarding/DevResetOnboarding.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DevResetOnboarding`: the debug-only "Reset onboarding" button at the top right of the window.
//!
//! Changes from Ardia:
//! - `onboardingTestRun()` is a debug build: a release build draws nothing.
//! - The reset starts a new run of the placeholder flow and opens the overlay.

use rune::{El, el};

use super::with_flow;
use crate::host::Host;
use crate::route::Route;
use crate::ui::controls::{Push, PushKind};
use crate::ui::theme::use_theme;

/// The place of the button from the top right (DevResetOnboarding.tsx:10).
const RIGHT: f32 = 14.0;
const TOP: f32 = 12.0;

/// Starts the onboarding again (`resetOnboarding`).
pub fn reset<S: Host>(state: &mut S) {
    with_flow(|f| f.reset());
    let ui = state.ui_mut();
    if !ui.overlays.contains(&Route::Onboarding) {
        ui.open(Route::Onboarding);
    }
}

/// `DevResetOnboarding` (DevResetOnboarding.tsx:6-14).
pub fn dev_reset<S: Host>() -> Option<El> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let button = Push::new("Reset onboarding")
        .kind(PushKind::Destructive)
        .build(&use_theme(), reset::<S>);
    Some(
        el().pin(None, Some(TOP), Some(RIGHT), None)
            .no_window_drag()
            .child(button),
    )
}
