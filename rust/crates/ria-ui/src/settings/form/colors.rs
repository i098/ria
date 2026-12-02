// Ported from ardia apps/browser/src/components/settings/useSettingsColors.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `useSettingsColors` and `settingsInk` (tokens.ts:45-49).

use rune::Color;

use super::tokens::{SettingsColors, ink, settings_colors};
use crate::ui::theme::use_theme;

/// `useSettingsColors` (useSettingsColors.ts:3-6): the Settings colours of the theme's mode.
pub fn use_settings_colors() -> SettingsColors {
    settings_colors(use_theme().roles.dark)
}

/// `settingsInk` (tokens.ts:45-49): inks that do not change with the mode.
pub mod settings_ink {
    use super::*;

    pub fn on_accent_secondary() -> Color {
        ink("#FFFFFF", 0.8)
    }
    pub fn knob_outline() -> Color {
        ink("#000000", 0.25)
    }
    pub fn thumb_border() -> Color {
        ink("#000000", 0.2)
    }
}
