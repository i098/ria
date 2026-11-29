// Ported from ardia apps/browser/src/components/iconPicker/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The metrics and colours of the icon picker (`tokens.ts`).

use rune::Color;

use crate::ui::theme::tokens::{from_srgb, hairline, ink, shadow, space, with_alpha};
use crate::ui::theme::ShadowLevel;

/// `ICON_PICKER.columns`: the cells of one grid row.
pub const COLUMNS: usize = 9;
/// `ICON_PICKER.cell`: the side of a cell and the height of a cell row.
pub const CELL: f32 = 32.0;
/// `ICON_PICKER.rows`: the cell rows that the grid shows.
pub const ROWS: usize = 7;
/// `ICON_PICKER.header`: the height of a section title row.
pub const HEADER: f32 = 26.0;
/// `ICON_PICKER.emoji`: the font size of an emoji cell.
pub const EMOJI: f32 = 20.0;
/// `ICON_PICKER.symbol`: the size of a symbol cell's glyph.
pub const SYMBOL: f32 = 15.0;
/// `ICON_PICKER.symbolBox`: the box of a symbol cell's glyph.
pub const SYMBOL_BOX: f32 = 20.0;
/// `ICON_PICKER.pad`: the padding of the panel.
pub const PAD: f32 = space::M;
/// `ICON_PICKER.anchorGap`: the space between the anchor and the panel.
pub const ANCHOR_GAP: f32 = 6.0;
/// `ICON_PICKER.windowMargin`: the least space between the panel and a side of the window.
pub const WINDOW_MARGIN: f32 = 8.0;
/// `ICON_PICKER.sidebarGap`: the space between the sidebar and a picker that opens beside it.
pub const SIDEBAR_GAP: f32 = 6.0;

/// `ICON_PICKER_WIDTH`: the grid, the padding and the two hairlines of the border (305 points).
pub const WIDTH: f32 = COLUMNS as f32 * CELL + PAD * 2.0 + hairline::PANEL * 2.0;

/// `ICON_PICKER_SHADOW`.
pub const SHADOW: ShadowLevel = shadow::SHEET;

/// `iconPickerColors(dark).cellHover`: the fill of a hovered or selected cell.
pub fn cell_hover(dark: bool) -> Color {
    if dark {
        with_alpha(ink::WHITE, 0.25)
    } else {
        from_srgb([134.0, 136.0, 141.0], 0.25)
    }
}
