// Ported from ardia apps/browser/src/components/bookmarks/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The measures of the bookmarks bar (`tokens.ts:14-46`).
//!
//! Changes from Ardia:
//! - Only `bookmarksBar` and `barSizes` are here. The folder tree, picker, dialog and folder menu tokens belong to
//!   the modules that draw them.
//! - `radius` is a getter on the active look in Ardia; [`BarSize::radius`] reads the look the same way.

use crate::ui::motion::duration;
use crate::ui::theme::look::{RadiusName, radius};
use crate::ui::theme::tokens::{capsule, space};

/// `bookmarksBar` (`tokens.ts:14-26`).
pub mod bookmarks_bar {
    use super::*;

    pub const OVERFLOW_WIDTH: f32 = 28.0;
    pub const DIVIDER_HEIGHT: f32 = 14.0;
    pub const DROP_LINE: f32 = 2.0;
    pub const DROP_LINE_INSET: f32 = space::XS;
    pub const DROP_RING: f32 = 1.5;
    /// The pointer travel, in points, before a press becomes a drag.
    pub const DRAG_START: f32 = 4.0;
    /// How long a drag rests on a folder before the folder opens.
    pub const SPRING_OPEN_MS: f32 = 550.0;
    pub const GHOST_OPACITY: f32 = 0.92;
    pub const HOVER_IN: f32 = duration::FAST;
    pub const HOVER_OUT: f32 = duration::BASE;

    /// `capsule(dropLine)`: the drop line is a capsule.
    pub fn drop_line_radius() -> f32 {
        capsule(DROP_LINE)
    }
}

/// The text size of a chip (`BarSize["text"]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarText {
    Small,
    Body,
}

/// `BarSize` (`tokens.ts:28-42`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarSize {
    pub height: f32,
    pub item: f32,
    pub item_max_width: f32,
    pub item_gap: f32,
    pub padding: f32,
    pub title_gap: f32,
    pub favicon: f32,
    pub icon: f32,
    pub icon_box: f32,
    pub text: BarText,
    pub menu_width: f32,
    pub menu_row: f32,
}

impl BarSize {
    /// `get radius() { return radius.control; }`.
    pub fn radius(&self) -> f32 {
        radius(RadiusName::Control)
    }
}

/// `barSizes.default` (`tokens.ts:44-46`).
pub const DEFAULT_BAR_SIZE: BarSize = BarSize {
    height: 30.0,
    item: 24.0,
    item_max_width: 190.0,
    item_gap: 0.0,
    padding: space::M,
    title_gap: space::S,
    favicon: 14.0,
    icon: 12.0,
    icon_box: 16.0,
    text: BarText::Small,
    menu_width: 260.0,
    menu_row: 28.0,
};
