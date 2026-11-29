// Ported from ardia apps/browser/src/components/pages/DownloadsPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DownloadsPage` (`DownloadsPage.tsx:20-56`): the header with the search and Clear All, then the cards of the
//! window's downloads or the empty state.
//!
//! Changes from Ardia:
//! - The query is the window's `Ui::downloads_query`, not React state.
//! - Rune's virtual rows window the list in place of `FlatList`: only the cards near the viewport are built, and
//!   each card keeps its identity by its download's id.
//! - The page shows the placeholder Downloads tab ([`PLACEHOLDER_TAB`]).

use std::borrow::Cow;
use std::rc::Rc;

use rune::{Cx, El, GrowthSpec, ScrollSpec, Spring, col};

use super::download_card::download_card;
use super::source::{PLACEHOLDER_TAB, with_source};
use crate::downloads::source::{Download, State, fixture, update};
use crate::host::Host;
use crate::pages::layout::tokens::page_list::END_PAD;
use crate::pages::layout::{PAGE_WIDTH, PageHeader, matches_query};
use crate::ui::controls::Push;
use crate::ui::primitives::empty_state;
use crate::ui::theme::scope::with_theme_override;
use crate::ui::theme::{Theme, space, use_theme};

const TITLE: &str = "Downloads";

/// The height a card takes before layout measures it: the padding, three text lines, a progress track and the gap.
const CARD_ESTIMATE: f32 = 100.0;

/// The windowed list of `shown` (`DownloadsPage.tsx:40-46`), each card centred and at most `CARD_WIDTH` wide.
fn list<S: Host>(theme: Rc<Theme>, shown: Vec<Download>, window_id: String) -> El {
    let shown = Rc::new(shown);
    let keys = Rc::clone(&shown);
    let rows = col()
        .key("downloads-rows")
        .w_full()
        .max_w(PAGE_WIDTH - 2.0 * space::XL)
        .growth(GrowthSpec {
            spring: Spring::NONE,
            ..GrowthSpec::default()
        })
        .virtual_rows(
            shown.len(),
            CARD_ESTIMATE,
            move |_: &S, i| Cow::Owned(format!("downloads-row-{}", keys[i].id)),
            move |_: &S, i| {
                // Layout builds the rows outside the view, so they take the page's theme with them.
                with_theme_override(Rc::clone(&theme), || {
                    col()
                        .w_full()
                        .pb(space::M)
                        .child(download_card::<S>(&theme, &shown[i], &window_id))
                })
            },
        );
    col()
        .key("downloads-list")
        .w_full()
        .grow(1.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .items_center()
                .pt(space::M)
                .pb(END_PAD - space::M)
                .child(rows),
        )
}

/// `DownloadsPage` (`DownloadsPage.tsx:20-49`).
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let window_id = with_source(|p| p.window_id(PLACEHOLDER_TAB));
    let downloads = fixture().of(&window_id);
    let query = &state.ui().downloads_query;
    let clearable = downloads.iter().any(|d| d.state != State::Downloading);
    let shown: Vec<Download> = downloads
        .into_iter()
        .filter(|d| matches_query(&query.text, &[d.filename.as_str(), d.url.as_str()]))
        .collect();
    let clear_window = window_id.clone();
    let clear = clearable.then(|| {
        Push::new("Clear All").build(&theme, move |_: &mut S| update(|f| f.clear(&clear_window)))
    });
    let header = PageHeader::new(TITLE, query, |s: &mut S| &mut s.ui_mut().downloads_query)
        .actions(clear)
        .build();
    let body = if shown.is_empty() {
        let title = if query.text.is_empty() {
            "Files you download appear here"
        } else {
            "No search results found"
        };
        col()
            .w_full()
            .grow(1.0)
            .child(empty_state("arrow.down.circle", title, None))
    } else {
        list::<S>(Rc::clone(&theme), shown, window_id)
    };
    col()
        .key("downloads-page")
        .w_full()
        .h_full()
        .fill(theme.card)
        .child(header)
        .child(body)
}
