// Ported from ardia apps/browser/src/components/peek/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scrim colours and the mark scale of the Peek, and the timings of its motion.
//!
//! Changes from Ardia:
//! - [`PEEK_MOTION`] holds the timings of the native stage (`PeekMotion.swift:9-26`, ANIMATIONS C-014 to C-023):
//!   Ria draws the card, the scrim and the page in Rune, so the values are one struct here.

use rune::Color;

use crate::ui::motion::pinch::{PINCH_CLOSE_AT, PINCH_OPEN_AT};

/// `PEEK_SCRIM`: the close target under the card, in dark or in light.
pub fn peek_scrim(dark: bool) -> Color {
    Color::BLACK.alpha(if dark { 0.45 } else { 0.25 })
}

/// `PEEK_MARK`: the favicon of the peek over the corner of its source tab.
pub struct PeekMarkTokens {
    pub scale: f32,
    pub plate: f32,
    pub radius: f32,
}

/// `PEEK_MARK`.
pub const PEEK_MARK: PeekMarkTokens = PeekMarkTokens {
    scale: 0.625,
    plate: 1.5,
    radius: 3.5,
};

/// The constants of `PeekMotion` (`PeekMotion.swift:9-26`). Times are in seconds.
pub struct PeekMotion {
    /// A spread past this opens the peek as a tab.
    pub open_at: f32,
    /// A pinch past this closes the peek.
    pub close_at: f32,
    /// The spread that takes the card to the size of the page.
    pub spread_to_tab: f32,
    /// The rubber band of the spread past the page.
    pub full_at: f32,
    /// How long the stage waits for the page before it enters without it.
    pub ready_timeout: f32,
    /// The fade of the entrance under Reduce Motion.
    pub fade_seconds: f32,
    /// The Genie mesh: `rows + 1` vertex rows by `columns + 1` vertex columns.
    pub rows: u32,
    pub columns: u32,
    pub genie_response: f32,
    pub genie_close_response: f32,
    pub scrim_response: f32,
    pub rest_within: f32,
    pub neck_width: f32,
    pub bottom_link_stagger: f32,
    pub close_fade_span: f32,
    /// The scale the card enters from.
    pub start_scale: f32,
    /// The smallest scale of a pinch in.
    pub smallest_scale: f32,
}

/// `PeekMotion`'s values.
pub const PEEK_MOTION: PeekMotion = PeekMotion {
    open_at: PINCH_OPEN_AT,
    close_at: PINCH_CLOSE_AT,
    spread_to_tab: 0.4,
    full_at: 1.2,
    ready_timeout: 0.15,
    fade_seconds: 0.15,
    rows: 36,
    columns: 4,
    genie_response: 0.2,
    genie_close_response: 0.17,
    scrim_response: 0.26,
    rest_within: 1.0,
    neck_width: 0.12,
    bottom_link_stagger: 0.75,
    close_fade_span: 0.4,
    start_scale: 0.12,
    smallest_scale: 0.5,
};

/// `PeekMotion.rubber` (`PeekMotion.swift:513-518`): the spread past the knee eases into the page size.
pub fn rubber(e: f32) -> f32 {
    let knee = 2.0 - PEEK_MOTION.full_at;
    if e <= knee {
        return e;
    }
    let u = ((e - knee) / (2.0 * (PEEK_MOTION.full_at - 1.0))).clamp(0.0, 1.0);
    knee + (1.0 - knee) * (2.0 * u - u * u)
}

/// The scale of the card while a pinch follows `magnification` (`PeekMotion.swift:337-338`): a spread grows the
/// card toward `grow`, the scale of the page over the card at rest, on the rubber band; a pinch in shrinks it, no
/// smaller than `smallest_scale`.
pub fn pinch_follow_scale(magnification: f32, grow: f32) -> f32 {
    if magnification >= 0.0 {
        let e = rubber(magnification / PEEK_MOTION.spread_to_tab);
        return 1.0 + (grow - 1.0) * e;
    }
    (1.0 + magnification).max(PEEK_MOTION.smallest_scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spread_rubbers_into_the_page_and_a_pinch_stops_at_the_smallest_scale() {
        assert_eq!(rubber(0.5), 0.5);
        assert!(
            (rubber(10.0) - 1.0).abs() < 1e-6,
            "the band ends at the page"
        );
        assert!(rubber(0.9) < 0.9 && rubber(0.9) > 0.8);
        assert_eq!(pinch_follow_scale(0.0, 1.2), 1.0);
        assert!((pinch_follow_scale(0.2, 1.2) - 1.1).abs() < 1e-6);
        assert_eq!(pinch_follow_scale(-0.2, 1.2), 0.8);
        assert_eq!(pinch_follow_scale(-0.9, 1.2), 0.5);
    }
}
