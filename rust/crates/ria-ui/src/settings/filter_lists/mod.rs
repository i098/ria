// Ported from ardia apps/browser/src/components/settings/panes/FilterListsPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Filter lists page of Settings › General (issue #274): the content blocker's lists, the sites without
//! blocking and the hidden elements.
//!
//! - [`filter_lists_page`]: `FilterListsPage`, the body of the place General › `filterLists`.
//! - [`view`]: the screen of the route `settings-filter-lists`: the page at the width of a Settings pane, with the
//!   Settings sheet slot over it.
//! - [`filter_lists_sheet`]: the lists, the add field and the Advanced Ad Block Settings sheet.
//!   [`hidden_elements_section`]: the hidden elements. [`placeholder`]: the stores Ria does not have yet.
//!
//! Changes from Ardia:
//! - The field, the note and the chosen profile live in [`FilterListsUi`], a field of the window's `Ui`, as Rune keeps
//!   no `useState`. A note shows while the field holds the text it was set for, so typing clears it.
//! - The retry and recheck timers of `useContentBlocker` and `CustomLists` run in [`poll`], which a host calls from
//!   its poll hook, as it calls the Settings window's.
//! - `RIA_FILTER_LISTS_SCENE` starts the page in a state: `unavailable` (the blocker does not answer), `add-error`
//!   (a bad address was added) or `sheet` (the Advanced Ad Block Settings sheet is open).

pub mod filter_lists_sheet;
pub mod hidden_elements_section;
pub mod placeholder;

pub use filter_lists_sheet::{CATEGORIES, use_content_blocker, write_blocker};

use std::cell::{Cell, RefCell};
use std::time::Duration;

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{Cx, El, ScrollSpec, TextEdit, Tx, col};

use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{
    Row, SectionHeader, group, pane_sub_page, use_settings_colors, with_settings_pane,
};
use crate::settings::index::{SettingId, SettingsPane, setting};
use crate::ui::controls::Push;
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};
use filter_lists_sheet::{
    LIST_DOWNLOAD_RECHECK, UNAVAILABLE_RETRY, add, blocker_version_note, downloading, filter_lists,
    grouped, refresh,
};
use hidden_elements_section::hidden_elements_section;
use placeholder::scene;

/// A note under the add row (FilterListsSheet.tsx:216-220).
#[derive(Clone, Debug, PartialEq)]
pub struct AddNote {
    pub text: String,
    /// An error shows in the destructive tone, any other note in the tertiary one.
    pub error: bool,
    /// The field's text when the note was set.
    pub at: String,
}

impl AddNote {
    pub fn new(text: &str, error: bool, at: String) -> Self {
        AddNote {
            text: text.to_owned(),
            error,
            at,
        }
    }
}

/// The deadlines of [`poll`], in `Tx::clock` seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timers {
    /// The next retry while the blocker does not answer (FilterListsSheet.tsx:48-61).
    pub retry: Option<f64>,
    /// The next recheck while a custom list downloads (FilterListsSheet.tsx:140-144).
    pub recheck: Option<f64>,
}

/// The state of the page, a field of [`crate::host::Ui`].
#[derive(Clone)]
pub struct FilterListsUi {
    /// `typed`: the add field.
    pub typed: TextEdit,
    pub note: Option<AddNote>,
    /// `tried`: the text that an add found to be no address.
    pub tried: Option<String>,
    /// The profile of the hidden elements; the default profile when `None`.
    pub profile: Option<String>,
    pub timers: Timers,
}

impl Default for FilterListsUi {
    /// The state `RIA_FILTER_LISTS_SCENE` names: `add-error` adds a bad address once.
    fn default() -> Self {
        let mut ui = FilterListsUi {
            typed: TextEdit::default(),
            note: None,
            tried: None,
            profile: None,
            timers: Timers::default(),
        };
        if scene() == "add-error" {
            ui.typed = TextEdit::new("not an address");
            add(&mut ui);
        }
        ui
    }
}

thread_local! {
    /// The state of the last page view, for the sheet, whose builder gets no state.
    static SHOWN: RefCell<Option<FilterListsUi>> = const { RefCell::new(None) };
    /// The scene's sheet was opened.
    static SCENE_DONE: Cell<bool> = const { Cell::new(false) };
}

/// The state of the last page view, or a fresh one.
pub fn shown_ui() -> FilterListsUi {
    SHOWN.with(|s| s.borrow().clone()).unwrap_or_default()
}

/// The next deadline of a timer that runs while `on`; `fire` is set when it ran out.
fn step(due: Option<f64>, on: bool, now: f64, every: f64, fire: &mut bool) -> Option<f64> {
    match due {
        _ if !on => None,
        None => Some(now + every),
        Some(at) if now >= at => {
            *fire = true;
            Some(now + every)
        }
        kept => kept,
    }
}

/// The page's timers, run from the host's poll hook: reload every 3 s while the blocker does not answer, and every
/// 10 s while a custom list downloads. True when the state changed.
pub fn poll<S: Host>(s: &mut S, tx: &mut Tx) -> bool {
    let now = tx.clock();
    let (blocker, unavailable) = use_content_blocker();
    let loading = blocker
        .as_ref()
        .is_some_and(|b| b.lists.iter().any(downloading));
    let t = &mut s.ui_mut().filter_lists.timers;
    let before = *t;
    let mut fire = false;
    t.retry = step(t.retry, unavailable, now, UNAVAILABLE_RETRY, &mut fire);
    t.recheck = step(t.recheck, loading, now, LIST_DOWNLOAD_RECHECK, &mut fire);
    if fire {
        refresh();
    }
    for at in [t.retry, t.recheck].into_iter().flatten() {
        tx.wake_after(Duration::from_secs_f64((at - now).max(0.0)));
    }
    fire || *t != before
}

/// The section of the sites where blocking is off (FilterListsPage.tsx:36-47).
fn allowed_hosts<S: Host>(hosts: &[String]) -> Vec<El> {
    if hosts.is_empty() {
        return Vec::new();
    }
    let theme = use_theme();
    let icons = PlaceholderFavicons::themed(theme.roles.dark);
    let rows = hosts.iter().map(|host| {
        let icon = favicon(&*icons, &FaviconProps::new(format!("https://{host}")));
        let unblock = host.clone();
        let again = Push::new("Block Again").build(&theme, move |_: &mut S| {
            let host = unblock.clone();
            write_blocker(move |src| src.set_allowed(&host, false));
        });
        Row::<S>::new()
            .icon(icon)
            .title(host.as_str())
            .child(again)
            .build()
    });
    SectionHeader::new()
        .title("Sites without blocking")
        .description("Turned off from a site's controls. Blocking applies to subdomains too.")
        .build::<S>()
        .into_iter()
        .chain(group(None, rows))
        .collect()
}

/// `FilterListsContent` (FilterListsPage.tsx:21-56).
fn filter_lists_content<S: Host>(ui: &FilterListsUi) -> El {
    let (blocker, unavailable) = use_content_blocker();
    let mut out = col().w_full();
    if unavailable {
        let retry = Push::new("Try Again").build(&use_theme(), |_: &mut S| refresh());
        let row = Row::<S>::new()
            .title("uBlock Origin isn't answering")
            .description(
                "Its settings show here once it responds. Pages keep the blocking they had.",
            )
            .child(retry)
            .build();
        out = out
            .children(SectionHeader::new().title("uBlock Origin").build::<S>())
            .children(group(None, [row]));
    }
    out = out
        .child(filter_lists::<S>(blocker.as_ref(), ui))
        .children(allowed_hosts::<S>(
            blocker.as_ref().map_or(&[][..], |b| &b.allowed_hosts),
        ))
        .children(hidden_elements_section::<S>(ui));
    if let Some(b) = &blocker {
        let note = format!(
            "{} network and {} cosmetic rules loaded. {}",
            grouped(b.stats.network_filters.unwrap_or(0)),
            grouped(b.stats.cosmetic_filters.unwrap_or(0)),
            blocker_version_note(Some(b))
        );
        out = out.child(
            col().mt(space::XL).child(
                Text::new(note)
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_tertiary)
                    .build(),
            ),
        );
    }
    out
}

/// `FilterListsPage` (FilterListsPage.tsx:13-19): the intro, and the lists where the platform has a content blocker.
pub fn filter_lists_page<S: Host>(ui: &FilterListsUi) -> El {
    let intro = setting(SettingId::GeneralFilterLists)
        .description
        .as_deref();
    let content = if PLATFORM_FEATURES.content_blocker {
        filter_lists_content::<S>(ui)
    } else {
        col()
    };
    pane_sub_page(intro, content)
}

/// Open the sheet of the scene once, as the page first lays out.
fn open_scene_sheet<S: Host>(s: &mut S, _rect: [f32; 4], tx: &mut Tx) {
    if SCENE_DONE.replace(true) || scene() != "sheet" {
        tx.live_only();
        return;
    }
    filter_lists_sheet::show::<S>(&mut s.ui_mut().settings);
}

/// The screen of the route `settings-filter-lists`: `FilterListsPage` in a Settings pane column, with the Settings
/// sheet slot over it.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let ui = &state.ui().filter_lists;
    SHOWN.with(|s| *s.borrow_mut() = Some(ui.clone()));
    let page = with_settings_pane(SettingsPane::General, || filter_lists_page::<S>(ui));
    let column = col()
        .w_full()
        .max_w(settings_layout::PANE_MAX_WIDTH)
        .px(space::XXXL)
        .child(page);
    let pane = col()
        .key("settings-filter-lists")
        .w_full()
        .h_full()
        .items_center()
        .pb(settings_layout::PANE_BOTTOM)
        .fill(use_settings_colors().window_fill)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_layout_tx(open_scene_sheet::<S>)
        .child(column);
    let mut root = col().w_full().h_full().child(pane);
    if let Some(sheet) = &state.ui().settings.sheet {
        root = root.child(col().absolute(0.0, 0.0).w_full().h_full().child(sheet()));
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_runs_only_while_on_and_fires_when_due() {
        let mut fire = false;
        assert_eq!(step(Some(5.0), false, 9.0, 3.0, &mut fire), None);
        assert_eq!(step(None, true, 1.0, 3.0, &mut fire), Some(4.0));
        assert_eq!(step(Some(4.0), true, 2.0, 3.0, &mut fire), Some(4.0));
        assert!(!fire);
        assert_eq!(step(Some(4.0), true, 4.5, 3.0, &mut fire), Some(7.5));
        assert!(fire);
    }

    #[test]
    fn a_bad_address_sets_an_error_note_and_a_good_one_clears_the_field() {
        let mut ui = FilterListsUi {
            typed: TextEdit::new("not an address"),
            ..FilterListsUi::default()
        };
        add(&mut ui);
        assert_eq!(ui.tried.as_deref(), Some("not an address"));
        assert!(
            ui.note
                .as_ref()
                .is_some_and(|n| n.error && n.at == "not an address")
        );
        ui.typed = TextEdit::new("https://easylist.to/easylist/fanboy-annoyance.txt");
        add(&mut ui);
        assert_eq!(ui.typed.text, "");
        let note = ui.note.expect("a built-in list names itself");
        assert!(!note.error);
        assert_eq!(
            note.text,
            "That's EasyList Annoyances, one of the lists below. It's on now."
        );
    }
}
