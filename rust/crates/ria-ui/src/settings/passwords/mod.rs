// Ported from ardia apps/browser/src/components/settings/panes/ProfilePasswords.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Passwords section and page (issue #276), and the screen of the route `settings-passwords`.
//!
//! Changes from Ardia: until the Profiles pane draws them in the Settings window, the route draws the Passwords page
//! alone on the Settings window fill, or the Passwords and autofill section with the scene token `section` (see
//! [`placeholder`]). There, "Passwords" goes on to the page, as the Settings window's place does.

pub mod kept_by_extension;
pub mod password_manager_row;
pub mod password_sheet;
pub mod placeholder;
pub mod profile_passwords;

pub use profile_passwords::{PasswordsUi, passwords_page, passwords_section};

use ria_state::settings::SettingsAppearance;
use rune::{Cx, El, ScrollSpec, col, el};

use crate::host::Host;
use crate::settings::form::placeholder::placeholder_settings;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{
    begin_frame, use_settings_colors, use_settings_profile, with_settings_pane,
};
use crate::settings::index::SettingsPane;
use crate::settings::window::nav::detail;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};
use placeholder::{PasswordsSource, placeholder_passwords, scene, scene_has};

/// The screen of the route `settings-passwords`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    scene();
    let dark = match placeholder_settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    let ui = state.ui();
    let on_page = ui.settings.nav.place.detail.as_deref() == Some(detail::PASSWORDS);
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Profiles, || {
            let body = if scene_has("section") && !on_page {
                passwords_section::<S>(&use_settings_profile(None))
            } else {
                passwords_page::<S>(&ui.passwords)
            };
            let mut screen = el().key("settings-passwords").w_full().h_full().child(
                col()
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
                            .child(body),
                    ),
            );
            // The sheet closes when passwords lock (ProfilePasswords.tsx:218-222).
            if let Some(sheet) = ui
                .passwords
                .sheet
                .as_ref()
                .filter(|_| placeholder_passwords().unlocked())
            {
                screen = screen.child(
                    el().absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .child(password_sheet::view::<S>(sheet)),
                );
            }
            screen
        })
    })
}
