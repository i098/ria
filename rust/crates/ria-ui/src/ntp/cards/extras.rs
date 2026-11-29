// Ported from ardia apps/browser/src/components/ntp/NewTabExtras.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `NewTabExtras`: the layer over the New Tab page that holds the cards. The left layer holds the check-in card
//! and the telemetry ask, the right layer the Personalize button and the postcard, and the release page draws
//! above both.
//!
//! Changes from Ardia:
//! - The tour anchors are two keyed, inert views ([`PAGE_ANCHOR`], [`BAR_ANCHOR`]) that the tour reads through
//!   `cx.layout`, in the place of `tourAnchorRef`.
//! - `usePeekClearance` measures the page through `cx.layout` of [`KEY`] and slides each layer with
//!   [`peek_clearance::shift`]; the covered flag is the left overlap of the same frame.

use rune::{Cx, El, el};

use super::check_in_banner::check_in_banner;
use super::peek_clearance::{self, peek_overlaps};
use super::personalize::personalize;
use super::postcard::{postcard, release_page};
use super::telemetry_ask::telemetry_ask;
use super::{Cards, DEMO_WINDOW, with};
use crate::host::Host;

/// The layout key of the extras layer, which the Peek clearance measures.
pub const KEY: &str = "ntp-extras";
/// The tour anchor of the page (`tourAnchorRef(windowId, "page")`).
pub const PAGE_ANCHOR: &str = "tour-anchor-page";
/// The tour anchor of the command bar (`tourAnchorRef(windowId, "commandBar")`).
pub const BAR_ANCHOR: &str = "tour-anchor-commandBar";

fn fill() -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// `NewTabExtras` (`NewTabExtras.tsx:14-41`) over the placeholder stores, for a page of `size` with the bar at
/// `bar` (`[x, y, width, height]`).
pub fn view<S: Host>(
    state: &S,
    cx: &mut Cx<S>,
    size: [f32; 2],
    bar: [f32; 4],
    incognito: bool,
) -> El {
    let tab = state
        .tabs()
        .into_iter()
        .find(|t| t.active)
        .map(|t| t.key)
        .unwrap_or_default();
    let window = DEMO_WINDOW;
    let cards = with(|x| x.cards.clone());
    let cards: &dyn Cards = &cards;
    let page = cards.release_page(window);
    let area = cx.layout(KEY);
    let overlaps = match area {
        Some([x, _, w, _]) => peek_overlaps(cards.peek_span(window), x as f64, w as f64),
        None => Default::default(),
    };
    let covers = overlaps.covers_left();

    let mut left = fill();
    if let Some(card) = check_in_banner::<S>(cards, window, incognito, covers) {
        left = left.child(card);
    }
    if let Some(card) = telemetry_ask(cards, window, &tab, incognito, covers, size, bar, cx) {
        left = left.child(card);
    }

    let mut right = fill();
    if !incognito {
        right = right.children(personalize::<S>(cards, window));
        if page.is_none()
            && let Some(notes) = cards.release_notes(window)
            && let Some(card) = postcard::<S>(notes, size, window)
        {
            right = right.child(card);
        }
    }

    let mut layer = fill()
        .key(KEY)
        .child(fill().key(PAGE_ANCHOR).inert())
        .child(
            el().key(BAR_ANCHOR)
                .absolute(bar[0], bar[1])
                .size(bar[2], bar[3])
                .inert(),
        )
        .child(peek_clearance::shift(left, overlaps.left))
        .child(peek_clearance::shift(right, -overlaps.right));
    if let Some(notes) = page {
        layer = layer.child(release_page::<S>(notes, size));
    }
    layer
}
