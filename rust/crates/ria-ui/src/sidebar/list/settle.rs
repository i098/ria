// Ported from ardia apps/browser/src/components/sidebar/slideSettle.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The bookkeeping of the slides of a list: settling them (`slideSettle.ts`), the offsets of its entries
//! (`listOffsets.ts`), and the band of the viewport that a slide must cross to animate (`listViewport.ts`).
//!
//! Changes from Ardia:
//! - The three files are one module. A slide has no `Animated.Value`: Rune runs the slide on the layout motion of
//!   the row, so [`Slide::value`] is the offset that the slide is at, and putting a stopped slide at its place sets
//!   it to 0.
//! - `offsets` and `prefixHeight` take the height of an entry as a closure in place of the store and a height
//!   function of the store.

use std::collections::HashMap;

use crate::ui::theme::layout;

/// One slide of a row (`Slide`, `slideSettle.ts:3`).
#[derive(Clone, Debug, PartialEq)]
pub struct Slide {
    /// The offset the slide is at now.
    pub value: f32,
    /// The offset the slide started at.
    pub from: f32,
    /// The clock at the start, in milliseconds.
    pub at: f64,
    /// The deadline of the slide, or 0 once it is retired.
    pub until: f64,
    /// The slide still runs.
    pub run: bool,
    /// The slide reached its place.
    pub landed: bool,
}

/// `settleSlides` (`slideSettle.ts:5-17`): retire each slide past its deadline. A slide still running is left to
/// land by itself and reported as an overrun; a slide that stopped short of its place is put there.
pub fn settle_slides<'a>(slides: impl IntoIterator<Item = &'a mut Slide>, now: f64) -> bool {
    let mut overrun = false;
    for slide in slides {
        if slide.until == 0.0 || now < slide.until {
            continue;
        }
        if slide.run {
            overrun = true;
            continue;
        }
        slide.until = 0.0;
        if !slide.landed {
            slide.value = 0.0;
        }
    }
    overrun
}

/// The top of each entry and the end of the list (`Offsets`, `listOffsets.ts:4`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offsets {
    pub at: HashMap<String, f32>,
    pub end: f32,
}

/// `offsets` (`listOffsets.ts:7-15`): the top of each entry from `start`, the first at `base`, with the row gap
/// between them.
pub fn offsets(
    entries: &[String],
    height: impl Fn(&str) -> f32,
    start: usize,
    base: f32,
) -> Offsets {
    let mut at = HashMap::new();
    let mut y = base;
    for entry in entries.iter().skip(start) {
        at.insert(entry.clone(), y);
        y += height(entry) + layout::row_gap();
    }
    Offsets { at, end: y }
}

/// `sharedPrefix` (`listOffsets.ts:17-21`): how many entries two lists share from their start.
pub fn shared_prefix(a: &[String], b: &[String]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// `prefixHeight` (`listOffsets.ts:23-27`): the height of the first `count` entries, each with its row gap.
pub fn prefix_height(entries: &[String], count: usize, height: impl Fn(&str) -> f32) -> f32 {
    entries
        .iter()
        .take(count)
        .map(|e| height(e) + layout::row_gap())
        .sum()
}

/// The visible band of a list, in its own coordinates (`ListBand`, `listViewport.ts:1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListBand {
    pub top: f32,
    pub bottom: f32,
}

/// `shiftedBand` (`listViewport.ts:5`): the band moved into the coordinates of a list that starts `by` lower.
pub fn shifted_band(band: Option<ListBand>, by: f32) -> Option<ListBand> {
    band.map(|b| ListBand {
        top: b.top - by,
        bottom: b.bottom - by,
    })
}

/// `withOverscan` (`listViewport.ts:7`): the band of a viewport at `top`, reaching one viewport past each edge.
pub fn with_overscan(top: f32, viewport: f32) -> ListBand {
    ListBand {
        top: top - viewport,
        bottom: top + 2.0 * viewport,
    }
}

/// `seenSliding` (`listViewport.ts:9-14`): any point of the path of a row of `height` at `top` that slides from
/// `from` crosses the band. With no band, every slide is seen.
pub fn seen_sliding(top: f32, height: f32, from: f32, band: Option<ListBand>) -> bool {
    let Some(band) = band else {
        return true;
    };
    let start = top.min(top + from);
    let end = top.max(top + from) + height;
    end > band.top && start < band.bottom
}
