// Ported from ardia apps/browser/src/components/split/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The colours, sizes and motion of the split chrome.
//!
//! Changes from Ardia: Rune runs a zone's slide as its enter and exit transition, so `zoneIn` and `zoneOut` are one
//! [`zone_slide`] of timed springs, and the glow is the opacity of an accent layer on its own timing curve.

use rune::{Anim, Color, Spring, SpringPair, Transition};

use crate::ui::floating::popover::timing_spring;
use crate::ui::motion::{curve, duration, springs};
use crate::ui::theme::tokens::from_srgb;
use crate::ui::theme::{RadiusName, concentric, radius};

/// The colours of one appearance (`DARK`, `LIGHT`, `tokens.ts:4-18`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitColors {
    pub empty_state_fill: Color,
    pub zone_rest: Color,
    pub zone_border: Color,
    pub zone_fill: Color,
    pub zone_dash: Color,
}

/// `splitColors` (`tokens.ts:22`).
pub fn split_colors(dark: bool) -> SplitColors {
    if dark {
        SplitColors {
            empty_state_fill: from_srgb([34.0, 32.0, 33.0], 0.92),
            zone_rest: from_srgb([255.0; 3], 0.6),
            zone_border: from_srgb([255.0; 3], 0.08),
            zone_fill: from_srgb([255.0, 236.0, 214.0], 0.04),
            zone_dash: from_srgb([255.0; 3], 0.1),
        }
    } else {
        SplitColors {
            empty_state_fill: from_srgb([255.0; 3], 0.92),
            zone_rest: from_srgb([0.0; 3], 0.55),
            zone_border: from_srgb([0.0; 3], 0.08),
            zone_fill: from_srgb([255.0; 3], 0.45),
            zone_dash: from_srgb([0.0; 3], 0.1),
        }
    }
}

/// `ZONE_ACCENT_ALPHA` (`tokens.ts:24`): the alpha of the accent an active zone glows in.
pub fn zone_accent_alpha(dark: bool) -> f32 {
    if dark { 0.16 } else { 0.12 }
}

/// `tokens.ts:26-32`.
pub fn empty_state_radius() -> f32 {
    radius(RadiusName::Sheet)
}
pub const EMPTY_STATE_WIDTH: f32 = 420.0;
pub const SPLIT_ROW_HEIGHT: f32 = 36.0;
pub fn split_row_radius() -> f32 {
    radius(RadiusName::Chrome)
}
pub fn zone_radius() -> f32 {
    radius(RadiusName::Hero)
}
pub const ZONE_DASH_INSET: f32 = 9.5;
pub fn zone_dash_radius() -> f32 {
    concentric(radius(RadiusName::Hero), ZONE_DASH_INSET)
}

/// `FOCUS_RING` (`tokens.ts:34`).
pub const FOCUS_RING_WIDTH: f32 = 2.0;
pub const FOCUS_RING_GAP: f32 = 1.0;

/// `ZONE_SLIDE_MS` (`tokens.ts:36`).
pub const ZONE_SLIDE_MS: u64 = 110;

/// `SPLIT_MOTION.zoneSpring` (`tokens.ts:42`, A-079): the zone's place and size move on `springs.snappy`.
pub fn zone_spring() -> Spring {
    springs::SNAPPY.rune()
}

/// `SPLIT_MOTION.zoneGlow` (`tokens.ts:39`, A-080): `duration.fast` on `curve.enter`.
pub fn zone_glow() -> Anim {
    Anim::new(curve::ENTER.tween(duration::FAST))
}

/// `SPLIT_MOTION.zoneIn` and `zoneOut` (`tokens.ts:40-41`, A-081): a zone slides `away` points in from off its
/// pane over `ZONE_SLIDE_MS`, and back out over the same time.
pub fn zone_slide(away: f32) -> Transition {
    let ms = ZONE_SLIDE_MS as f32;
    Transition::offset(away, 0.0).springs(SpringPair::new(timing_spring(ms), timing_spring(ms)))
}

/// `TOAST_MS`, `TOAST_ACTION_MS` (`tokens.ts:45-46`).
pub const TOAST_MS: u64 = 2600;
pub const TOAST_ACTION_MS: u64 = 4000;
