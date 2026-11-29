// Ported from ardia apps/browser/src/components/tabstrip/edgeFade.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The edge fade of the strip (`edgeFade.ts`): the left and the right edges fade with the tabs hidden under them.
//!
//! Changes from Ardia:
//! - Rune draws the mask: [`strip_fade`] is a `ScrollFade` on the scroll view, 88 points wide, full once 24
//!   points are hidden, with one stop that holds the floor of 0.25 at the edge. `edgeMaskGradient` has no port; the
//!   functions below keep the numbers and are what the tests check.

use rune::ScrollFade;

use super::tokens::{EDGE_FADE, EDGE_FADE_FLOOR, EDGE_FADE_ONSET};

/// `EdgeStrength`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeStrength {
    pub left: f32,
    pub right: f32,
}

fn ramp(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// `edgeStrength`: how strongly each edge fades at `scroll`.
pub fn edge_strength(scroll: f32, viewport: f32, content: f32) -> EdgeStrength {
    let last = (content - viewport).max(0.0);
    EdgeStrength {
        left: ramp(scroll / EDGE_FADE_ONSET),
        right: ramp((last - scroll) / EDGE_FADE_ONSET),
    }
}

/// `edgeMaskAt`: the alpha of the mask at `x` of a `width` wide strip.
pub fn edge_mask_at(x: f32, width: f32, s: EdgeStrength) -> f32 {
    let from_left = ramp(1.0 - x / EDGE_FADE) * s.left;
    let from_right = ramp(1.0 - (width - x) / EDGE_FADE) * s.right;
    1.0 - (1.0 - EDGE_FADE_FLOOR) * (from_left + from_right).min(1.0)
}

/// The fade of the strip's scroll view.
pub fn strip_fade() -> ScrollFade {
    ScrollFade::strength(EDGE_FADE)
        .full_at(EDGE_FADE_ONSET)
        .stops(&[(0.01, EDGE_FADE_FLOOR)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_fades_only_with_tabs_under_it_and_keeps_its_floor() {
        let start = edge_strength(0.0, 400.0, 800.0);
        assert_eq!(
            start,
            EdgeStrength {
                left: 0.0,
                right: 1.0
            }
        );
        assert_eq!(edge_mask_at(0.0, 400.0, start), 1.0);
        assert_eq!(edge_mask_at(400.0, 400.0, start), EDGE_FADE_FLOOR);
        let mid = edge_strength(12.0, 400.0, 800.0);
        assert_eq!(mid.left, 0.5);
        assert_eq!(edge_mask_at(200.0, 400.0, mid), 1.0);
    }
}
