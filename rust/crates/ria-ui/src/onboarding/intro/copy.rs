// Ported from ardia apps/browser/src/components/onboarding/introCopy.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The words, the sizes and the mute glyphs of the intro.
//!
//! Changes from Ardia:
//! - Each table is a module of constants; `iconWeight` is a `WeightName`.
//! - The playing glyph is the kit's `speaker.wave.2`: the kit's symbol table has no `speaker.wave.3.fill`.

/// `INTRO_COPY` (introCopy.ts:1-7).
pub mod intro_copy {
    pub const TAGLINE: &str = "Your new home on the internet";
    pub const SKIP: &str = "Skip";
    pub const SKIP_HINT: &str = "Button that skips the onboarding intro animation";
    pub const MUTE: &str = "Mute intro music";
    pub const UNMUTE: &str = "Unmute intro music";
}

/// `INTRO_LOOK` (introCopy.ts:9-18).
pub mod intro_look {
    pub const ICON: f32 = 96.0;
    pub const INSET: f32 = 28.0;
    pub const ICON_FROM: f32 = 0.6;
    pub const ICON_OPAQUE: f32 = 0.4;
    pub const LETTER_RISE: f32 = 14.0;
    pub const TAGLINE_RISE: f32 = 6.0;
    pub const EXIT_SCALE: f32 = 1.08;
    pub const EXIT_HOLD: f32 = 0.6;
}

/// `INTRO_MUTE` (introCopy.ts:20-26).
pub mod intro_mute {
    use crate::ui::theme::WeightName;

    pub const MUTED_ICON: &str = "speaker.slash.fill";
    pub const PLAYING_ICON: &str = "speaker.wave.2";
    pub const ICON_SIZE: f32 = 13.0;
    pub const ICON_WEIGHT: WeightName = WeightName::Medium;
    pub const ICON_BOX: f32 = 20.0;
}
