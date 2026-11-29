// Ported from ardia apps/browser/src/components/sidebar/GroupPanel.tsx and
// apps/browser/src/state/sidebar/groupPanelRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of those files, with changes.

//! The group panel (`GroupPanel.tsx`) and its rows (`groupPanelRows.ts`): a search field over the tabs of a group,
//! newest use first.
//!
//! Changes from Ardia:
//! - The query lives in `Ui::hover_card`, because a Rune field binds to the host state. The selection, the scroll
//!   offset and the focus handover live in the card state of [`super::card`]. A selection that belongs to an older
//!   query reads as row 0, and the list is keyed by its query, so a new query starts at row 0 and at the top
//!   (`onChangeText`, `GroupPanel.tsx:136-142`).
//! - Rune has no blur event for a field at the pinned revision. The card notes a blur when the field had the focus
//!   and lost it ([`field_blurred`]).
//! - The key responder is saved at once by the placeholder, so the field takes the focus in the same change.

use ria_core::fuzzy::fuzzy_score;
use ria_core::omnibox::omnibox::host_of;
use ria_state::browser::tab_title;
use ria_state::shared::time::ago;
use rune::{El, ScrollSpec, Tx, col, el, row};

use super::card::{CardState, Favicons, sync, with_state};
use super::placeholder::{CardActions, CardTab, GroupPanelKeys, GroupRows, SavedResponder, WINDOW};
use crate::host::Host;
use crate::sidebar::kit::hover::{HoverCardBox, HoverStore};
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
/// `NOW_TICK_MS` (`GroupPanel.tsx:26`).
pub const NOW_TICK_MS: f64 = 30_000.0;
/// The key of the field, for the focus handover.
pub const FIELD_KEY: &str = "hover-card-group-field";

/// A group as the walk reads it (`GroupPanelGroup`, `groupPanelRows.ts:3`), with its id.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupNode {
    pub id: String,
    pub parent: Option<String>,
    pub tab_ids: Vec<String>,
}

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
    fn walk<'a>(
        groups: &'a [GroupNode],
        id: &str,
        seen_groups: &mut Vec<&'a str>,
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
            if !out.contains(tab) {
                out.push(tab.clone());
            }
        }
        for child in groups.iter().filter(|g| g.parent.as_deref() == Some(id)) {
            walk(groups, &child.id, seen_groups, out);
        }
    }
    walk(groups, group_id, &mut seen_groups, &mut out);
    out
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

/// The state of the panel that Ardia keeps in refs and in React state (`GroupPanel.tsx:48-55`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelState {
    pub selected: usize,
    /// The query that `selected` belongs to: a new query selects row 0 again.
    pub selected_query: String,
    /// `offset`: the scroll offset of the list.
    pub offset: f32,
    /// `focused`: the panel took the keyboard focus.
    pub focused: bool,
    /// `origin`: the key responder saved when it took the focus.
    pub origin: Option<SavedResponder>,
    /// The field had the focus in the last change, so losing it is a blur.
    pub saw_focus: bool,
}

/// The selection that shows for `query`: row 0 unless the stored one belongs to it, clamped to the rows
/// (`current`, `GroupPanel.tsx:58`).
pub fn current(panel: &PanelState, query: &str, rows: usize) -> usize {
    let selected = if panel.selected_query == query {
        panel.selected
    } else {
        0
    };
    selected.min(rows.saturating_sub(1))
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

/// Where the focus goes when the panel lets it go (`handBack`, `GroupPanel.tsx:73-86`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandBack {
    Origin,
    Page,
}

/// `handBack` (`GroupPanel.tsx:73-86`): release the hold, then restore the saved responder, or hand the focus to
/// the page after a choice or when nothing was saved or the restore failed.
pub fn hand_back(st: &mut CardState, to: HandBack) {
    if !st.panel.focused {
        return;
    }
    st.panel.focused = false;
    st.panel.saw_focus = false;
    st.store.hold_hover(false);
    let from = st.panel.origin.take();
    match (to, from) {
        (HandBack::Origin, Some(from)) => {
            if !st.fixture.restore_key_responder(from) {
                st.fixture.return_focus_to_page(WINDOW);
            }
        }
        (_, from) => {
            if let Some(from) = from {
                st.fixture.discard_key_responder(from);
            }
            st.fixture.return_focus_to_page(WINDOW);
        }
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
/// has text. The selection and the scroll reset through the query key of each.
pub fn query_changed(st: &mut CardState, query: &str) {
    let held = st.panel.focused && !query.trim().is_empty();
    st.store.hold_hover(held);
    st.panel.offset = 0.0;
}

/// `close` (`GroupPanel.tsx:110-113`).
fn close<S: Host>(s: &mut S) {
    with_state(|st| {
        st.store.dismiss_hover();
        hand_back(st, HandBack::Origin);
    });
    sync(s);
}

/// `choose` (`GroupPanel.tsx:114-119`).
fn choose<S: Host>(s: &mut S, group: &str, index: usize) {
    let query = query_of(s);
    with_state(|st| {
        let rows = rows_now(st, group, &query);
        let Some(row) = rows.get(current(&st.panel, &query, rows.len()).max(index)) else {
            return;
        };
        let id = row.id.clone();
        st.store.dismiss_hover();
        st.fixture.click_tab(WINDOW, &id);
        hand_back(st, HandBack::Page);
    });
    sync(s);
}

/// `move` (`GroupPanel.tsx:104-109`).
fn step<S: Host>(s: &mut S, group: &str, delta: i8, tx: &mut Tx) {
    let query = query_of(s);
    with_state(|st| {
        let len = rows_now(st, group, &query).len();
        if len == 0 {
            return;
        }
        let at = current(&st.panel, &query, len) as isize + delta as isize;
        let next = at.clamp(0, len as isize - 1) as usize;
        st.panel.selected = next;
        st.panel.selected_query = query.clone();
        let all = group_rows(&st.fixture, group, WINDOW).len();
        if let Some(y) = reveal(next, st.panel.offset, list_height(all)) {
            st.panel.offset = y;
            tx.scroll_to_instant(list_key(group, &query), 0.0, y);
        }
    });
}

fn select<S: Host>(s: &mut S, index: usize) {
    let query = query_of(s);
    with_state(|st| {
        st.panel.selected = index;
        st.panel.selected_query = query;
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
    let selected = current(&st.panel, &query, rows.len());
    let height = panel_height(all_len);
    let (left, top, right) = match at {
        HoverCardBox::Left { left, top } => (Some(left), top, None),
        HoverCardBox::Right { right, top } => (None, top, Some(right)),
    };
    let top = panel_top(top, window_height, height);

    let (g_submit, g_arrow) = (group.to_owned(), group.to_owned());
    let keys = FieldKeys {
        submit: Some(Box::new(move |s: &mut S, _shift, _tx: &mut Tx| {
            choose(s, &g_submit, 0)
        })),
        escape: Some(Box::new(|s: &mut S, _tx: &mut Tx| close(s))),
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
            .on_press(move |s: &mut S| choose(s, &g, i))
            .build()
            .grow(1.0);
        list = list.child(
            el().w(WIDTH)
                .on_hover_change(move |s: &mut S, inside, _tx: &mut Tx| {
                    if inside {
                        select(s, i)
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

impl CardState {
    /// `live` (`GroupPanel.tsx:47`): the hover is on this group of the window.
    pub fn store_live(&self, group: &str) -> bool {
        live_in(&self.store, group)
    }
}

/// The hover of `store` is on `group` in the window of the route.
pub fn live_in(store: &HoverStore, group: &str) -> bool {
    use crate::sidebar::kit::placeholder::HoverFeed;
    store.hover().is_some_and(|h| {
        h.kind == ria_state::sidebar::HoverKind::Group && h.id == group && h.window_id == WINDOW
    })
}
