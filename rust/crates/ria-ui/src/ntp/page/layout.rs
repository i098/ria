// Ported from ardia apps/browser/src/components/ntp/newTabLayout.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Where the New Tab bar, the mark and the incognito heading sit in the page.
//!
//! Changes from Ardia: the values are `f32` points, as Rune lays out in `f32`. [`bar_width`] moves here from
//! `NewTabPage.tsx:47-50`, beside the other pure rules.

/// `DIA_OFFSET`: the bar and the mark sit one point right of the centre and one point low.
pub const DIA_OFFSET: f32 = 1.0;
/// `MARK_ABOVE_BAR`: the height of the mark's clip box over the bar.
pub const MARK_ABOVE_BAR: f32 = 84.1;
/// `HEADING_GAP_ABOVE_MARK`.
pub const HEADING_GAP_ABOVE_MARK: f32 = 12.0;
/// `HEADING_EDGE`: the room above the heading at the top of the page.
pub const HEADING_EDGE: f32 = 16.0;

const CENTRE_LIFT: f32 = 158.0;
const MIN_CENTRED_TOP: f32 = 100.0;
const BAR_DROP: f32 = 38.0;

/// `newTabBarTop` (`newTabLayout.ts:10-13`): the centred rule, pushed down to keep room for the heading.
/// `under` is the height of a toolbar row that the page reaches under; `heading_height` is 0 with no heading.
pub fn bar_top(height: f32, under: f32, heading_height: f32) -> f32 {
    let centred =
        ((height - under) / 2.0 - CENTRE_LIFT).max(MIN_CENTRED_TOP) + BAR_DROP + DIA_OFFSET + under;
    centred.max(under + heading_top_reserve(heading_height))
}

/// `headingTopReserve` (`newTabLayout.ts:15-17`): the room from the page top to the bar that the heading needs.
pub fn heading_top_reserve(heading_height: f32) -> f32 {
    if heading_height > 0.0 {
        HEADING_EDGE + heading_height + HEADING_GAP_ABOVE_MARK + MARK_ABOVE_BAR
    } else {
        0.0
    }
}

/// `headingTop` (`newTabLayout.ts:19-21`): the heading ends 12 points above the mark.
pub fn heading_top(bar_top: f32, heading_height: f32) -> f32 {
    bar_top - MARK_ABOVE_BAR - HEADING_GAP_ABOVE_MARK - heading_height
}

/// `barWidth` (`NewTabPage.tsx:47-50`): the bar width of a page `view_width` wide.
pub fn bar_width(view_width: f32) -> f32 {
    let content = if view_width < 708.0 {
        if view_width <= 636.0 {
            view_width - 20.0
        } else {
            616.0
        }
    } else if view_width < 1700.0 {
        652.0
    } else {
        774.0
    };
    content.min(view_width - 28.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_centred_and_never_too_high() {
        // (800 / 2 - 158) + 38 + 1.
        assert_eq!(bar_top(800.0, 0.0, 0.0), 281.0);
        // A short page keeps the minimum: 100 + 38 + 1.
        assert_eq!(bar_top(300.0, 0.0, 0.0), 139.0);
        // A page under the toolbar row centres in the room below the row.
        assert_eq!(bar_top(841.0, 41.0, 0.0), 281.0 + 41.0);
    }

    #[test]
    fn the_bar_width_follows_the_three_bands() {
        // Narrow: the page minus 20, clamped to the page minus 28.
        assert_eq!(bar_width(500.0), 472.0);
        assert_eq!(bar_width(700.0), 616.0);
        assert_eq!(bar_width(1200.0), 652.0);
        assert_eq!(bar_width(1700.0), 774.0);
    }

    #[test]
    fn a_tall_heading_pushes_the_bar_down() {
        let reserve = HEADING_EDGE + 200.0 + HEADING_GAP_ABOVE_MARK + MARK_ABOVE_BAR;
        assert_eq!(heading_top_reserve(200.0), reserve);
        assert_eq!(bar_top(600.0, 0.0, 200.0), reserve);
        // The heading then starts at its edge.
        assert!((heading_top(reserve, 200.0) - HEADING_EDGE).abs() < 1e-3);
    }
}
