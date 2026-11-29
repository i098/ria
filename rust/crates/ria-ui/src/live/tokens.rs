// Ported from ardia apps/browser/src/components/live/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The colours, motion and type of the live cards, the meeting alert and the meeting badge.
//!
//! Changes from Ardia:
//! - `useLiveColors` caches per theme in a `WeakMap`; [`live_colors`] builds the small table on each call.
//! - The `rgba(...)` strings are written as eight-digit hex.

use rune::{Color, TextStyle};

use crate::ui::motion::motion::{LoopLeg, SpringSpec};
use crate::ui::motion::{curve, duration, period, springs};
use crate::ui::theme::look::{TypeSize, WeightName, font, prose_line_height, weight};
use crate::ui::theme::use_theme;

/// The colours of one mode (`DARK` and `LIGHT`, `tokens.ts:5-25`), with the three theme colours (`LiveColors`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveColors {
    pub pending: Color,
    pub merged: Color,
    pub draft: Color,
    pub conflict: Color,
    pub ci_track: Color,
    pub chip: Color,
    pub badge_ring: Color,
    pub avatar_fill: Color,
    pub success: Color,
    pub failure: Color,
    pub now: Color,
}

fn hex(value: &str) -> Color {
    rune::color::hex(value).expect("static colour")
}

/// `useLiveColors` (`tokens.ts:31-36`).
pub fn live_colors() -> LiveColors {
    let theme = use_theme();
    let (pending, merged, draft, conflict, ci_track, chip, badge_ring, avatar_fill) = if theme.dark
    {
        (
            "#D29922",
            "#A371F7",
            "#8B949E",
            "#DB6D28",
            "#FFFFFF1A",
            "#FFFFFF1A",
            "#00000059",
            "#4A4A4F",
        )
    } else {
        (
            "#9A6700",
            "#8250DF",
            "#6E7781",
            "#BC4C00",
            "#00000014",
            "#0000000F",
            "#FFFFFFCC",
            "#D5D5DA",
        )
    };
    LiveColors {
        pending: hex(pending),
        merged: hex(merged),
        draft: hex(draft),
        conflict: hex(conflict),
        ci_track: hex(ci_track),
        chip: hex(chip),
        badge_ring: hex(badge_ring),
        avatar_fill: hex(avatar_fill),
        success: theme.success,
        failure: theme.destructive,
        now: theme.destructive,
    }
}

/// `liveMotion` (`tokens.ts:38-52`).
pub mod live_motion {
    use super::*;

    pub const BADGE_SPRING: SpringSpec = springs::BOUNCY;
    pub const BADGE_HIDE_SPRING: SpringSpec = springs::SNAPPY;
    pub const ALERT_SPRING: SpringSpec = springs::BOUNCY;
    pub const CI_PULSE: f32 = period::PULSE;
    /// Six fast legs of the countdown wiggle, in units of its 4 degree swing.
    pub const WIGGLE: [LoopLeg; 6] = [leg(1.0), leg(-1.0), leg(0.8), leg(-0.6), leg(0.3), leg(0.0)];

    const fn leg(to: f32) -> LoopLeg {
        LoopLeg {
            to,
            ms: duration::FAST,
            easing: curve::MOVE,
        }
    }
}

/// `liveType` (`tokens.ts:54-62`).
pub mod live_type {
    use super::*;

    /// Body text, prose line height, semibold.
    pub fn heading() -> TextStyle {
        let mut style = font(TypeSize::Body);
        style.line_height = prose_line_height::body();
        style.weight = weight(WeightName::Semibold);
        style
    }

    /// Small text with the prose line height.
    pub fn detail() -> TextStyle {
        let mut style = font(TypeSize::Small);
        style.line_height = prose_line_height::small();
        style
    }

    pub fn empty() -> TextStyle {
        font(TypeSize::Small)
    }

    pub fn more() -> TextStyle {
        font(TypeSize::Tiny)
    }

    /// The initials of an avatar are this fraction of its size.
    pub const AVATAR_SCALE: f32 = 0.42;
}
