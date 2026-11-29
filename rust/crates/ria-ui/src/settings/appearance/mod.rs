// Ported from ardia apps/browser/src/components/settings/panes/Appearance.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings Appearance pane (issue #270) and the screen of the route `settings-appearance`.
//!
//! Changes from Ardia: until the Settings window lands, the route draws the pane alone on the Settings window
//! fill. The pane's own mode choice picks its theme, so choosing Light or Dark shows at once.

#[allow(clippy::module_inception)]
pub mod appearance;
pub mod bookmarks_bar;
pub mod frame_slider;
pub mod interface_size;
pub mod placeholder;
pub mod switching_tabs;
pub mod window_buttons;

pub use appearance::appearance_pane;

use ria_state::settings::SettingsAppearance;
use rune::{Cx, El, ScrollSpec, col};

use crate::host::Host;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{begin_frame, use_settings_colors, with_settings_pane};
use crate::settings::index::SettingsPane;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};
use placeholder::{AppearanceSettingsSource, placeholder_appearance_settings};

/// The screen of the route `settings-appearance`.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let dark = match placeholder_appearance_settings().settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Appearance, || {
            col()
                .key("settings-appearance")
                .w_full()
                .h_full()
                .fill(use_settings_colors().window_fill)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .w_full()
                        .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                        .padding(space::XXL)
                        .pb(settings_layout::PANE_BOTTOM)
                        .child(appearance_pane::<S>()),
                )
        })
    })
}
