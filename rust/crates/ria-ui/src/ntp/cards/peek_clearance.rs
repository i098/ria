// Ported from ardia apps/browser/src/components/ntp/peekClearance.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `peekClearance`: how far a Peek that covers part of the page pushes the left and the right cards aside.
//!
//! Changes from Ardia:
//! - `usePeekClearance` measures the page through `cx.layout` and slides each layer with `El::offset` on a
//!   150 ms `curve.enter` tween ([`shift`]), so there is no hook and no `Animated.Value`.
//! - `PeekCoversCards` is the `covers_left` field of [`Overlaps`], which the extras pass to each card slot.

use rune::El;

use crate::ui::motion::{curve, duration};

/// `Overlaps` (`peekClearance.ts:6`), in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Overlaps {
    pub left: f64,
    pub right: f64,
}

impl Overlaps {
    /// `PeekCoversCards`: the Peek moved the left cards (`peekClearance.ts:32`).
    pub fn covers_left(self) -> bool {
        self.left > 0.0
    }
}

fn within(value: f64, most: f64) -> f64 {
    value.max(0.0).min(most)
}

/// `peekOverlaps` (`peekClearance.ts:12-18`): `span` is the Peek's left and right edge in the window, and the page
/// starts at `x` and is `width` wide. No span, or a leaving Peek, clears both sides (`peekClearance.ts:35`).
pub fn peek_overlaps(span: Option<(f64, f64)>, x: f64, width: f64) -> Overlaps {
    let Some((start, end)) = span else {
        return Overlaps::default();
    };
    Overlaps {
        left: if start <= x {
            within(end - x, width)
        } else {
            0.0
        },
        right: if end >= x + width {
            within(x + width - start, width)
        } else {
            0.0
        },
    }
}

/// `slide` (`peekClearance.ts:20`): move a layer `dx` points on a `duration.base` `curve.enter` tween.
pub fn shift(layer: El, dx: f64) -> El {
    layer
        .offset(dx as f32, 0.0)
        .offset_motion(curve::ENTER.tween(duration::BASE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peek_on_the_left_pushes_the_left_cards() {
        let o = peek_overlaps(Some((0.0, 300.0)), 100.0, 800.0);
        assert_eq!(
            o,
            Overlaps {
                left: 200.0,
                right: 0.0
            }
        );
        assert!(o.covers_left());
    }

    #[test]
    fn a_peek_on_the_right_pushes_the_right_cards() {
        let o = peek_overlaps(Some((700.0, 1000.0)), 100.0, 800.0);
        assert_eq!(
            o,
            Overlaps {
                left: 0.0,
                right: 200.0
            }
        );
        assert!(!o.covers_left());
    }

    #[test]
    fn no_peek_or_a_peek_inside_the_page_moves_nothing() {
        assert_eq!(peek_overlaps(None, 100.0, 800.0), Overlaps::default());
        assert_eq!(
            peek_overlaps(Some((300.0, 500.0)), 100.0, 800.0),
            Overlaps::default()
        );
    }

    #[test]
    fn the_overlap_never_passes_the_page_width() {
        assert_eq!(peek_overlaps(Some((0.0, 2000.0)), 100.0, 800.0).left, 800.0);
    }
}
