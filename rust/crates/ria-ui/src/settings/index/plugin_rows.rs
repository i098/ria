// Ported from ardia apps/browser/src/components/settings/rows/pluginRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::SettingId;
use super::placeholder::{OfficialPlugin, placeholder_official_catalogue};
use super::types::{SettingRow, SettingSection, row};

/// The Settings anchor of an official plugin's row (`officialPluginAnchor`, pluginRows.ts:5).
pub fn official_plugin_anchor(name: &str) -> String {
    format!("plugins.{name}")
}

/// Each official plugin's anchor alias `plugins.<alias>`, by the id of the plugin's row
/// (`SETTING_ALIASES`, pluginRows.ts:19-21).
pub static SETTING_ALIASES: LazyLock<HashMap<String, SettingId>> = LazyLock::new(|| {
    placeholder_official_catalogue()
        .iter()
        .flat_map(|plugin| {
            plugin
                .anchor_aliases
                .iter()
                .map(move |alias| (official_plugin_anchor(alias), plugin.id))
        })
        .collect()
});

/// One row per official or coming-soon plugin, shown only when the env offers it
/// (pluginRows.ts:7-17).
fn official_rows(catalogue: &[OfficialPlugin]) -> Vec<SettingRow> {
    catalogue
        .iter()
        .map(|plugin| {
            let name = plugin.name;
            row(plugin.id, plugin.title)
                .description(plugin.blurb)
                .keywords(&["official plugin", "built in plugin"])
                .shown(move |_, env| env.official_plugins.iter().any(|offered| offered == name))
        })
        .collect()
}

pub(super) fn plugin_rows(catalogue: &[OfficialPlugin]) -> Vec<SettingSection> {
    let mut official = vec![
        row(SettingId::PluginsOfficial, "Official plugins")
            .keywords(&[
                "official",
                "plugins",
                "built in",
                "first party",
                "ardia plugins",
                "install",
            ])
            .shown(|_, env| !env.official_plugins.is_empty()),
    ];
    official.extend(official_rows(catalogue));
    vec![
        SettingSection::new("Official", official),
        SettingSection::new(
            "Plugins",
            vec![
                row(SettingId::PluginsPlugins, "Plugins")
                    .description("Yours stay off until you turn them on.")
                    .keywords(&[
                        "plugin",
                        "add-on",
                        "addon",
                        "install plugin",
                        "ardia plugins",
                    ]),
            ],
        ),
    ]
}
