// Ported from ardia apps/browser/src/components/settings/searchResultLayout.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The metrics of the Settings search result list, and the scroll that keeps a row in view.

use crate::ui::theme::tokens::space;

/// `RESULT_MIN_HEIGHT` (searchResultLayout.ts:3).
pub const RESULT_MIN_HEIGHT: f32 = 40.0;
/// `RESULT_GAP` (searchResultLayout.ts:4).
pub const RESULT_GAP: f32 = 2.0;
/// `RESULTS_TOP` (searchResultLayout.ts:5).
pub const RESULTS_TOP: f32 = space::XS;
/// `RESULTS_BOTTOM` (searchResultLayout.ts:6).
pub const RESULTS_BOTTOM: f32 = space::L;
/// `PREVIEW_DELAY_MS` (searchResultLayout.ts:7), in seconds.
pub const PREVIEW_DELAY: f64 = 0.140;

/// `scrollToShow` (searchResultLayout.ts:9-15): the scroll offset that shows the row at `row_top`, `row_height`
/// tall, in a list scrolled to `offset` with a viewport `height` tall. The first row scrolls to the top.
pub fn scroll_to_show(row_top: f32, row_height: f32, offset: f32, height: f32, first: bool) -> f32 {
    if first {
        return 0.0;
    }
    let above = row_top - RESULTS_TOP;
    if above < offset {
        return above.max(0.0);
    }
    let below = row_top + row_height + RESULTS_BOTTOM;
    if height > 0.0 && below > offset + height {
        return below - height;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_scrolls_into_view_from_either_side() {
        assert_eq!(scroll_to_show(500.0, 40.0, 100.0, 200.0, true), 0.0);
        // Above the viewport: its top, less the list's top padding.
        assert_eq!(
            scroll_to_show(50.0, 40.0, 100.0, 200.0, false),
            50.0 - RESULTS_TOP
        );
        // Below: its bottom and the list's bottom padding at the viewport's bottom.
        assert_eq!(
            scroll_to_show(400.0, 40.0, 100.0, 200.0, false),
            400.0 + 40.0 + RESULTS_BOTTOM - 200.0
        );
        // In view, or with no viewport yet: unchanged.
        assert_eq!(scroll_to_show(150.0, 40.0, 100.0, 200.0, false), 100.0);
        assert_eq!(scroll_to_show(900.0, 40.0, 100.0, 0.0, false), 100.0);
    }
}
