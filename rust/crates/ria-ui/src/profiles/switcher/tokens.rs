// Ported from ardia apps/browser/src/components/profiles/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sizes and opacities of the profile switcher and of the profile badge (`tokens.ts:1-22`).

use rune::Color;

/// `profileColors` (`tokens.ts:1-5`).
pub mod profile_colors {
    use rune::Color;

    pub const STACK_RING_DARK: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.35,
    };
    pub const STACK_RING_LIGHT: Color = Color::WHITE;
    pub const BADGE_EDGE: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.12,
    };
    pub const UNKNOWN_SWATCH: Color = Color {
        r: 0x88 as f32 / 255.0,
        g: 0x88 as f32 / 255.0,
        b: 0x88 as f32 / 255.0,
        a: 1.0,
    };
}

/// `profileBadge` (`tokens.ts:7`).
pub mod profile_badge {
    pub const NUDGE: f32 = 0.031;
    pub const INITIAL_SCALE: f32 = 0.425;
    pub const INITIAL_TRACKING: f32 = -0.019;
    pub const EMOJI_SCALE: f32 = 0.55;
    pub const EMOJI_INK_RISE: f32 = 0.375;
    pub const EMOJI_INK_SHIFT: f32 = 0.02;

    /// `emojiFitByBadge`: the emoji font size, and its horizontal shift, of a badge of `size` points.
    pub fn emoji_fit(size: f32) -> Option<(f32, f32)> {
        match size as u32 {
            16 => Some((8.8, 0.5)),
            20 => Some((12.0, 0.0)),
            64 => Some((35.0, 0.0)),
            _ => None,
        }
    }
}

/// `SHARE_ROW_HEIGHT` (`tokens.ts:9`).
pub const SHARE_ROW_HEIGHT: f32 = 32.0;

/// `profileSwitcher` (`tokens.ts:11-22`).
pub mod profile_switcher {
    pub const HEIGHT: f32 = 41.0;
    pub const BAND: f32 = 28.0;
    pub const DOT_CELL: f32 = 12.0;
    pub const DOT: f32 = 6.0;
    pub const ICON_CELL: f32 = 26.0;
    pub const ICON: f32 = 11.0;
    pub const DOT_TOOLTIP_LIFT: f32 = 18.25;
    pub const HOLD_PLATE_DOT: f32 = 16.0;
    pub const HOLD_PLATE_ICON: f32 = 22.0;
    pub const HOLD_PLATE_RADIUS: f32 = 6.0;
}

/// The opacity of a mark at rest, under the pointer, and for the profile of the window (`tokens.ts:19-20`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub selected: f32,
    pub hovered: f32,
    pub idle: f32,
}

/// `profileSwitcher.dots`.
pub const DOTS: Levels = Levels {
    selected: 0.85,
    hovered: 0.4,
    idle: 0.2,
};

/// `profileSwitcher.icons`.
pub const ICONS: Levels = Levels {
    selected: 1.0,
    hovered: 0.7,
    idle: 0.42,
};

/// `stackRing` of a mode.
pub fn stack_ring(dark: bool) -> Color {
    if dark {
        profile_colors::STACK_RING_DARK
    } else {
        profile_colors::STACK_RING_LIGHT
    }
}
