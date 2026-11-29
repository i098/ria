// Ported from ardia apps/browser/src/components/sidebar/pinZone.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The math of the pinned tiles (`pinZone.ts`): the columns and the tile width of the grid, its height, the slot
//! under the pointer, and the edge between the pin zone and the list.
//!
//! Changes from Ardia: the optional arguments `balanced` and `hysteresis` are plain arguments.

/// The gap between two tiles (`pinZone.ts:1`).
pub const TILE_GAP: f32 = 6.0;
/// The smallest width of a tile (`pinZone.ts:2`).
pub const MIN_TILE: f32 = 50.0;
/// The largest number of columns with balanced rows (`pinZone.ts:3`).
pub const BALANCED_MAX_COLUMNS: usize = 4;
/// The band past the list edge that keeps a drag over the pins (`pinZone.ts:4`).
pub const PIN_ZONE_HYSTERESIS: f32 = 6.0;

/// The origin and the width of the grid (`pinZone.ts:6`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// The columns of the grid and the width of a tile (`pinZone.ts:15-19`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinGrid {
    pub columns: usize,
    pub width: f32,
}

/// `gridColumns` (`pinZone.ts:8-13`). An empty grid lays out one tile.
fn grid_columns(count: usize, inner_width: f32, balanced: bool) -> usize {
    let count = count.max(1);
    let fit = (((inner_width + TILE_GAP) / (MIN_TILE + TILE_GAP)).floor() as usize).max(1);
    if !balanced {
        return count.min(fit);
    }
    let rows = count.div_ceil(BALANCED_MAX_COLUMNS.min(fit));
    count.div_ceil(rows)
}

/// `pinGrid` (`pinZone.ts:15-19`): the tile width rounds down to a half point.
pub fn pin_grid(count: usize, inner_width: f32, balanced: bool) -> PinGrid {
    let columns = grid_columns(count, inner_width, balanced);
    let width =
        ((inner_width - TILE_GAP * (columns - 1) as f32) / columns as f32 * 2.0).floor() / 2.0;
    PinGrid { columns, width }
}

/// `pinGridHeight` (`pinZone.ts:21-24`): the height of the rows that `count` tiles fill, at least one row.
pub fn pin_grid_height(count: usize, inner_width: f32, tile_height: f32, balanced: bool) -> f32 {
    let rows = count
        .div_ceil(pin_grid(count, inner_width, balanced).columns)
        .max(1);
    rows as f32 * tile_height + (rows - 1) as f32 * TILE_GAP
}

/// `pinSlot` (`pinZone.ts:28-34`): the index that a tile dropped at (`x`, `y`) takes.
pub fn pin_slot(
    grid: Area,
    count: usize,
    tile_height: f32,
    x: f32,
    y: f32,
    balanced: bool,
) -> usize {
    let PinGrid { columns, width } = pin_grid(count, grid.w, balanced);
    let rows = count.div_ceil(columns).max(1);
    let cell = |v: f32, pitch: f32, last: usize| {
        ((v + TILE_GAP / 2.0) / pitch)
            .floor()
            .clamp(0.0, last as f32) as usize
    };
    let row = cell(y - grid.y, tile_height + TILE_GAP, rows - 1);
    let column = cell(x - grid.x, width + TILE_GAP, columns - 1);
    (row * columns + column).min(count.saturating_sub(1))
}

/// `overPins` (`pinZone.ts:36-38`): a drag over the pins stays there until it passes the list edge by
/// `hysteresis`; a drag over the list enters the pins `hysteresis` above the edge.
pub fn over_pins(y: f32, list_top: f32, was_over: bool, hysteresis: f32) -> bool {
    y < list_top + if was_over { hysteresis } else { -hysteresis }
}
