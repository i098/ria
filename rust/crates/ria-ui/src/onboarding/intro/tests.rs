// Ported from ardia apps/browser/src/components/onboarding/introPage.test.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The intro's cue table and keyboard (`introPage.test.mjs`, `introKeys.test.mjs`).
//!
//! Changes from Ardia:
//! - Only the tests of the intro are ported: the source-text, look and platform-terms checks test other modules.
//! - The Windows platform table is `cfg!(windows)`, so the Mac and Linux value is checked.

use std::time::Instant;

use super::cues::{EXIT, INTRO_CUES, LETTER, TAGLINE, WORDMARK, ms};
use super::keys::{TAB_REACHES_UNDER_OVERLAYS, intro_holds_keyboard, next_intro_stop};
use super::page::meadow_intro_for;
use crate::onboarding::frame::tokens::colors_of;
use crate::ui::theme::theme_for;

const MUTE: usize = 0;
const SKIP: usize = 1;

#[test]
fn the_pages_timeline_is_the_intros_own_cues() {
    let started = Instant::now();
    let intro = meadow_intro_for(&colors_of(&theme_for("plum:dark", None)), true, started);
    assert_eq!(intro.started_at, started);
    assert!(intro.muted);
    let m = &intro.motion;
    assert_eq!(m.icon.delay, 250);
    assert_eq!(m.icon.delay, ms(INTRO_CUES.icon));
    let letters: Vec<_> = m.letters.iter().map(|l| (l.delay, l.duration)).collect();
    let cues: Vec<_> = (0..WORDMARK.len() as u32)
        .map(|i| (1150 + 55 * i, 520))
        .collect();
    assert_eq!(letters, cues);
    assert_eq!(m.letters[0].duration, ms(LETTER));
    assert_eq!((m.tagline.delay, m.tagline.duration), (2040, ms(TAGLINE)));
    assert_eq!((m.exit.delay, m.exit.duration), (3740, ms(EXIT)));
    assert_eq!((m.skip.delay, m.skip.duration), (0, 250));
    assert_eq!(ms(INTRO_CUES.end), 3740 + 650);
    for curve in [&m.icon, &m.tagline, &m.exit, &m.skip]
        .into_iter()
        .chain(&m.letters)
    {
        let s = &curve.easing.stops;
        assert_eq!((s[0], s[s.len() - 1]), (0.0, 1.0));
    }
}

#[test]
fn tab_and_shift_tab_move_between_mute_and_skip_and_wrap() {
    assert_eq!(
        next_intro_stop(None, false, 2),
        MUTE,
        "Tab from nothing focused goes to Mute"
    );
    assert_eq!(
        next_intro_stop(None, true, 2),
        SKIP,
        "Shift+Tab from nothing focused goes to Skip"
    );
    assert_eq!(next_intro_stop(Some(MUTE), false, 2), SKIP);
    assert_eq!(
        next_intro_stop(Some(SKIP), false, 2),
        MUTE,
        "Tab wraps from Skip to Mute"
    );
    assert_eq!(
        next_intro_stop(Some(MUTE), true, 2),
        SKIP,
        "Shift+Tab wraps from Mute to Skip"
    );
    assert_eq!(next_intro_stop(Some(SKIP), true, 2), MUTE);
    assert_eq!(
        next_intro_stop(Some(7), false, 2),
        MUTE,
        "a stop that no longer exists counts as nothing focused"
    );
}

#[test]
fn the_intro_holds_the_keyboard_only_while_its_own_buttons_show_where_tab_reaches_under() {
    assert_eq!(TAB_REACHES_UNDER_OVERLAYS, cfg!(windows));
    assert!(
        intro_holds_keyboard(false, false, true),
        "the poster and its buttons: the intro holds the keys"
    );
    assert!(
        !intro_holds_keyboard(true, false, true),
        "the live page draws the buttons and takes the keyboard"
    );
    assert!(
        !intro_holds_keyboard(false, true, true),
        "once it leaves, onboarding's card takes over"
    );
    assert!(!intro_holds_keyboard(false, false, false));
}
