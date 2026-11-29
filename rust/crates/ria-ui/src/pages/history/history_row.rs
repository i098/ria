// Ported from ardia apps/browser/src/components/pages/HistoryRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DayHeader` and `HistoryRow` (`HistoryRow.tsx`): a day's heading, and one visit with its checkbox, time,
//! favicon, title, host and more-actions button.
//!
//! Changes from Ardia:
//! - The checkbox and the more-actions button show while the row is hovered or holds the keyboard focus: the row
//!   is a Rune hover group, and both slots fade in with it.
//!   shortcut: they show at once while the list scrolls; Ardia waits `scrollSettleMs` after the last scroll
//!   (`HistoryRow.tsx:64-70`). Wait for the scroll to settle when the list reports its scroll time.
//! - Rune has no named accessibility actions, so Select and More Actions (`HistoryRow.tsx:132-138`) are the
//!   labelled checkbox and the labelled more-actions button of the row, which stay in the accessibility tree.
//! - A row is one element of the virtual list: the first row of a day carries the day's header above it.

use ria_state::bookmarks::OpenMode;
use rune::{Color, El, KeyEvent, PopupAnchor, Tx, col, el, row};

use super::history_layout::{Layout, Row};
use crate::bookmarks::bar::source::open_mode_for;
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::pages::layout::tokens::history_row::{
    CHECKBOX, HEADER, HEADER_INSET, HEIGHT, HOST_MAX_WIDTH, MENU_BOX, TIME_WIDTH,
};
use crate::pages::layout::tokens::pages_colors;
use crate::pages::layout::{LocalClock, host_label, time_label};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{CheckSize, Checkbox, ClickModifiers, IconSize, Lit};
use crate::ui::primitives::{Divider, Text};
use crate::ui::theme::look::{RadiusName, TypeSize, radius};
use crate::ui::theme::{Theme, WeightName, space};

/// `DayHeader` (`HistoryRow.tsx:22-31`).
pub fn day_header(label: &str) -> El {
    col()
        .w_full()
        .h(HEADER)
        .justify_end()
        .pb(space::M)
        .px(HEADER_INSET)
        .child(
            Text::new(label)
                .size(TypeSize::Small)
                .weight(WeightName::Semibold)
                .tone(|r| r.text_secondary)
                .lines(1)
                .build(),
        )
}

/// The key of a row of the list: a URL holds `/`, which a key path reads as a separator.
pub fn row_key(url: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    format!("history-row-{:016x}", hasher.finish())
}

/// What the page does for the list and its rows. The page draws the list, so the list takes its actions from the
/// page instead of importing it.
pub struct Actions<S> {
    /// `toggle` (`HistoryPage.tsx:56`): flip the row, or extend from the anchor with Shift.
    pub toggle: fn(&mut S, &str, bool),
    /// Open the URLs from the page's window.
    pub open: fn(&mut S, Vec<String>, OpenMode),
    /// Open the menu of the row of the URL.
    pub menu: fn(&mut S, &str, PopupAnchor, &mut Tx),
    /// The list keys.
    pub key: fn(&mut S, &KeyEvent, &mut Tx) -> bool,
}

impl<S> Clone for Actions<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for Actions<S> {}

/// What a row reads from the page when the list builds it.
pub struct RowContext<'a, S> {
    pub theme: &'a Theme,
    pub favicons: &'a PlaceholderFavicons,
    pub clock: &'a dyn LocalClock,
    pub profile_id: &'a str,
    pub actions: Actions<S>,
    pub selected: bool,
    pub highlighted: bool,
    pub selecting: bool,
}

/// Row `i` of `layout`, with the day header above it when it opens a day.
pub fn list_item<S: Host>(layout: &Layout, i: usize, cx: &RowContext<S>) -> El {
    let item = &layout.rows[i];
    let visit = history_row(item, cx);
    if item.first {
        col()
            .w_full()
            .child(day_header(&layout.days[item.day].label))
            .child(visit)
    } else {
        visit
    }
}

/// The fill of a row: selected, under the keyboard cursor, or at rest (`HistoryRow.tsx:106-112`).
fn row_fill<S>(cx: &RowContext<S>) -> Color {
    if cx.selected {
        pages_colors(cx.theme).row_selected
    } else if cx.highlighted {
        cx.theme.row_hover
    } else {
        cx.theme.group_fill
    }
}

/// `HistoryRow` (`HistoryRow.tsx:33-156`).
pub fn history_row<S: Host>(visit: &Row, cx: &RowContext<S>) -> El {
    let Actions {
        toggle, open, menu, ..
    } = cx.actions;
    let theme = cx.theme;
    let entry = &visit.entry;
    let url = entry.url.clone();

    let check = Checkbox::new(cx.selected).size(CheckSize::S);
    let toggle_url = url.clone();
    // The name is for assistive technology only: `Checkbox::label` draws visible text over the time.
    let check = check
        .build(
            theme,
            Some(move |s: &mut S, _: bool, mods: ClickModifiers| {
                toggle(s, &toggle_url, mods.shift)
            }),
        )
        .label(if cx.selected { "Deselect" } else { "Select" });
    let mut check_slot = el().w(CHECKBOX).items_center().child(check);
    if !cx.selecting {
        check_slot = check_slot.group_opacity(0.0, 1.0);
    }

    let time = Text::new(time_label(entry.last_visit.0 as i64, cx.clock))
        .size(TypeSize::Small)
        .tone(|r| r.text_secondary)
        .lines(1)
        .build()
        .w(TIME_WIDTH);

    let mut props = FaviconProps::new(url.clone());
    props.favicon = entry.favicon.clone();
    props.profile_id = Some(cx.profile_id.to_owned());
    let title = if entry.title.is_empty() {
        &entry.url
    } else {
        &entry.title
    };
    let (press_url, middle_url) = (url.clone(), url.clone());
    let link = row()
        .grow(1.0)
        .shrink()
        .items_center()
        .gap(space::ML)
        .label(title.clone())
        .child(favicon(cx.favicons, &props))
        .child(Text::new(title.clone()).lines(1).build().shrink())
        .child(
            Text::new(host_label(&entry.url))
                .size(TypeSize::Small)
                .tone(|r| r.text_tertiary)
                .lines(1)
                .build()
                .max_w(HOST_MAX_WIDTH),
        )
        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
            let mods = tx.mods();
            if s.ui().history.selection.selected.is_empty() {
                open(s, vec![press_url.clone()], open_mode_for(mods, false));
            } else {
                toggle(s, &press_url, mods.shift);
            }
        })
        .on_middle_press(move |s: &mut S, _: &mut Tx| {
            open(s, vec![middle_url.clone()], OpenMode::Background)
        });

    let menu_key = format!("{}-more", row_key(&url));
    let (button_url, button_key) = (url.clone(), menu_key.clone());
    let more = IconButton::new("ellipsis")
        .size(IconSize::L)
        .tooltip("More actions")
        .build(theme, &Lit::new(false), |_: &mut S, _| {}, None)
        .key(menu_key)
        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
            menu(s, &button_url, PopupAnchor::Key(button_key.clone()), tx)
        });
    let menu_slot = el()
        .w(MENU_BOX)
        .items_center()
        .justify_center()
        .child(more)
        .group_opacity(0.0, 1.0);

    let r = radius(RadiusName::Panel);
    let top = if visit.first { r } else { 0.0 };
    let bottom = if visit.last { r } else { 0.0 };
    let fill = row_fill(cx);
    let menu_url = url.clone();
    let mut body = row()
        .grow(1.0)
        .items_center()
        .px(space::L)
        .gap(space::L)
        .fill(fill)
        .corners([top, top, bottom, bottom])
        .hover_group()
        .on_secondary_press(move |s: &mut S, at, tx: &mut Tx| {
            menu(s, &menu_url, PopupAnchor::from(at), tx)
        })
        .child(check_slot)
        .child(time)
        .child(link)
        .child(menu_slot);
    if !cx.selected && !cx.highlighted {
        body = body.hover(theme.row_hover);
    }

    let mut frame = col().w_full().h(HEIGHT).px(space::XL).child(body);
    if !visit.last {
        let inset = space::XL + space::L;
        frame = frame.child(Divider::new().thick().build().pin(
            Some(inset),
            None,
            Some(inset),
            Some(0.0),
        ));
    }
    frame
}
