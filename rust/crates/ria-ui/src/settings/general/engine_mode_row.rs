// Ported from ardia apps/browser/src/components/settings/panes/EngineModeRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `EngineModeRow`: the Engine row of General, with the mode segments and the About Engines button.
//!
//! Changes from Ardia:
//! - `setEngineMode` writes the `engine_mode` setting of the placeholder; `pointerEvents="none"` while switching is
//!   a change handler that does nothing.

use ria_state::settings::SettingsEngineMode;
use rune::El;

use super::lit;
use super::placeholder::{
    engine_mode_footer, engine_name, general_settings, placeholder_switching, update_settings,
};
use super::webkit_limits_sheet::{ABOUT_ENGINES_TITLE, show_webkit_limits};
use crate::host::Host;
use crate::settings::form::Row;
use crate::settings::index::SettingId;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, SegmentOption, Segmented};
use crate::ui::theme::use_theme;
use ria_state::settings::SettingsPageEngine;

fn mode_key(mode: SettingsEngineMode) -> &'static str {
    match mode {
        SettingsEngineMode::Automatic => "automatic",
        SettingsEngineMode::Chromium => "chromium",
        SettingsEngineMode::Webkit => "webkit",
    }
}

/// `EngineModeRow` (EngineModeRow.tsx:18-31).
pub fn engine_mode_row<S: Host>(anchor: SettingId) -> Option<El> {
    let theme = use_theme();
    let s = general_settings();
    let switching = placeholder_switching();
    let description = engine_mode_footer(
        s.engine_mode,
        switching,
        s.page_engine,
        s.protected_video_in_web_kit,
    );
    // `MODE_OPTIONS` (EngineModeRow.tsx:12-16).
    let options = vec![
        SegmentOption::new("automatic", "Automatic"),
        SegmentOption::new("chromium", engine_name(SettingsPageEngine::Chromium)),
        SegmentOption::new("webkit", engine_name(SettingsPageEngine::Webkit)),
    ];
    let modes = Segmented::new("general-engine-mode", options, mode_key(s.engine_mode)).build(
        &theme,
        move |_: &mut S, next| {
            if switching {
                return;
            }
            let mode = match next {
                "chromium" => SettingsEngineMode::Chromium,
                "webkit" => SettingsEngineMode::Webkit,
                _ => SettingsEngineMode::Automatic,
            };
            update_settings(|s| s.engine_mode = mode);
        },
    );
    let info = IconButton::new("info.circle")
        .size(IconSize::M)
        .tooltip(ABOUT_ENGINES_TITLE)
        .build(
            &theme,
            &lit("general.aboutEngines"),
            |s: &mut S, _| show_webkit_limits::<S>(&mut s.ui_mut().settings),
            None,
        );
    Row::<S>::new()
        .anchor(anchor)
        .description(description)
        .child(modes)
        .child(info)
        .build()
}
