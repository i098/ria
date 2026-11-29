// Ported from ardia apps/browser/src/components/settings/panes/ProfileSearch.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Search section of the Profiles pane and the Other search engines page (issue #275), and the screen of the
//! route `settings-other-engines`.
//!
//! Changes from Ardia:
//! - Until the Profiles pane lands, the route draws the page alone on the Settings window fill; `RIA_SEARCH_STATE`
//!   with `section` draws the Search section there instead (`placeholder.rs`).
//! - The engine sheet draws over this screen from [`SearchEnginesUi`]: the window's sheet slot keeps a builder with
//!   no access to the host state, and the sheet's text fields edit `TextEdit`s of the host state.

pub mod engine_sheet;
pub mod placeholder;
pub mod profile_search;

pub use engine_sheet::EngineSheet;
pub use profile_search::{other_engines_page, search_section};

use ria_core::search::engines::SearchEngine;
use ria_state::settings::SettingsAppearance;
use rune::{Cx, El, ScrollSpec, TextEdit, col, el};

use crate::host::Host;
use crate::settings::form::placeholder::placeholder_settings;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{begin_frame, use_settings_colors, with_settings_pane};
use crate::settings::index::SettingsPane;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};
use placeholder::{placeholder_search_engines, seeded_add_error, seeded_section};

/// The window's engine sheet (`showSettingsSheet(<EngineSheet />)`).
#[derive(Clone)]
pub struct SearchEnginesUi {
    pub sheet: Option<EngineSheet>,
}

impl Default for SearchEnginesUi {
    /// No sheet; with `add-error` in `RIA_SEARCH_STATE`, an Add sheet saved once with a URL that lacks `%s`.
    fn default() -> Self {
        let sheet = seeded_add_error().then(|| {
            let mut sheet = EngineSheet::new(None);
            sheet.name = TextEdit::new("Docs");
            sheet.keyword = TextEdit::new("d");
            sheet.url = TextEdit::new("https://docs.rs/");
            sheet.save(&placeholder_search_engines());
            sheet
        });
        SearchEnginesUi { sheet }
    }
}

/// `showSettingsSheet(<EngineSheet engine={engine} />)`: an Add sheet, or an Edit sheet of `engine`.
pub fn open_sheet<S: Host>(s: &mut S, engine: Option<SearchEngine>) {
    s.ui_mut().search_engines.sheet = Some(EngineSheet::new(engine));
}

/// `closeSettingsSheet`.
pub fn close_sheet<S: Host>(s: &mut S) {
    s.ui_mut().search_engines.sheet = None;
}

fn sheet_mut<S: Host>(s: &mut S) -> &mut EngineSheet {
    s.ui_mut()
        .search_engines
        .sheet
        .get_or_insert_with(EngineSheet::default)
}

/// The screen of the route `settings-other-engines`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let section = seeded_section();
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
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Profiles, || {
            let page = if section {
                col().children(search_section::<S>())
            } else {
                other_engines_page::<S>()
            };
            let mut screen = el()
                .key("settings-other-engines")
                .w_full()
                .h_full()
                .fill(use_settings_colors().window_fill)
                .child(
                    col()
                        .w_full()
                        .h_full()
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(
                            col()
                                .w_full()
                                .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                                .padding(space::XXL)
                                .pb(settings_layout::PANE_BOTTOM)
                                .child(page),
                        ),
                );
            if let Some(sheet) = &state.ui().search_engines.sheet {
                screen = screen.child(
                    el().absolute(0.0, 0.0)
                        .w_full()
                        .h_full()
                        .child(engine_sheet::view::<S>(sheet)),
                );
            }
            screen
        })
    })
}
