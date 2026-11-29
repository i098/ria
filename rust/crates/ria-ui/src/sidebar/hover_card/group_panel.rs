// Ported from ardia apps/browser/src/components/sidebar/GroupPanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The group panel (`GroupPanel.tsx`) and its rows (`apps/browser/src/state/sidebar/groupPanelRows.ts`): a search
//! field over the tabs of a group, newest use first.
//!
//! Changes from Ardia:
//! - The query lives in `Ui::hover_card`, because a Rune field binds to the host state. The selection, the scroll
//!   offset and the focus handover live in the card state of [`super::card`]. The list is keyed by its query,
//!   so a new query starts at the top, and the change of the query selects row 0 (`onChangeText`,
//!   `GroupPanel.tsx:136-142`).
//! - Rune has no blur event for a field at the pinned revision. The card notes a blur when the field had the focus
//!   and lost it ([`field_blurred`]).
//! - The key responder is saved at once by the placeholder, so the field takes the focus in the same change.

use std::collections::HashSet;

use ria_core::fuzzy::fuzzy_score;
use ria_core::omnibox::omnibox::host_of;
use ria_state::browser::tab_title;
use ria_state::shared::time::ago;
use rune::{El, ScrollSpec, Tx, col, el, row};

use super::card::{CardState, Favicons, HandBack, PanelState, act, hand_back, pin_of, with_state};
use super::placeholder::{
    CardActions, CardFacts, CardFixture, CardTab, GroupNode, GroupPanelKeys, GroupRows, WINDOW,
};
use crate::host::Host;
use crate::sidebar::kit::hover::HoverCardBox;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::ui::controls::{FieldKeys, SearchField, SearchLook};
use crate::ui::floating::popover::panel;
use crate::ui::floating::{MenuRow, menu_separator, popover_surface};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::hairline;
use crate::ui::theme::use_theme;

/// `WIDTH` (`GroupPanel.tsx:19`).
pub const WIDTH: f32 = 264.0;
/// `SEARCH_ROW` (`GroupPanel.tsx:20`).
pub const SEARCH_ROW: f32 = 44.0;
/// `SEPARATOR` (`GroupPanel.tsx:21`): the hairline and its gap above and below.
pub const SEPARATOR: f32 = hairline::PANEL + panel::SEPARATOR_GAP * 2.0;
/// `ROW` (`GroupPanel.tsx:22`).
pub const ROW: f32 = 44.0;
/// `LIST_PAD` (`GroupPanel.tsx:23`): the pad that puts a row's icon on the panel inset.
pub const LIST_PAD: f32 = panel::INSET - (ROW - panel::ICON_SLOT) / 2.0;
/// `MAX_ROWS` (`GroupPanel.tsx:24`).
pub const MAX_ROWS: usize = 7;
/// `EDGE` (`GroupPanel.tsx:25`): the least space between the panel and the top or bottom of the window.
pub const EDGE: f32 = 8.0;
/// The key of the field, for the focus handover.
pub const FIELD_KEY: &str = "hover-card-group-field";

/// A row of the panel (`Row`, `GroupPanel.tsx:30`).
#[derive(Clone, Debug, PartialEq)]
pub struct PanelRow {
    pub id: String,
    pub title: String,
    pub url: String,
    pub used_at: f64,
    pub favicon: Option<String>,
    pub icon: Option<String>,
    pub profile_id: String,
}

/// `groupTabIds` (`groupPanelRows.ts:6-24`): the tabs of the group, then of its child groups depth first, each
/// tab once.
pub fn group_tab_ids(groups: &[GroupNode], group_id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen_groups: Vec<&str> = Vec::new();
    let mut seen_tabs: HashSet<&str> = HashSet::new();
    fn walk<'a>(
        groups: &'a [GroupNode],
        id: &str,
        seen_groups: &mut Vec<&'a str>,
        seen_tabs: &mut HashSet<&'a str>,
        out: &mut Vec<String>,
    ) {
        let Some(group) = groups.iter().find(|g| g.id == id) else {
            return;
        };
        if seen_groups.contains(&group.id.as_str()) {
            return;
        }
        seen_groups.push(&group.id);
        for tab in &group.tab_ids {
            if seen_tabs.insert(tab.as_str()) {
                out.push(tab.clone());
            }
        }
        for child in groups.iter().filter(|g| g.parent.as_deref() == Some(id)) {
            walk(groups, &child.id, seen_groups, seen_tabs, out);
        }
    }
    walk(groups, group_id, &mut seen_groups, &mut seen_tabs, &mut out);
    out
}

// The fixture reads its groups through the walk here, so the placeholder does not read this file.
impl GroupRows for CardFixture {
    fn group_exists(&self, group: &str) -> bool {
        self.groups.iter().any(|g| g.id == group)
    }
    fn tab_ids(&self, group: &str) -> Vec<String> {
        group_tab_ids(&self.groups, group)
    }
    fn tabs(&self, ids: &[String]) -> Vec<CardTab> {
        ids.iter()
            .filter_map(|id| CardFacts::tab(self, id))
            .collect()
    }
    fn last_used(&self, _window: &str, tab: &str) -> Option<f64> {
        self.shared_last_used
            .iter()
            .find(|(id, _)| id == tab)
            .map(|(_, at)| *at)
    }
}

/// `byRecentUse` (`groupPanelRows.ts:26`): the newest use first; a stable sort, as `Array.prototype.sort` is.
pub fn by_recent_use(mut rows: Vec<PanelRow>) -> Vec<PanelRow> {
    rows.sort_by(|a, b| b.used_at.total_cmp(&a.used_at));
    rows
}

/// `matchingRows` (`groupPanelRows.ts:28-40`): the rows that match `query`, best first. The score is the best of
/// the title, the host × 0.9 and the URL × 0.6; a row that scores nothing but holds the query in its title or URL
/// scores 1. Equal scores keep the input order.
pub fn matching_rows(query: &str, rows: Vec<PanelRow>) -> Vec<PanelRow> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return rows;
    }
    let mut scored: Vec<(f64, PanelRow)> = rows
        .into_iter()
        .filter_map(|row| {
            let score = (fuzzy_score(&q, &row.title) as f64)
                .max(fuzzy_score(&q, &host_of(&row.url)) as f64 * 0.9)
                .max(fuzzy_score(&q, &row.url) as f64 * 0.6);
            let contains =
                row.title.to_lowercase().contains(&q) || row.url.to_lowercase().contains(&q);
            let score = if score > 0.0 {
                score
            } else if contains {
                1.0
            } else {
                0.0
            };
            (score > 0.0).then_some((score, row))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().map(|(_, row)| row).collect()
}

/// `useGroupRows` (`GroupPanel.tsx:32-42`): the rows of the group, with the last use from the shared folder of
/// the window when it shows one.
pub fn group_rows(source: &impl GroupRows, group_id: &str, window: &str) -> Vec<PanelRow> {
    let tabs: Vec<CardTab> = source.tabs(&source.tab_ids(group_id));
    by_recent_use(
        tabs.into_iter()
            .map(|t| PanelRow {
                used_at: source.last_used(window, &t.id).unwrap_or(t.last_active_at),
                title: tab_title(&t.url, &t.title, t.custom_title.as_deref()),
                id: t.id,
                url: t.url,
                favicon: t.favicon,
                icon: t.custom_icon,
                profile_id: t.profile_id,
            })
            .collect(),
    )
}

/// The height of the list for `all` rows (`GroupPanel.tsx:59`): at least one row and at most [`MAX_ROWS`].
pub fn list_height(all: usize) -> f32 {
    LIST_PAD * 2.0 + all.clamp(1, MAX_ROWS) as f32 * ROW
}

/// The height of the panel (`GroupPanel.tsx:60`).
pub fn panel_height(all: usize) -> f32 {
    SEARCH_ROW + SEPARATOR + list_height(all)
}

/// The top of the panel (`GroupPanel.tsx:62`): the card's top, kept [`EDGE`] inside the window.
pub fn panel_top(card_top: f32, window_height: f32, panel_height: f32) -> f32 {
    EDGE.max(card_top.min(window_height - panel_height - EDGE))
}

/// `reveal` (`GroupPanel.tsx:99-103`): the scroll offset that shows row `index` of a list `list_height` tall
/// scrolled to `offset`, or `None` when it shows already.
pub fn reveal(index: usize, offset: f32, list_height: f32) -> Option<f32> {
    let row_top = LIST_PAD + index as f32 * ROW;
    if row_top - LIST_PAD < offset {
        Some(row_top - LIST_PAD)
    } else if row_top + ROW + LIST_PAD > offset + list_height {
        Some(row_top + ROW + LIST_PAD - list_height)
    } else {
        None
    }
}

/// The selection that shows (`current`, `GroupPanel.tsx:58`): the stored row, inside the rows.
pub fn current(panel: &PanelState, rows: usize) -> usize {
    panel.selected.min(rows.saturating_sub(1))
}

fn list_key(group: &str, query: &str) -> String {
    format!("hover-card-group-list:{group}:{query}")
}

fn query_of<S: Host>(s: &S) -> String {
    s.ui().hover_card.query.text.trim().to_owned()
}

fn rows_now(st: &CardState, group: &str, query: &str) -> Vec<PanelRow> {
    matching_rows(query, group_rows(&st.fixture, group, WINDOW))
}

/// `takeFocus` (`GroupPanel.tsx:64-72`): save the key responder, then focus the field.
fn take_focus<S: Host>(s: &mut S) {
    let took = with_state(|st| {
        if st.panel.focused {
            return false;
        }
        st.panel.focused = true;
        st.panel.origin = st.fixture.save_key_responder(WINDOW);
        true
    });
    if took {
        s.ui_mut().hover_card.query.focused = true;
    }
}

/// The field lost the focus (`onBlur`, `GroupPanel.tsx:144-151`): drop the saved responder and the hold.
pub fn field_blurred(st: &mut CardState) {
    if !st.panel.focused {
        return;
    }
    st.panel.focused = false;
    st.panel.saw_focus = false;
    if let Some(from) = st.panel.origin.take() {
        st.fixture.discard_key_responder(from);
    }
    st.store.hold_hover(false);
}

/// `onChangeText` (`GroupPanel.tsx:136-142`), for the change of `query`: hold the card while the focused field
/// has text, and select row 0 again. The scroll resets through the query key of the list.
pub fn query_changed(st: &mut CardState, query: &str) {
    let held = st.panel.focused && !query.trim().is_empty();
    st.store.hold_hover(held);
    st.panel.offset = 0.0;
    st.panel.selected = 0;
}

/// `close` (`GroupPanel.tsx:110-113`).
fn close<S: Host>(s: &mut S, tx: &mut Tx) {
    act(s, tx, |st| {
        st.store.dismiss_hover();
        hand_back(st, HandBack::Origin);
    });
}

/// The tab that a choice opens: the row of a press, or the selected row for Enter.
pub fn chosen(st: &CardState, group: &str, query: &str, index: Option<usize>) -> Option<String> {
    let rows = rows_now(st, group, query);
    rows.get(index.unwrap_or_else(|| current(&st.panel, rows.len())))
        .map(|row| row.id.clone())
}

/// `choose` (`GroupPanel.tsx:114-119`): open the tab, dismiss the card, and hand the focus to the page.
fn choose<S: Host>(s: &mut S, tx: &mut Tx, group: &str, index: Option<usize>) {
    let query = query_of(s);
    act(s, tx, |st| {
        let Some(id) = chosen(st, group, &query, index) else {
            return;
        };
        st.store.dismiss_hover();
        st.fixture.click_tab(WINDOW, &id);
        hand_back(st, HandBack::Page);
    });
}

/// `move` (`GroupPanel.tsx:104-109`).
fn step<S: Host>(s: &mut S, group: &str, delta: i8, tx: &mut Tx) {
    let query = query_of(s);
    with_state(|st| {
        let len = rows_now(st, group, &query).len();
        if len == 0 {
            return;
        }
        let at = current(&st.panel, len) as isize + delta as isize;
        let next = at.clamp(0, len as isize - 1) as usize;
        st.panel.selected = next;
        let all = group_rows(&st.fixture, group, WINDOW).len();
        if let Some(y) = reveal(next, st.panel.offset, list_height(all)) {
            st.panel.offset = y;
            tx.scroll_to_instant(list_key(group, &query), 0.0, y);
        }
    });
}

/// `GroupPanel` (`GroupPanel.tsx:44-179`) for `group`, at `at` in a window `window_height` tall. `live` says
/// that the hover is still on this group. Nothing shows when the group is gone.
pub fn group_panel<S: Host>(
    state: &S,
    st: &CardState,
    group: &str,
    at: HoverCardBox,
    window_height: f32,
    now: f64,
) -> Option<El> {
    if !st.fixture.group_exists(group) {
        return None;
    }
    let theme = use_theme();
    let edit = &state.ui().hover_card.query;
    let query = edit.text.trim().to_owned();
    let all = group_rows(&st.fixture, group, WINDOW);
    let all_len = all.len();
    let rows = matching_rows(&query, all);
    let selected = current(&st.panel, rows.len());
    let height = panel_height(all_len);
    let (left, top, right) = pin_of(at);
    let top = panel_top(top, window_height, height);

    let (g_submit, g_arrow) = (group.to_owned(), group.to_owned());
    let keys = FieldKeys {
        submit: Some(Box::new(move |s: &mut S, _shift, tx: &mut Tx| {
            choose(s, tx, &g_submit, None)
        })),
        escape: Some(Box::new(|s: &mut S, tx: &mut Tx| close(s, tx))),
        arrow: Some(Box::new(move |s: &mut S, delta, tx: &mut Tx| {
            step(s, &g_arrow, delta, tx)
        })),
        extra: Vec::new(),
    };
    let field = SearchField::new(
        edit,
        |s: &mut S| &mut s.ui_mut().hover_card.query,
        "Search Tabs",
    )
    .look(SearchLook::Bare)
    .keys(keys)
    .build(&theme)
    .key(FIELD_KEY)
    .label("Search Tabs");

    let images = Favicons::themed(theme.dark);
    let mut list = col()
        .key(list_key(group, &query))
        .w(WIDTH)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .h(list_height(all_len))
        .py(LIST_PAD)
        .on_scroll_offset(|at| with_state(|st| st.panel.offset = at.offset[1]));
    if rows.is_empty() {
        let line = if query.is_empty() {
            "No tabs".to_owned()
        } else {
            format!("No tabs match \u{201c}{query}\u{201d}")
        };
        list = list.child(
            row()
                .h(ROW)
                .w(WIDTH)
                .px(panel::INSET)
                .items_center()
                .child(Text::new(line).tone(|r| r.text_tertiary).lines(1).build()),
        );
    }
    for (i, r) in rows.iter().enumerate() {
        let icon = tab_icon(
            &theme,
            &images,
            &TabIcon {
                tab_id: Some(r.id.clone()),
                url: r.url.clone(),
                favicon: r.favicon.clone(),
                icon: r.icon.clone(),
                profile_id: Some(r.profile_id.clone()),
                ..TabIcon::default()
            },
        );
        let g = group.to_owned();
        let menu_row = MenuRow::new(r.title.clone())
            .leading(icon)
            .detail(ago(r.used_at, now))
            .min_height(ROW)
            .selected(i == selected)
            .action(move |row| {
                row.on_press_tx(move |s: &mut S, tx: &mut Tx| choose(s, tx, &g, Some(i)))
            })
            .build()
            .grow(1.0);
        list = list.child(
            el().w(WIDTH)
                .on_hover_change(move |_s: &mut S, inside, _tx: &mut Tx| {
                    if inside {
                        with_state(|st| st.panel.selected = i)
                    }
                })
                .child(menu_row),
        );
    }

    let surface = popover_surface(false, || {
        col()
            .w(WIDTH)
            .h(height)
            .child(
                row()
                    .h(SEARCH_ROW)
                    .w(WIDTH)
                    .items_center()
                    .px(panel::INSET)
                    .child(field.grow(1.0)),
            )
            .child(menu_separator())
            .child(list)
    });
    let live = st.store_live(group);
    Some(
        super::card::card_pointer::<S>(surface, move |s: &mut S| {
            if live {
                take_focus(s);
            }
        })
        .pin(left, Some(top), right, None)
        .w(WIDTH)
        .h(height),
    )
}
