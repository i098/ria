// Ported from ardia apps/browser/src/components/settings/panes/ProfileSearch.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SearchSection`, `OtherEnginesPage` and `EngineRow` (ProfileSearch.tsx:23-127).
//!
//! Changes from Ardia:
//! - `SearchSection` takes no profile id: the "Other search engines" row opens `Route::SettingsOtherEngines`, and
//!   "Manage" opens `Route::SettingsExtension`, which carries no profile.
//! - The stores are the placeholders of `placeholder.rs` until they land.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_core::search::engines::{SearchEngine, engine_host};
use rune::{El, col, el, row};

use super::open_sheet;
use super::placeholder::{SearchEngineSource, intern, placeholder_search_engines};
use crate::favicon::favicon::site_favicon;
use crate::favicon::source::{FaviconSource, PlaceholderFavicons};
use crate::host::Host;
use crate::route::Route;
use crate::settings::form::{Row, SectionHeader, group, profile_sub_page, setting_toggle};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{Checkbox, ClickModifiers, IconSize, Lit, PickOption, PopUp, Push};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, WeightName, use_theme};

/// `EXTENSION_ICON` (ProfileSearch.tsx:182).
const EXTENSION_ICON: f32 = 18.0;
/// `CHECK` (ProfileSearch.tsx:183).
const CHECK: f32 = 14.0;
/// `DEFAULT_WIDTH` (ProfileSearch.tsx:184).
const DEFAULT_WIDTH: f32 = 92.0;
/// The size of `SiteFavicon` without a `size` prop (`Favicon` default).
const FAVICON: f32 = 16.0;

thread_local! {
    /// The hover handle of each engine row's Edit button, by engine id.
    static EDIT_LIT: RefCell<HashMap<String, Lit>> = RefCell::new(HashMap::new());
}

/// `SearchSection` (ProfileSearch.tsx:23-66): the header, then the extension notice, the engine pop-up, the Other
/// search engines row, the suggestion checks and the selection search toggle.
pub fn search_section<S: Host>() -> Vec<El> {
    let theme = use_theme();
    let src = placeholder_search_engines();
    let engines = src.engines();
    let selected = src.default_id();
    let controlling = src.controlling_extension();

    let notice = controlling.as_ref().and_then(|c| {
        let name = if c.extension_name.is_empty() {
            "An extension"
        } else {
            c.extension_name.as_str()
        };
        let (profile, id) = (c.profile.clone(), c.extension_id.clone());
        let manage = id.clone();
        Row::<S>::new()
            .icon(
                el().size(EXTENSION_ICON, EXTENSION_ICON).center().child(symbol(
                    "puzzlepiece.extension",
                    13.0,
                    WeightName::Regular,
                    theme.roles.form_accent,
                )),
            )
            .title(format!("{name} is controlling this setting"))
            .description(
                "To change your default search engine, disable the extension or manage its settings.",
            )
            .child(Push::new("Manage").build(&theme, move |s: &mut S| {
                s.ui_mut().open(Route::SettingsExtension { id: manage.clone() });
            }))
            .child(Push::new("Disable").build(&theme, move |_: &mut S| {
                placeholder_search_engines().disable_extension(&profile, &id)
            }))
            .build()
    });

    let options = engines
        .iter()
        .map(|e| PickOption::new(intern(&e.id), intern(&e.name)))
        .collect();
    let mut pop_up = PopUp::new("profiles-search-engine", intern(&selected), options)
        .min_width(160.0)
        .accessibility_label(setting(SettingId::ProfilesSearchEngine).title.clone());
    if controlling.is_some() {
        pop_up = pop_up.disabled();
    }
    let engine = Row::<S>::new()
        .anchor(SettingId::ProfilesSearchEngine)
        .child(pop_up.build(&theme, |_: &mut S, id| {
            placeholder_search_engines().set_default(id)
        }))
        .build();

    let other = Row::<S>::new()
        .anchor(SettingId::ProfilesOtherEngines)
        .on_press(|s: &mut S| {
            s.ui_mut().open(Route::SettingsOtherEngines);
        })
        .build();

    let checks = col()
        .gap(space::S)
        .child(Checkbox::new(src.suggestions()).label("Searches").build(
            &theme,
            Some(|_: &mut S, on: bool, _: ClickModifiers| {
                placeholder_search_engines().set_suggestions(on)
            }),
        ))
        .child(
            Checkbox::new(src.history())
                .label("Pages from history")
                .build(
                    &theme,
                    Some(|_: &mut S, on: bool, _: ClickModifiers| {
                        placeholder_search_engines().set_history(on)
                    }),
                ),
        );
    let suggest = Row::<S>::new()
        .anchor(SettingId::ProfilesSuggestWhileTyping)
        .child(checks)
        .build();

    SectionHeader::new()
        .title("Search")
        .build::<S>()
        .into_iter()
        .chain(group(
            None,
            [
                notice,
                engine,
                other,
                suggest,
                setting_toggle::<S>(SettingId::ProfilesShowSelectionSearch, None),
            ],
        ))
        .collect()
}

/// `OtherEnginesPage` (ProfileSearch.tsx:68-102): the custom engines with the Add button, then the engines that
/// extensions add.
pub fn other_engines_page<S: Host>() -> El {
    let theme = use_theme();
    let favicons = PlaceholderFavicons::themed(theme.roles.dark);
    let src = placeholder_search_engines();
    let engines = src.engines();
    let selected = src.default_id();
    let locked = src.controlling_extension().is_some();
    let row_of = |e: &SearchEngine, editable: bool| {
        engine_row::<S>(e, selected == e.id, locked, editable, &*favicons)
    };

    let entry = setting(SettingId::ProfilesOtherEngines);
    let mut header = SectionHeader::new().title(entry.title.clone()).action(
        Push::new("Add…")
            .icon("plus")
            .build(&theme, |s: &mut S| open_sheet(s, None)),
    );
    if let Some(description) = entry.description.clone() {
        header = header.description(description);
    }
    let custom: Vec<Option<El>> = engines
        .iter()
        .filter(|e| e.custom)
        .map(|e| row_of(e, e.id != "custom"))
        .collect();
    let custom = if custom.is_empty() {
        vec![
            Row::<S>::new()
                .title("No custom search engines")
                .description("Add one with a URL where %s stands for the search terms.")
                .build(),
        ]
    } else {
        custom
    };
    let from_extensions: Vec<Option<El>> = engines
        .iter()
        .filter(|e| e.extension.is_some())
        .map(|e| row_of(e, false))
        .collect();
    let extensions = (!from_extensions.is_empty()).then(|| {
        SectionHeader::new()
            .title("From extensions")
            .description("Some extensions can add search engines to Ria.")
            .build::<S>()
            .into_iter()
            .chain(group(None, from_extensions))
    });

    profile_sub_page(
        col()
            .children(header.build::<S>())
            .children(group(None, custom))
            .children(extensions.into_iter().flatten()),
    )
}

/// `EngineRow` (ProfileSearch.tsx:104-127).
fn engine_row<S: Host>(
    engine: &SearchEngine,
    selected: bool,
    locked: bool,
    editable: bool,
    favicons: &dyn FaviconSource,
) -> Option<El> {
    let theme = use_theme();
    let description = match &engine.extension {
        Some(ext) => {
            let by = if ext.name.is_empty() {
                "an extension"
            } else {
                ext.name.as_str()
            };
            if engine.keyword.is_empty() {
                format!("Added by {by}")
            } else {
                format!("{} · Added by {by}", engine.keyword)
            }
        }
        None if engine.custom => format!("{} · {}", engine.keyword, engine.url),
        None => engine.keyword.clone(),
    };
    let mut row_ = Row::<S>::new()
        .icon(site_favicon(
            favicons,
            &engine_host(&engine.url),
            ria_state::profiles::DEFAULT_PROFILE_ID,
            FAVICON,
        ))
        .title(engine.name.clone())
        .description(description);
    if editable {
        let lit = EDIT_LIT.with(|l| l.borrow_mut().entry(engine.id.clone()).or_default().clone());
        let edited = engine.clone();
        row_ = row_.child(
            IconButton::new("pencil")
                .size(IconSize::M)
                .tooltip("Edit")
                .build(
                    &theme,
                    &lit,
                    move |s: &mut S, _| open_sheet(s, Some(edited.clone())),
                    None,
                ),
        );
    }
    let mark = if selected {
        row()
            .gap(space::XS)
            .min_w(DEFAULT_WIDTH)
            .items_center()
            .justify_end()
            .child(el().size(CHECK, CHECK).center().child(symbol(
                "checkmark",
                11.0,
                WeightName::Semibold,
                theme.roles.form_accent,
            )))
            .child(
                Text::new("Default")
                    .size(TypeSize::Small)
                    .tone(|r| r.text_secondary)
                    .build(),
            )
    } else {
        let id = engine.id.clone();
        el().min_w(DEFAULT_WIDTH).child(
            Push::new("Make Default")
                .disabled(locked)
                .build(&theme, move |_: &mut S| {
                    placeholder_search_engines().set_default(&id)
                }),
        )
    };
    row_.child(mark).build()
}
