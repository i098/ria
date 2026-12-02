// Ported from ardia apps/browser/src/components/pages/HistoryList.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `HistoryList` (`HistoryList.tsx`): the laid-out visits in a scroll view, at most [`PAGE_WIDTH`] wide.
//!
//! Changes from Ardia:
//! - Rune's virtual rows window the list: only the rows near the viewport are built, and each row keeps its
//!   identity by its URL's key while it scrolls, so the slot pool of `HistoryList.tsx:37-90` is not here.
//! - The list is the focusable element that takes the page's list keys (`HistoryPage.tsx:120-122`), and
//!   `Tx::scroll_into_view` brings the keyboard cursor into view (`HistoryList.tsx:53-59`).

use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, GrowthSpec, KeyEvent, ScrollSpec, Spring, Tx, col};

use super::history_layout::Layout;
use super::history_row::{Actions, RowContext, list_item, row_key};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::pages::layout::tokens::history_row::HEIGHT;
use crate::pages::layout::tokens::page_list::END_PAD;
use crate::pages::layout::{PAGE_WIDTH, local_clock};
use crate::ui::theme::Theme;
use crate::ui::theme::scope::with_theme_override;

/// The key of the focusable list: Arrow Down in the search moves the focus here.
pub const LIST_KEY: &str = "history-list";

/// `HistoryList`: the rows of `layout` for the engine profile `profile_id`, which act through `actions`.
pub fn history_list<S: Host>(
    layout: Rc<Layout>,
    theme: Rc<Theme>,
    profile_id: String,
    actions: Actions<S>,
) -> El {
    let keys = Rc::clone(&layout);
    let favicons = PlaceholderFavicons::themed(theme.dark);
    let clock = local_clock();
    let rows = col()
        .key("history-rows")
        .w_full()
        .max_w(PAGE_WIDTH)
        .growth(GrowthSpec {
            spring: Spring::NONE,
            ..GrowthSpec::default()
        })
        .virtual_rows(
            layout.rows.len(),
            HEIGHT,
            move |_: &S, i| Cow::Owned(row_key(&keys.rows[i].entry.url)),
            move |s: &S, i| {
                let selection = &s.ui().history.selection;
                let url = layout.rows[i].entry.url.as_str();
                let cx = RowContext {
                    theme: &theme,
                    favicons: &favicons,
                    clock: &*clock,
                    profile_id: &profile_id,
                    actions,
                    selected: selection.selected.contains(url),
                    highlighted: selection.cursor.as_deref() == Some(url),
                    selecting: !selection.selected.is_empty(),
                };
                // Layout builds the rows outside the view, so they take the page's theme with them.
                with_theme_override(Rc::clone(&theme), || list_item::<S>(&layout, i, &cx))
            },
        );
    col()
        .key(LIST_KEY)
        .w_full()
        .grow(1.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .focusable(true)
        .no_focus_ring()
        .on_key(move |s: &mut S, key: &KeyEvent, tx: &mut Tx| (actions.key)(s, key, tx))
        .child(col().w_full().items_center().pb(END_PAD).child(rows))
}
