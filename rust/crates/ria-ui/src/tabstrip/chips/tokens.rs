// Ported from ardia apps/browser/src/components/tabstrip/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tokens of a chip of the top strip (`tokens.ts`).
//!
//! Changes from Ardia:
//! - Only the chip tokens are here; the tokens of the strip surface, the pinned dock and Peek are their issues'.

use rune::Spring;

use crate::ui::floating::timing_spring;
use crate::ui::motion::duration;
use crate::ui::motion::motion::SpringSpec;
use crate::ui::theme::{RadiusName, radius};

pub const TOP_STRIP_HEIGHT: f32 = 42.0;
pub const MID: f32 = 21.0;
pub const ITEM_HEIGHT: f32 = 32.0;
pub const ITEM_TOP: f32 = MID - ITEM_HEIGHT / 2.0;
pub const TAB_TOP: f32 = 3.0;
pub const FLARE: f32 = 15.0;
pub const RIM_HEIGHT: f32 = 27.5;
pub const RIM_WIDTH: f32 = 0.5;
pub const TITLE_MIN_CHIP: f32 = 80.0;
pub const TITLE_FADE_MIN: f32 = 8.0;
pub const TITLE_FADE_MAX: f32 = 24.0;
pub const CLOSE_MIN_CHIP: f32 = 84.0;
pub const MAX_CHIP: f32 = 173.0;
pub const GAP: f32 = 4.0;
pub const CHIP_PAD_LEFT: f32 = 9.5;
pub const CHIP_PAD_RIGHT: f32 = 6.0;
pub const FAVICON: f32 = 16.0;
pub const AUDIO_BADGE: f32 = 12.0;
pub const CHIP_LABEL_GAP: f32 = 5.0;
pub const CHIP_HAIRLINE: f32 = 0.5;
pub const GROUP_TRAY_ALPHA: f32 = 0.18;
pub const DROP_RING_WIDTH: f32 = 1.5;
pub const NEW_TAB_ICON: f32 = 13.0;
pub const LIFT_SLOP: f32 = 12.0;
pub const STRIP_CARD_WIDTH: f32 = 264.0;
pub const STRIP_CARD_GAP: f32 = 4.0;
pub const STRIP_CARD_MARGIN: f32 = 8.0;
pub const DROP_GLOW_MS: f32 = duration::BASE;
pub const INCOMING_GAP_MS: f32 = duration::FAST;
pub const FADE_IN_MS: f32 = duration::FAST;
/// `stripToggle.ts:6`.
pub const TOGGLE_MS: f32 = 180.0;
const REORDER_OMEGA: f32 = 90.0;

/// `tabRadius`.
pub fn tab_radius() -> f32 {
    radius(RadiusName::Chrome)
}

/// `SLIDE` (`tokens.ts:33`): the critically damped reorder spring, A-036.
pub fn reorder_spring() -> Spring {
    SpringSpec {
        response: std::f32::consts::TAU / REORDER_OMEGA,
        damping: 1.0,
    }
    .rune()
}

/// The ease of the site band of a chip (`useEasedColor`, 150 ms), A-051.
pub fn band_spring() -> Spring {
    timing_spring(duration::BASE)
}
