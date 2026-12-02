// Ported from ardia apps/browser/src/components/settings/ThemeEditor.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profile theme editor (issue #256) and the gallery of the route `settings-theme-gallery`. Ardia has no such
//! screen: Settings › Profiles shows the theme section. The gallery shows it in the dark and the light theme, for
//! an edited preset, a theme at the most stops, profiles that follow the app, and a stacked picker.

pub mod placeholder;
pub mod theme_controls;
pub mod theme_editor;

pub use theme_controls::{Slider, amount_slider};
pub use theme_editor::{ThemeEditor, ThemePicker, ThemeSwatches, theme_section};

use rune::{Cx, El, ScrollSpec, col};

use crate::host::Host;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{pane_intro, use_settings_colors, with_settings_pane};
use crate::settings::index::{SettingId, SettingsPane};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, theme_for, with_theme_override};
use placeholder::with_look;

/// The screen of the route `settings-theme-gallery`: the sheet of the system theme over the sheet of the other.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let dark = cx.system_dark();
    col()
        .key("settings-theme-gallery")
        .w_full()
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .padding(space::XXL)
                .gap(space::XXL)
                .child(sheet::<S>(dark))
                .child(sheet::<S>(!dark)),
        )
}

/// One theme's sheet, at the width of a Settings pane.
fn sheet<S: 'static>(dark: bool) -> El {
    let theme = theme_for(if dark { "plum:dark" } else { "plum:light" }, None);
    let mode = if dark { "dark" } else { "light" };
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Profiles, || {
            let section = |title: &str, profile: &str, follows_app: bool| {
                let key = format!("{mode}:{profile}:{follows_app}");
                with_look(dark, follows_app, || {
                    col()
                        .gap(space::L)
                        .child(caption(title))
                        .children(theme_section::<S>(
                            &key,
                            profile,
                            SettingId::ProfilesThemeColor,
                        ))
                })
            };
            col()
                .w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                .padding(space::XXL)
                .pb(settings_layout::PANE_BOTTOM)
                .gap(space::XXL)
                .radius(radius(RadiusName::Sheet))
                .fill(use_settings_colors().window_fill)
                .child(
                    Text::new(if dark { "Dark" } else { "Light" })
                        .size(TypeSize::Title)
                        .weight(WeightName::Semibold)
                        .build(),
                )
                .child(pane_intro(
                    "The theme of a profile. Press a swatch, drag the knobs, the sliders and the dial, add and remove colours.",
                ))
                .child(section("Edited preset", "p-1", false))
                .child(section("The most colours", "p-2", false))
                .child(section("Profiles follow the app", "p-3", true))
                .child(
                    col()
                        .gap(space::L)
                        .child(caption("Stacked picker"))
                        .children(with_look(dark, false, || ThemePicker::<S>::new("w-1").build())),
                )
        })
    })
}

fn caption(title: &str) -> El {
    Text::new(title)
        .size(TypeSize::Caption)
        .tone(|r| r.text_secondary)
        .build()
}
