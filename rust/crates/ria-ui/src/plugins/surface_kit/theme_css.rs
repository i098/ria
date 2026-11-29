// Ported from ardia apps/browser/src/components/plugins/pluginThemeCss.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The style sheet a plugin file view gets from the page theme (`usePluginThemeCss`, pluginThemeCss.ts:5-8).
//!
//! Changes from Ardia:
//! - Ardia spreads every key of the theme into the roles. The Rust theme is a struct, so [`theme_roles`] names the
//!   colour roles a plugin page can read, by their Ardia names.

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_theme_css::{PluginThemeRoles, build_plugin_theme_css};

use crate::ui::theme::{ColorRoles, Theme};

/// The colour roles of `roles` as the plugin page reads them, with `background` and `text` as Ardia adds them.
pub fn theme_roles(roles: &ColorRoles) -> Vec<(String, Json)> {
    let named = [
        ("card", roles.card),
        ("divider", roles.divider),
        ("textPrimary", roles.text_primary),
        ("textSecondary", roles.text_secondary),
        ("textTertiary", roles.text_tertiary),
        ("icon", roles.icon),
        ("accent", roles.accent),
        ("onAccent", roles.on_accent),
        ("success", roles.success),
        ("warning", roles.warning),
        ("destructive", roles.destructive),
        ("panel", roles.panel),
        ("panelBorder", roles.panel_border),
        ("rowSelected", roles.row_selected),
        ("rowHover", roles.row_hover),
        ("selection", roles.selection),
        ("placeholder", roles.placeholder),
        ("chipFill", roles.chip_fill),
        ("field", roles.field),
        ("fieldBorder", roles.field_border),
        ("background", roles.card),
        ("text", roles.text_primary),
    ];
    named
        .into_iter()
        .map(|(name, color)| (name.to_owned(), Json::String(color.hex())))
        .collect()
}

/// `usePluginThemeCss`: the CSS of the page theme in its light or dark scheme.
pub fn plugin_theme_css(theme: &Theme) -> String {
    build_plugin_theme_css(&PluginThemeRoles {
        scheme: if theme.roles.dark { "dark" } else { "light" }.to_owned(),
        roles: theme_roles(&theme.roles),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::theme_for;

    #[test]
    fn the_scheme_follows_the_theme() {
        let dark = plugin_theme_css(&theme_for("plum:dark", None));
        let light = plugin_theme_css(&theme_for("plum:light", None));
        assert!(dark.contains("color-scheme: dark"));
        assert!(light.contains("color-scheme: light"));
        assert!(light.contains("--ardia-text-primary:"));
    }
}
