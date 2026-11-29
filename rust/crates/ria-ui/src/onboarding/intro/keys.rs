// Ported from ardia apps/browser/src/components/onboarding/introKeys.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The keyboard of the intro: Tab and Shift+Tab move between Mute and Skip and wrap, on a platform where Tab
//! reaches the window behind an overlay.
//!
//! Changes from Ardia:
//! - `INTRO_TAB_KEYS` is a matcher on a Rune key event: Tab, with or without Shift and with no other modifier.
//! - The focused stop is an `Option<usize>`; Ardia's `-1` is `None`.
//! - `PLATFORM_FEATURES.tabReachesUnderOverlays` is [`TAB_REACHES_UNDER_OVERLAYS`]: true on Windows only, as the
//!   Mac's key view loop already stays in the intro (`platformFeatures.ts`, `platformFeatures.windows.ts`).

use rune::{Key, KeyEvent};

/// `PLATFORM_FEATURES.tabReachesUnderOverlays`.
pub const TAB_REACHES_UNDER_OVERLAYS: bool = cfg!(windows);

/// `INTRO_TAB_KEYS` (introKeys.ts:1): Tab and Shift+Tab.
pub fn is_intro_tab_key(event: &KeyEvent) -> bool {
    let m = event.mods;
    event.key == Key::Tab && !(m.cmd || m.alt || m.ctrl || m.logo)
}

/// `nextIntroStop` (introKeys.ts:3-6): the stop that Tab (or Shift+Tab with `shift`) moves to from `focused`. A stop
/// that does not exist counts as nothing focused.
pub fn next_intro_stop(focused: Option<usize>, shift: bool, count: usize) -> usize {
    let count = count as i64;
    let at = match focused {
        Some(f) if (f as i64) < count => f as i64,
        _ if shift => count,
        _ => -1,
    };
    (at + if shift { -1 } else { 1 } + count).rem_euclid(count) as usize
}

/// `introHoldsKeyboard` (introKeys.ts:8-9): the intro takes the keys while its own buttons show, the scene is not
/// live and the intro does not leave.
pub fn intro_holds_keyboard(live: bool, leaving: bool, tab_reaches_under_overlays: bool) -> bool {
    tab_reaches_under_overlays && !live && !leaving
}
