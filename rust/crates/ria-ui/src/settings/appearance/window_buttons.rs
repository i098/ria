// Ported from ardia apps/browser/src/components/settings/panes/WindowButtonsPicker.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `WindowButtonsPicker`: the style of the window buttons, where the platform offers more than one.

use ria_state::settings::SettingsWindowButtons;
use rune::El;

use super::appearance::choice_pop_up;
use super::placeholder::{
    AppearanceSettingsSource, placeholder_appearance_settings, update_settings,
    window_buttons_choosable,
};
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::SettingId;

/// `WINDOW_BUTTON_CHOICES` (WindowButtonsPicker.tsx:8-12).
const CHOICES: &[(SettingsWindowButtons, &str)] = &[
    (SettingsWindowButtons::Native, "Native"),
    (SettingsWindowButtons::TrafficLights, "Traffic lights"),
    (SettingsWindowButtons::Hidden, "Hidden"),
];

/// `WindowButtonsPicker` (WindowButtonsPicker.tsx:14-27): nothing where the buttons are not choosable.
pub fn window_buttons_picker<S: 'static>() -> Vec<El> {
    if !window_buttons_choosable() {
        return Vec::new();
    }
    let current = placeholder_appearance_settings().settings().window_buttons;
    let pop_up = choice_pop_up::<S, _>("appearance-window-buttons", current, CHOICES, 180.0, |v| {
        update_settings(|s| s.window_buttons = v)
    });
    SectionHeader::new()
        .title("Window buttons")
        .build::<S>()
        .into_iter()
        .chain(group(
            None,
            [Row::<S>::new()
                .anchor(SettingId::AppearanceWindowButtons)
                .child(pop_up)
                .build()],
        ))
        .collect()
}
