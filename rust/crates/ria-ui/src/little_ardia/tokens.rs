// Ported from ardia apps/browser/src/components/littleArdia/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sizes of the small window: its frame, its bar, and the pinch and swipe constants of its gestures.
//!
//! Changes from Ardia:
//! - `smallBarRow` is [`small_bar_hit`]: the 28 point button box and the toolbar radius that the bar buttons and
//!   the history buttons press in. Rune's toolbar row scope names a row kind, not a row of custom sizes.
//! - `SMALL_BAR_HEIGHT` and `SMALL_LIGHTS_CENTER` (`state/windows/small.ts`) live here: Ria has no port of that
//!   store yet.

use rune::Color;

use crate::ui::controls::ButtonHit;
use crate::ui::theme::{RadiusName, radius};

/// `smallWindowRadius`: the corner of the small window.
pub fn small_window_radius() -> f32 {
    radius(RadiusName::Sheet)
}

/// The rims and the shadow of the small window, in one mode (`SMALL_WINDOW_FRAME`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmallWindowFrame {
    pub outer_rim: Color,
    pub inner_rim: Color,
    pub shadow_opacity: f32,
    pub shadow_radius: f32,
    pub shadow_offset: [f32; 2],
}

/// `SMALL_WINDOW_FRAME`: the frame of the small window in dark or in light.
pub fn small_window_frame(dark: bool) -> SmallWindowFrame {
    if dark {
        SmallWindowFrame {
            outer_rim: Color::BLACK.alpha(0.95),
            inner_rim: Color::WHITE.alpha(0.1),
            shadow_opacity: 0.66,
            shadow_radius: 23.0,
            shadow_offset: [0.0, 21.0],
        }
    } else {
        SmallWindowFrame {
            outer_rim: Color::BLACK.alpha(0.15),
            inner_rim: Color::WHITE.alpha(0.0),
            shadow_opacity: 0.38,
            shadow_radius: 23.0,
            shadow_offset: [0.0, 21.0],
        }
    }
}

/// `SMALL_BAR_HEIGHT` (`state/windows/small.ts`): the bar of the small window without a taller title bar.
pub const SMALL_BAR_HEIGHT: f32 = 38.0;
/// `SMALL_LIGHTS_CENTER` (`state/windows/small.ts`): the centre of the close button in the small window.
pub const SMALL_LIGHTS_CENTER: [f32; 2] = [20.0, SMALL_BAR_HEIGHT / 2.0];

pub const TRAFFIC_LIGHT_PITCH: f32 = 23.0;
pub const NAV_CENTER_PAST_ZOOM: f32 = 27.0;

pub const SMALL_BAR_BUTTON: f32 = 28.0;
pub const SMALL_BAR_GAP: f32 = 2.0;
pub const SMALL_FIELD_GAP: f32 = 6.0;
pub const SMALL_FIELD_HEIGHT: f32 = 28.0;
pub const SMALL_FIELD_MAX_WIDTH: f32 = 520.0;

/// `smallBarRow` and `NAV_HIT` (`LittleArdiaWindow.tsx:39`): a 28 point box with the toolbar radius.
pub fn small_bar_hit() -> ButtonHit {
    ButtonHit {
        width: SMALL_BAR_BUTTON,
        height: SMALL_BAR_BUTTON,
        plate_x: 0.0,
        plate_y: 0.0,
        box_: Some(SMALL_BAR_BUTTON),
        radius: Some(radius(RadiusName::Toolbar)),
    }
}

/// `LITTLE_ARDIA_PINCH`: the bounds of the scale while the fingers pinch.
pub const PINCH_SMALLEST: f32 = 0.6;
pub const PINCH_LARGEST: f32 = 1.04;

/// `LITTLE_ARDIA_SWIPE_CLOSE`: the distance and the speed (points per second) that close the window, the
/// distance over which it fades out, and how long it takes to leave.
pub const SWIPE_CLOSE_DISTANCE: f32 = 120.0;
pub const SWIPE_CLOSE_VELOCITY: f32 = 600.0;
pub const SWIPE_FADE_OVER: f32 = 280.0;
pub const SWIPE_LEAVE_MS: u64 = 140;
