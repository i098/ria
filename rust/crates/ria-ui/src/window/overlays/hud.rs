// Ported from ardia apps/browser/src/components/window/Hud.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Hud` and `HudPlate` (`Hud.tsx:8-23`): the capsule or tile plate of the page overlays, in the status fill and
//! border with the status shadow, and the overlay colours of `windowColors` (`window/tokens.ts:5-27`).
//!
//! Changes from Ardia:
//! - The plate is the floating [`Panel`] of issue #226 with the status fill, border and shadow; Ardia passes it
//!   no material or glass.
//! - Only the overlay rows of `windowColors` are here (status fill, border and text, notice hover, frozen wash);
//!   the window card of issue #313 owns the rest of that table.

use rune::{Color, El, row};

use crate::ui::floating::Panel;
use crate::ui::theme::look::{RadiusName, radius};
use crate::ui::theme::tokens::{ShadowLevel, capsule, from_srgb, space};
use crate::ui::theme::use_theme;

/// The overlay rows of `windowColors` (`window/tokens.ts:5-27`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowColors {
    pub status_fill: Color,
    pub status_border: Color,
    pub status_text: Color,
    pub notice_hover: Color,
    pub frozen_wash: Color,
}

/// `windowColors(dark)`.
pub fn window_colors(dark: bool) -> WindowColors {
    if dark {
        WindowColors {
            status_fill: from_srgb([40.0, 38.0, 39.0], 0.96),
            status_border: from_srgb([255.0; 3], 0.12),
            status_text: from_srgb([255.0; 3], 0xD9 as f32 / 255.0),
            notice_hover: from_srgb([255.0; 3], 0.08),
            frozen_wash: from_srgb([0.0; 3], 0.25),
        }
    } else {
        WindowColors {
            status_fill: from_srgb([250.0, 249.0, 250.0], 0.97),
            status_border: from_srgb([0.0; 3], 0.12),
            status_text: from_srgb([0.0; 3], 0xC7 as f32 / 255.0),
            notice_hover: from_srgb([0.0; 3], 0.05),
            frozen_wash: from_srgb([255.0; 3], 0.4),
        }
    }
}

/// `SHADOWS.status` (`window/tokens.ts:45`).
pub const STATUS_SHADOW: ShadowLevel = ShadowLevel {
    color: Color::BLACK,
    opacity: Some((0.3, 0.1)),
    panel_share: None,
    radius: 6.0,
    offset: [0.0, 2.0],
};

/// `HudShape.shape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Capsule,
    Tile,
}

/// `HudPlate` (`Hud.tsx:8-15`): the plate around `child`, which sizes it.
pub fn hud_plate(shape: Shape, height: f32, child: El) -> El {
    let colors = window_colors(use_theme().dark);
    let corner = match shape {
        Shape::Capsule => capsule(height),
        Shape::Tile => radius(RadiusName::Tile),
    };
    Panel::new(corner)
        .fill(colors.status_fill)
        .border(Some(colors.status_border))
        .shadow(STATUS_SHADOW)
        .build()
        .child(child)
}

/// `Hud` (`Hud.tsx:17-23`): a plate with one centred row of `height`; a tile pads its sides.
pub fn hud(shape: Shape, height: f32, children: impl IntoIterator<Item = El>) -> El {
    let line = row().h(height).items_center().children(children);
    let line = match shape {
        Shape::Capsule => line,
        Shape::Tile => line.px(space::M),
    };
    hud_plate(shape, height, line)
}
