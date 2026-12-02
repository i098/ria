// Ported from ardia apps/browser/src/components/onboarding/introCues.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The wordmark, the lengths of the timed parts and the cue table of the intro, in seconds. The music starts at
//! these cues, and the intro and the live scene time their parts by them.
//!
//! Changes from Ardia:
//! - `IntroMusicCues` (`state/onboarding/onboarding.ts`, from `platform/introMusic`) is declared here, as the
//!   store slice that plays the music is not ported yet.

/// `WORDMARK` (introCues.ts:3).
pub const WORDMARK: &str = "Ardia";
/// The length of one letter's rise (introCues.ts:4).
pub const LETTER: f32 = 0.52;
/// The length of the tagline's rise (introCues.ts:5).
pub const TAGLINE: f32 = 0.6;
/// The length of the natural exit (introCues.ts:6).
pub const EXIT: f32 = 0.65;

/// `IntroMusicCues`: when each part starts, in seconds from the start cue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntroMusicCues {
    pub icon: f32,
    pub letters: f32,
    pub letter_step: f32,
    pub letter_count: usize,
    pub tagline: f32,
    pub exit: f32,
    pub end: f32,
}

const ICON: f32 = 0.25;
const LETTERS: f32 = 1.15;
const LETTER_STEP: f32 = 0.055;
const LETTER_COUNT: usize = WORDMARK.len();
const TAGLINE_AT: f32 = LETTERS + (LETTER_COUNT - 1) as f32 * LETTER_STEP + LETTER + 0.15;
const EXIT_AT: f32 = TAGLINE_AT + TAGLINE + 1.1;

/// `INTRO_CUES` (introCues.ts:8-16).
pub const INTRO_CUES: IntroMusicCues = IntroMusicCues {
    icon: ICON,
    letters: LETTERS,
    letter_step: LETTER_STEP,
    letter_count: LETTER_COUNT,
    tagline: TAGLINE_AT,
    exit: EXIT_AT,
    end: EXIT_AT + EXIT,
};

/// `ms` (Intro.tsx:30, introPage.ts:10): seconds to whole milliseconds.
pub fn ms(seconds: f32) -> u32 {
    (seconds * 1000.0).round() as u32
}
