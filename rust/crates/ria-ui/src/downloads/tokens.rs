// Ported from ardia apps/browser/src/components/downloads/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The metrics of the downloads panel, its button and its magnet.
//!
//! Changes from Ardia:
//! - The bubble tint (`DARK`, `LIGHT`) is not here: the panel draws on the kit's popover surface, which has the
//!   popover tint of the theme.

use crate::ui::floating::popover::panel;
use crate::ui::theme::{hairline, icon_button, space, tracking};

const HEADER: f32 = 24.0;
const INK_INSET: f32 = panel::INSET + 1.0;
const HEADER_CAP_TOP: f32 = 7.5;
const FOOTER_TEXT_DROP: f32 = 12.0;
const ROW_BUTTON: f32 = icon_button::S.box_;
const PAD_TOP: f32 = INK_INSET - HEADER_CAP_TOP;
const PAD_BOTTOM: f32 = INK_INSET - FOOTER_TEXT_DROP;

/// `DOWNLOADS_LIST`: the list of the panel.
pub mod list {
    use super::*;

    pub const HEADER_HEIGHT: f32 = HEADER;
    pub const HEADER_TRACKING: f32 = tracking::CAPS;
    pub const ROW: f32 = 40.0;
    pub const FILE_ICON: f32 = 24.0;
    pub const ROW_BUTTON_BOX: f32 = ROW_BUTTON;
    pub const ROW_BUTTON_BEARING: f32 = (ROW_BUTTON - panel::ICON_SIZE) / 2.0;
    pub const VISIBLE_ROWS: f32 = 8.0;
    pub const TEXT_BUTTON_PAD: f32 = space::M;
    pub const CHEVRON_BEARING: f32 = 3.0;
    pub const CHEVRON_SIZE: f32 = 9.0;
    pub const CHEVRON_BOX: f32 = 12.0;
    pub const PAD_TOP: f32 = super::PAD_TOP;
    pub const PAD_BOTTOM: f32 = super::PAD_BOTTOM;
    /// Everything of the panel but the list: header, separator, footer and paddings.
    pub const CHROME: f32 = PAD_TOP
        + HEADER
        + hairline::PANEL
        + panel::SEPARATOR_GAP * 2.0
        + panel::ROW_HEIGHT
        + PAD_BOTTOM;
    pub const PROGRESS_HEIGHT: f32 = 3.0;
    pub const PROGRESS_ABOVE: f32 = space::XS;
    pub const PROGRESS_BELOW: f32 = space::XXS;
    pub const PROGRESS_MIN: f32 = 0.03;
    pub const MISSING_OPACITY: f32 = 0.45;
    /// The time the panel waits for a visible button before it takes the fallback place.
    pub const PLACE_DEADLINE_MS: u64 = 120;
}

/// `DOWNLOADS_BUTTON.icon`: the glyph of the button.
pub const BUTTON_ICON: f32 = 16.0;

/// `FILE_ICON_GLYPH_SHARE`: the share of the box that the document fallback glyph takes.
pub const FILE_ICON_GLYPH_SHARE: f32 = 0.62;

/// `MAGNET`: the flight of a new download's icon toward the downloads button.
pub mod magnet {
    /// `duration.long`, in seconds.
    pub const FLIGHT: f64 = 0.4;
    pub const ICON: f32 = 44.0;
    pub const ARC: f32 = 90.0;
    pub const START_SHARE: f32 = 0.45;
    pub const TOP_STRIP_RIGHT: f32 = 25.0;
    pub const TOP_STRIP_Y: f32 = 21.0;
    pub const SIDEBAR_RIGHT: f32 = 24.0;
    pub const CLOSED: [f32; 2] = [24.0, 24.0];
}
