// Ported from ardia apps/browser/src/components/settings/panes/Tabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings Tabs pane (issue #281) and the screen of the route `settings-tabs`.
//!
//! Changes from Ardia:
//! - Until the Settings window draws panes, the route draws the pane alone on the Settings window fill, as the
//!   Appearance route does, and the clean-up sheet covers it there. The `appearance` setting picks the theme.
//! - The pane's `useState` values live in [`TabsUi`], a field of [`crate::host::Ui`].

pub mod clean_up_sheet;
pub mod placeholder;
#[allow(clippy::module_inception)]
pub mod tabs;

use ria_state::settings::SettingsAppearance;
use rune::{Cx, El, ScrollSpec, TextEdit, col, el};

use crate::host::Host;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{begin_frame, use_settings_colors, with_settings_pane};
use crate::settings::index::SettingsPane;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};
use clean_up_sheet::{CleanUpSheet, show_clean_up_sheet};
use placeholder::{TabsSettingsSource, placeholder_tabs_settings, scene};

/// The pane's state in the host: the new tab URL draft and the open clean-up sheet.
#[derive(Clone)]
pub struct TabsUi {
    /// `draft` of `NewTabUrlRow` (Tabs.tsx:222).
    pub new_tab_url: TextEdit,
    /// `editedFrom` (Tabs.tsx:223): the saved value the draft was made from; `None` before the first view.
    pub edited_from: Option<String>,
    /// The Custom Clean Up Time sheet, while it shows.
    pub clean_up: Option<CleanUpSheet>,
}

/// The pane as it first shows, or a proof scene of `RIA_TABS_STATE`: `invalid-url` types a URL a new tab
/// cannot open, `clean-up-sheet` opens the sheet, and `clean-up-error` also saves a bad amount.
impl Default for TabsUi {
    fn default() -> Self {
        let scene = scene();
        let has = |token: &str| scene.iter().any(|t| t == token);
        let mut ui = TabsUi {
            new_tab_url: TextEdit::default(),
            edited_from: None,
            clean_up: None,
        };
        if has("invalid-url") {
            ui.edited_from = Some(placeholder_tabs_settings().settings().new_tab_url);
            ui.new_tab_url = TextEdit::new("ftp://example.com");
        }
        if has("clean-up-sheet") || has("clean-up-error") {
            show_clean_up_sheet(&mut ui, placeholder::DAILY_CLEAN_UP_MINUTES);
        }
        if let (true, Some(sheet)) = (has("clean-up-error"), &mut ui.clean_up) {
            sheet.amount = TextEdit::new("0");
            sheet.invalid = true;
        }
        ui
    }
}

/// The screen of the route `settings-tabs`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let dark = match placeholder_tabs_settings().settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    let ui = &state.ui().tabs_pane;
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Tabs, || {
            let pane = col()
                .key("settings-tabs")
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
                        .child(tabs::tabs_pane::<S>(ui)),
                );
            let mut root = el().w_full().h_full().child(pane);
            if let Some(sheet) = &ui.clean_up {
                root = root.child(
                    el().absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .child(clean_up_sheet::view::<S>(sheet)),
                );
            }
            root
        })
    })
}
