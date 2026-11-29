// Ported from ardia apps/browser/src/state/settings/settings.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the Settings rows read from stores that Ria does not have yet.
//!
//! - `placeholder_platform` holds the ported platform constants, plus two platform values that rows
//!   read as constants in Ardia: `windowButtonsChoosable` (lib/windowChrome.ts:20) and
//!   `interfaceScaleAdjustable()` (state/settings/interfaceScale.ts:15).
//! - `placeholder_official_catalogue` stands in for state/plugins/officialPin.ts and
//!   apps/browser/official-plugins.json.
//! - `new_tab_opens_of` is `newTabOpensOf` (settings.ts:205), which the ported settings store does
//!   not export.

use ria_state::settings::{Settings, SettingsNewTabOpens};
use ria_state::shared::platform_chrome::WINDOW_BUTTON_STYLES;
use ria_state::shared::platform_features::{PLATFORM_FEATURES, PlatformFeatures};
use ria_state::shared::platform_terms::{PLATFORM_TERMS, PlatformTerms};

use super::SettingId;
use super::types::SettingsEnv;

/// The platform as the Settings rows read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    pub features: PlatformFeatures,
    pub terms: PlatformTerms,
    /// `windowButtonsChoosable`: more than one window-button style exists.
    pub window_buttons_choosable: bool,
    /// `interfaceScaleAdjustable()`: Ardia asks the native app for its scale range and caches `max
    /// > min`.
    pub interface_scale_adjustable: bool,
}

/// The macOS values. The interface scale is adjustable until a host reports its range.
pub fn placeholder_platform() -> Platform {
    Platform {
        features: PLATFORM_FEATURES,
        terms: PLATFORM_TERMS,
        window_buttons_choosable: WINDOW_BUTTON_STYLES.len() > 1,
        interface_scale_adjustable: true,
    }
}

/// A placeholder env: the tabs in the sidebar, liquid glass on, sync off, calendar access off, and
/// every plugin of the catalogue offered.
pub fn placeholder_env() -> SettingsEnv {
    SettingsEnv {
        top: false,
        glass: true,
        sync_on: false,
        calendar_access: false,
        official_plugins: placeholder_official_catalogue()
            .iter()
            .map(|plugin| plugin.name.to_owned())
            .collect(),
    }
}

/// `newTabOpensOf` (settings.ts:205): minimalism mode always opens the command bar.
pub fn new_tab_opens_of(settings: &Settings) -> SettingsNewTabOpens {
    if settings.minimalism_mode {
        SettingsNewTabOpens::CommandBar
    } else {
        settings.new_tab_opens
    }
}

/// One plugin of the official catalogue (apps/browser/official-plugins.json).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficialPlugin {
    /// The id of the plugin's row in the Official section.
    pub id: SettingId,
    pub name: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    /// Other anchor names that lead to this plugin's row (`anchorAliases`).
    pub anchor_aliases: &'static [&'static str],
    pub coming_soon: bool,
}

/// The official plugins, then the coming-soon ones, as apps/browser/official-plugins.json lists
/// them.
pub fn placeholder_official_catalogue() -> &'static [OfficialPlugin] {
    &[
        OfficialPlugin {
            id: SettingId::PluginsCli,
            name: "cli",
            title: "Command Line",
            blurb: "Drive Ardia from your terminal or an agent.",
            anchor_aliases: &["commandLine"],
            coming_soon: false,
        },
        OfficialPlugin {
            id: SettingId::PluginsAi,
            name: "ai",
            title: "AI",
            blurb: "Chat that can use your tabs, on your Claude plan.",
            anchor_aliases: &[],
            coming_soon: true,
        },
    ]
}
