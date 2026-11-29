// Ported from ardia apps/browser/src/components/sidebar/switcherScroll.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scroll rule of the row of the tab switcher. It also ports `switcherScroll.test.mjs` as unit tests.

/// `revealedOffset` (`switcherScroll.ts:1-7`): the smallest scroll offset that shows the card at `index` in full.
/// A card already in full view keeps `offset`.
pub fn revealed_offset(index: usize, offset: f32, viewport: f32, card: f32, stride: f32) -> f32 {
    let left = index as f32 * stride;
    let right = left + card;
    if left < offset {
        left
    } else if right > offset + viewport {
        right - viewport
    } else {
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::revealed_offset;

    const CARD: f32 = 168.0;
    const STRIDE: f32 = 176.0;
    const COUNT: usize = 7;
    const VIEWPORT: f32 = COUNT as f32 * CARD + (COUNT - 1) as f32 * (STRIDE - CARD);
    const TABS: usize = 15;

    fn at(index: usize, offset: f32) -> f32 {
        revealed_offset(index, offset, VIEWPORT, CARD, STRIDE)
    }

    #[test]
    fn hovering_any_card_on_screen_never_scrolls_the_row() {
        for offset in [0.0, STRIDE * 3.0, STRIDE * 8.0, STRIDE * 2.4] {
            for x in (0..VIEWPORT as usize).step_by(7) {
                let at_x = offset + x as f32;
                let under = (at_x / STRIDE).floor() as usize;
                if at_x % STRIDE >= CARD {
                    continue;
                }
                let left = under as f32 * STRIDE;
                if left < offset || left + CARD > offset + VIEWPORT {
                    continue;
                }
                assert_eq!(at(under, offset), offset, "offset {offset}, pointer {x}");
            }
        }
    }

    #[test]
    fn stepping_scrolls_one_card_at_each_edge() {
        let mut offset = 0.0;
        for index in 1..COUNT {
            offset = at(index, offset);
        }
        assert_eq!(offset, 0.0);
        offset = at(COUNT, offset);
        assert_eq!(offset, STRIDE);
        offset = at(COUNT + 1, offset);
        assert_eq!(offset, STRIDE * 2.0);
        for index in (2..=COUNT).rev() {
            offset = at(index, offset);
        }
        assert_eq!(offset, STRIDE * 2.0);
        offset = at(1, offset);
        assert_eq!(offset, STRIDE);
    }

    #[test]
    fn wrapping_around_jumps_to_the_start_or_the_end() {
        let end = TABS as f32 * STRIDE - (STRIDE - CARD) - VIEWPORT;
        assert_eq!(at(TABS - 1, 0.0), end);
        assert_eq!(at(0, end), 0.0);
    }

    #[test]
    fn a_card_cut_off_by_a_wheel_scroll_comes_into_view_by_the_smallest_scroll() {
        let offset = STRIDE * 2.0 + 60.0;
        assert_eq!(at(2, offset), STRIDE * 2.0);
        assert_eq!(
            at(2 + COUNT, offset),
            (2 + COUNT) as f32 * STRIDE + CARD - VIEWPORT
        );
        assert_eq!(at(5, offset), offset);
    }
}
