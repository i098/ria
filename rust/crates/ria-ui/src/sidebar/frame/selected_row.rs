// Ported from ardia apps/browser/src/components/sidebar/selectedRow.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! Where the selected row sits in the list (`selectedRow.ts`): the visible span of the list and whether a row is
//! wholly above or below it.
//!
//! Changes from Ardia:
//! - `locateTab` asks the [`SidebarGeometrySource`] for the reveal spot and the measured rows. A measure is
//!   synchronous here: the source hands back the row in the content points of the list, so no promise and no
//!   `measureInWindow` of the scroll view are needed.

use super::frame::SidebarGeometrySource;
use crate::sidebar::kit::scroll_edge::SCROLL_EDGE;
use crate::sidebar::list::page_layout::GLOW_ROOM;

/// `RowSpot` (`selectedRow.ts:7`): the top and the height of a row in the content of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSpot {
    pub y: f32,
    pub height: f32,
}

/// `RowAway` (`selectedRow.ts:8`) without its `null`: the side of the list where the row is out of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    Above,
    Below,
}

/// What `revealSpot` (`state/sidebar/geometry.ts`) finds for a tab: a span in a region of the list, or the keys of
/// the rows that can show it, nearest first.
#[derive(Clone, Debug, PartialEq)]
pub enum RevealSpot {
    /// `region` is the top of the region in the list; `top` and `height` are the span in that region.
    Span {
        region: f32,
        top: f32,
        height: f32,
    },
    Keys(Vec<String>),
}

/// `visibleSpan` (`selectedRow.ts:10-12`): the top and the bottom of the rows the user sees. Once scrolled, the
/// glow room at the top hides rows, less the lift of the edge.
pub fn visible_span(scroll_y: f32, viewport: f32, edge_lift: f32) -> (f32, f32) {
    let glow = if scroll_y > 0.0 {
        GLOW_ROOM - edge_lift
    } else {
        0.0
    };
    (scroll_y + glow, scroll_y + viewport)
}

/// `rowAway` (`selectedRow.ts:14-20`): the side where `row` is wholly out of view, or `None` while any of it
/// shows, without a row, or before the list is laid out.
pub fn row_away(
    row: Option<RowSpot>,
    scroll_y: f32,
    viewport: f32,
    edge_lift: f32,
) -> Option<Away> {
    let row = row?;
    if viewport <= 0.0 {
        return None;
    }
    let (top, bottom) = visible_span(scroll_y, viewport, edge_lift);
    if row.y + row.height <= top {
        Some(Away::Above)
    } else if row.y >= bottom {
        Some(Away::Below)
    } else {
        None
    }
}

/// `locateTab` (`selectedRow.ts:22-40`): the row of `tab` from its span in a region, or the first of its rows that
/// measures.
pub fn locate_tab(source: &dyn SidebarGeometrySource, window: &str, tab: &str) -> Option<RowSpot> {
    match source.reveal_spot(window, tab)? {
        RevealSpot::Span {
            region,
            top,
            height,
        } => Some(RowSpot {
            y: GLOW_ROOM + SCROLL_EDGE.inset + region + top,
            height,
        }),
        RevealSpot::Keys(keys) => keys.iter().find_map(|key| source.measure_row(window, key)),
    }
}
