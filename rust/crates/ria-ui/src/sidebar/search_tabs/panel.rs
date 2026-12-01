// Ported from ardia apps/browser/src/components/sidebar/SearchTabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SearchTabs` and `SearchPanel` (`SearchTabs.tsx:25-122`): the press layer, the panel, the field and the list.
//!
//! Changes from Ardia:
//! - The query and the selection live in `Ui::search_tabs`, because a Rune handler gets the host state. A
//!   selection that belongs to an older query reads as row 0, which is the reset of `onChangeText`.
//! - The list is keyed by its query, so a new query draws it from the top (`scrollTo({ y: 0 })`).
//! - The window width is the width of the overlay layer of the last frame.
//! - Rune has no blur event for a field at the pinned revision, so a blur does not close the panel.

use rune::{Cx, El, ScrollSpec, TextEdit, Tx, col, el};

use super::placeholder::{Row, RowKind, placeholder_window_width};
use super::ranking::{MAX_ROWS, ROW, Section, move_selection, scroll_for, sections};
use super::result_row::section_list;
use crate::host::{Host, StripAction};
use crate::route::Route;
use crate::sidebar::kit::tokens::sidebar_shadow::SEARCH_TABS;
use crate::ui::controls::{FieldKeys, SearchField, SearchLook};
use crate::ui::floating::Panel;
use crate::ui::primitives::Divider;
use crate::ui::theme::look::{RadiusName, radius};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// The local state of the panel: the field and the selected row (`SearchTabs.tsx:32-33`). Ardia keeps it in the
/// panel's React state; here it is `Ui::search_tabs`, and [`close`] empties it.
#[derive(Clone, Default)]
pub struct SearchTabsUi {
    pub query: TextEdit,
    pub selected: usize,
    /// The query that `selected` belongs to: a new query selects row 0 again (`SearchTabs.tsx:87-91`).
    pub selected_query: String,
}

/// The width of the panel (`WIDTH`, `SearchTabs.tsx:17`).
pub const WIDTH: f32 = 560.0;
/// The space from the top of the window to the panel (`SearchTabs.tsx:80`).
pub const TOP: f32 = 56.0;
/// The least space between the panel and a side of the window (`SearchTabs.tsx:80`).
pub const MARGIN: f32 = 12.0;
/// The height of the field row (`FIELD_ROW`, `SearchTabs.tsx:20`).
const FIELD_ROW: f32 = 50.0;
/// The key of the overlay layer of `crate::shell`, which spans the window.
const OVERLAY_LAYER: &str = "overlays";

/// The left edge and the width of the panel in a window `window_width` wide (`SearchTabs.tsx:80`).
pub fn panel_frame(window_width: f32) -> (f32, f32) {
    let left = MARGIN.max((window_width - WIDTH) / 2.0);
    (left, WIDTH.min(window_width - 2.0 * MARGIN))
}

/// The open tabs of the profile from `Providers::tabs`, the store the strip reads (`searchTabs.ts:18-30`).
fn open_rows<S: Host>(state: &S) -> Vec<Row> {
    state
        .ui()
        .providers
        .tabs()
        .tabs()
        .into_iter()
        .map(|tab| Row {
            kind: RowKind::Tab,
            current: tab.active && tab.window == 1,
            location: (tab.window != 1).then(|| format!("Window {}", tab.window)),
            id: tab.row.id,
            title: tab.row.title,
            url: tab.url,
            ..Row::default()
        })
        .collect()
}

/// The recently closed tabs of the profile from `Providers::tabs`, the last closed first (`searchTabs.ts:31-48`).
fn closed_rows<S: Host>(state: &S) -> Vec<Row> {
    let tabs = state.ui().providers.tabs().closed();
    tabs.into_iter()
        .map(|tab| Row {
            kind: RowKind::Closed,
            id: tab.row.id,
            title: tab.row.title,
            url: tab.url,
            ..Row::default()
        })
        .collect()
}

/// The sections for `query` (`SearchTabs.tsx:45-56`).
fn sections_for<S: Host>(state: &S, query: &str) -> [Section; 2] {
    sections(query, open_rows(state), closed_rows(state))
}

fn all_rows(sections: [Section; 2]) -> Vec<Row> {
    sections.into_iter().flat_map(|s| s.rows).collect()
}

/// The key of the list for `query`: a new query is a new list, which starts at the top.
fn list_key(query: &str) -> String {
    format!("search-tabs-list:{query}")
}

/// The selection that shows: row 0 unless the stored selection belongs to this query.
fn selection<S: Host>(s: &S) -> usize {
    let search = &s.ui().search_tabs;
    if search.selected_query == search.query.text {
        search.selected
    } else {
        0
    }
}

fn select<S: Host>(s: &mut S, index: usize) {
    let search = &mut s.ui_mut().search_tabs;
    search.selected = index;
    search.selected_query = search.query.text.clone();
}

/// `close` (`SearchTabs.tsx:58`): the panel leaves the overlay layer, and its state empties for the next open.
fn close<S: Host>(s: &mut S) {
    let ui = s.ui_mut();
    ui.overlays.retain(|route| *route != Route::SearchTabs);
    ui.search_tabs = Default::default();
}

/// `choose` (`SearchTabs.tsx:59-64`): close first, then switch to the tab.
fn choose<S: Host>(s: &mut S, index: usize) {
    let Some(row) = all_rows(sections_for(s, &s.ui().search_tabs.query.text))
        .into_iter()
        .nth(index)
    else {
        return;
    };
    close(s);
    if row.kind == RowKind::Tab {
        s.strip(StripAction::Select(row.id));
    }
}

/// `move` (`SearchTabs.tsx:65-69`): the arrows step the selection, clamped, and the list keeps it in view.
fn step<S: Host>(s: &mut S, delta: i8, tx: &mut Tx) {
    let query = s.ui().search_tabs.query.text.clone();
    let len = all_rows(sections_for(s, &query)).len();
    let next = move_selection(selection(s), delta.into(), len);
    select(s, next);
    tx.scroll_to_instant(list_key(&query), 0.0, scroll_for(next));
}

/// The Search Tabs overlay. The shell draws it while `Route::SearchTabs` is in the overlay layer, which is
/// `sidebarUi.searchTabs === windowId` (`SearchTabs.tsx:25-28`).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let search = &state.ui().search_tabs;
    let query = search.query.text.clone();
    let window_width = cx
        .layout_size(OVERLAY_LAYER)
        .map_or_else(placeholder_window_width, |[width, _]| width);
    let (left, width) = panel_frame(window_width);

    let keys = FieldKeys {
        submit: Some(Box::new(|s: &mut S, _shift, _tx: &mut Tx| {
            choose(s, selection(s))
        })),
        escape: Some(Box::new(|s: &mut S, _tx: &mut Tx| close(s))),
        arrow: Some(Box::new(step::<S>)),
        extra: Vec::new(),
    };
    let field = SearchField::new(
        &search.query,
        |s: &mut S| &mut s.ui_mut().search_tabs.query,
        "Search Tabs",
    )
    .look(SearchLook::Bare)
    .autofocus()
    .keys(keys)
    .build(&theme)
    .label("Search Tabs");

    let list = section_list(
        &sections_for(state, &query),
        &query,
        selection(state),
        |s: &mut S, index, _tx: &mut Tx| select(s, index),
        |s: &mut S, index, _tx: &mut Tx| choose(s, index),
    )
    .key(list_key(&query))
    .scroll(ScrollSpec {
        stick_bottom: false,
    })
    .max_h(ROW * MAX_ROWS as f32 + 60.0);

    let panel = Panel::new(radius(RadiusName::Sheet))
        .shadow(SEARCH_TABS)
        .build()
        .absolute(left, TOP)
        .w(width)
        .child(
            col()
                .w_full()
                .pb(space::S)
                .child(
                    rune::row()
                        .h(FIELD_ROW)
                        .items_center()
                        .px(space::XL)
                        .child(field.grow(1.0)),
                )
                .child(Divider::new().build())
                .child(list),
        );

    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(close::<S>),
        )
        .child(panel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_centres_and_keeps_a_12_point_margin() {
        assert_eq!(panel_frame(1200.0), (320.0, 560.0));
        assert_eq!(panel_frame(420.0), (12.0, 396.0));
    }
}
