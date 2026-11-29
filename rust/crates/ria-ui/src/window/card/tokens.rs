// Ported from ardia apps/browser/src/components/window/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The colours and the motion of the window: the status bubble, the notices, the crashed and frozen page, the
//! swipe, the pills, the dock slide, the peek and the window buttons (`tokens.ts:5-112`).
//!
//! Changes from Ardia: a motion is a [`Motion`] of a duration in ms, a curve and a delay. `DEV_ERROR` and `SHADOWS`
//! read the font and shadow tables of the kit and stay with the screens that draw them.

use rune::Color;

use crate::ui::motion::motion::Ease;
use crate::ui::motion::{curve, duration};
use crate::ui::theme::tokens::from_srgb;

/// The colours of one appearance (`DARK`, `LIGHT`, `tokens.ts:5-27`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowColors {
    pub status_fill: Color,
    pub status_border: Color,
    pub status_text: Color,
    pub notice_hover: Color,
    pub crashed_background: Color,
    pub frozen_wash: Color,
    pub swipe_chevron: Color,
    pub swipe_rim: Color,
    pub swipe_selection: Color,
}

/// The alpha of a `#RRGGBBAA` colour of Ardia.
fn hex_alpha(a: u8) -> f32 {
    f32::from(a) / 255.0
}

/// `windowColors` (`tokens.ts:31`).
pub fn window_colors(dark: bool) -> WindowColors {
    if dark {
        WindowColors {
            status_fill: from_srgb([40.0, 38.0, 39.0], 0.96),
            status_border: from_srgb([255.0; 3], 0.12),
            status_text: from_srgb([255.0; 3], hex_alpha(0xD9)),
            notice_hover: from_srgb([255.0; 3], 0.08),
            crashed_background: from_srgb([28.0, 26.0, 27.0], 1.0),
            frozen_wash: from_srgb([0.0; 3], 0.25),
            swipe_chevron: from_srgb([255.0; 3], hex_alpha(0xD9)),
            swipe_rim: from_srgb([255.0; 3], 0.15),
            swipe_selection: from_srgb([255.0; 3], 0.1),
        }
    } else {
        WindowColors {
            status_fill: from_srgb([250.0, 249.0, 250.0], 0.97),
            status_border: from_srgb([0.0; 3], 0.12),
            status_text: from_srgb([0.0; 3], hex_alpha(0xC7)),
            notice_hover: from_srgb([0.0; 3], 0.05),
            crashed_background: from_srgb([246.0, 245.0, 246.0], 1.0),
            frozen_wash: from_srgb([255.0; 3], 0.4),
            swipe_chevron: from_srgb([0.0; 3], hex_alpha(0xD9)),
            swipe_rim: from_srgb([0.0; 3], 0.125),
            swipe_selection: from_srgb([0.0; 3], 0.1),
        }
    }
}

/// `SWIPE_CONFIRMED_WASH` (`tokens.ts:33`).
pub fn swipe_confirmed_wash() -> Color {
    from_srgb([255.0; 3], 0.4)
}

/// `NATIVE_SKEW_PAD_TOP` (`tokens.ts:42`).
pub const NATIVE_SKEW_PAD_TOP: f32 = 48.0;

/// One timing of Ardia: `{ duration, easing, delay }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub ms: f32,
    pub ease: Ease,
    pub delay_ms: f32,
}

const fn motion(ms: f32, ease: Ease) -> Motion {
    Motion {
        ms,
        ease,
        delay_ms: 0.0,
    }
}

/// A show and a hide timing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowHide {
    pub show: Motion,
    pub hide: Motion,
}

/// `STATUS_MOTION` (`tokens.ts:50-53`).
pub const STATUS_MOTION: ShowHide = ShowHide {
    show: motion(duration::FAST, curve::ENTER),
    hide: Motion {
        ms: duration::SLOW,
        ease: curve::EXIT,
        delay_ms: 180.0,
    },
};

/// `STATUS_FLIP_BAND` (`tokens.ts:55`).
pub const STATUS_FLIP_BAND: f32 = 48.0;

/// `CONTROL_PILL_MOTION` (`tokens.ts:57-60`).
pub const CONTROL_PILL_MOTION: ShowHide = ShowHide {
    show: motion(duration::BASE, curve::ENTER),
    hide: motion(duration::BASE, curve::EXIT),
};

/// `LOADING_PILL.track` (`tokens.ts:68`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PillTrack {
    pub width: f32,
    pub height: f32,
    pub opacity: f32,
    pub fill_opacity: f32,
}

/// `LOADING_PILL` (`tokens.ts:62-75`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadingPill {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub leave_scale: f32,
    pub long_show_ms: f32,
    pub track: PillTrack,
    pub show: Motion,
    pub hide: Motion,
    pub sweep: Motion,
    pub rest_ms: f32,
}

pub const LOADING_PILL: LoadingPill = LoadingPill {
    width: 140.0,
    height: 10.0,
    top: 4.0,
    leave_scale: 0.55,
    long_show_ms: 10_000.0,
    track: PillTrack {
        width: 128.0,
        height: 3.0,
        opacity: 0.4,
        fill_opacity: 0.8,
    },
    show: motion(duration::BASE, curve::ENTER),
    hide: motion(duration::SLOW, curve::EXIT),
    sweep: motion(330.0, curve::MOVE),
    rest_ms: 330.0,
};

/// `NEW_TAB_NOTICE` (`tokens.ts:77-82`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewTabNotice {
    pub height: f32,
    pub rise: f32,
    pub pressed_opacity: f32,
    pub motion: ShowHide,
}

pub const NEW_TAB_NOTICE: NewTabNotice = NewTabNotice {
    height: 28.0,
    rise: 6.0,
    pressed_opacity: 0.7,
    motion: ShowHide {
        show: motion(duration::BASE, curve::ENTER),
        hide: motion(duration::BASE, curve::EXIT),
    },
};

/// `SWIPE_MOTION` (`tokens.ts:84-88`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwipeMotion {
    pub confirm: Motion,
    pub list: Motion,
    pub dismiss: Motion,
}

pub const SWIPE_MOTION: SwipeMotion = SwipeMotion {
    confirm: motion(duration::BASE, curve::FADE),
    list: motion(duration::SLOW, curve::FADE),
    dismiss: motion(duration::BASE, curve::EXIT),
};

/// `TAB_SWIPE.distance` (`tokens.ts:90`).
pub const TAB_SWIPE_DISTANCE: f32 = 16.0;

/// `SWIPE_PILL_SPRING` (`tokens.ts:92`): `(response, damping)`.
pub const SWIPE_PILL_SPRING: (f32, f32) = (0.27, 0.9);

/// `DOCK_SLIDE_CURVE`, `DOCK_SLIDE` (`tokens.ts:94-95`).
pub const DOCK_SLIDE_CURVE: [f32; 4] = [0.42, 0.0, 0.58, 1.0];
pub const DOCK_SLIDE: Motion = motion(
    200.0,
    Ease::Bezier(
        DOCK_SLIDE_CURVE[0],
        DOCK_SLIDE_CURVE[1],
        DOCK_SLIDE_CURVE[2],
        DOCK_SLIDE_CURVE[3],
    ),
);

/// `PEEK_IN_MS`, `ARC_PEEK_OUT_MS`, `ARC_HIDE_MS` (`tokens.ts:97-99`).
pub const PEEK_IN_MS: f32 = duration::BASE;
pub const ARC_PEEK_OUT_MS: f32 = 150.0;
pub const ARC_HIDE_MS: f32 = duration::FAST;

/// `WINDOW_BUTTONS.plateRadius` (`tokens.ts:111`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateRadius {
    pub most: f32,
    pub share: f32,
}

/// `WINDOW_BUTTONS` (`tokens.ts:102-112`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowButtons {
    pub close_hover: Color,
    pub close_pressed: Color,
    pub close_ink: Color,
    pub glyph: f32,
    pub small_glyph: f32,
    pub small_below: f32,
    pub glyph_radius: f32,
    pub restore_corner: f32,
    pub plate_radius: PlateRadius,
}

pub fn window_buttons() -> WindowButtons {
    WindowButtons {
        close_hover: from_srgb([196.0, 43.0, 28.0], 1.0),
        close_pressed: from_srgb([179.0, 39.0, 26.0], 1.0),
        close_ink: from_srgb([255.0; 3], 1.0),
        glyph: 10.0,
        small_glyph: 8.0,
        small_below: 24.0,
        glyph_radius: 1.5,
        restore_corner: 2.0,
        plate_radius: PlateRadius {
            most: 7.0,
            share: 4.0,
        },
    }
}
