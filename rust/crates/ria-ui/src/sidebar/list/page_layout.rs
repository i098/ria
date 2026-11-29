// Ported from ardia apps/browser/src/components/sidebar/pageLayout.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The layout choices of a sidebar page (`pageLayout.ts`): whether the pinned tiles stay fixed above the list,
//! whether New Tab docks under it, and how many rows a frame mounts.
//!
//! Changes from Ardia:
//! - `SidebarGeometry` is not here: the page reads its viewport from the layout of its scroll view
//!   ([`super::pages`]).

use crate::ui::theme::layout;

/// The room that the glow of the selected row takes (`GLOW_ROOM`).
pub const GLOW_ROOM: f32 = 24.0;
/// The pad of a docked New Tab row (`DOCKED_ROW_PAD`).
pub const DOCKED_ROW_PAD: f32 = 6.0;
/// The rows that a frame adds while a page grows (`ROWS_PER_FRAME`).
pub const ROWS_PER_FRAME: usize = 32;
/// The share of the sidebar that fixed tiles may take (`DOCK_SHARE`).
pub const DOCK_SHARE: f32 = 0.4;
/// The slack under the list below which New Tab docks (`DOCK_SLACK`).
pub const DOCK_SLACK: f32 = 12.0;

/// `rowPitch`: a row and its gap.
pub fn row_pitch() -> f32 {
    layout::row_height() + layout::row_gap()
}

/// What the dock choice reads (`PageLayoutInput`).
pub struct PageLayoutInput<'a> {
    /// The tiles of the grid.
    pub tiles: usize,
    /// The tiles that a drag previews.
    pub previewed: usize,
    /// The room of the dock.
    pub dock_room: f32,
    /// The height of a grid of `count` tiles.
    pub grid_height: &'a dyn Fn(usize) -> f32,
    pub dragging: bool,
    /// The choice before the drag began.
    pub fixed_before_drag: bool,
}

/// The dock choice (`PageLayout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLayout {
    /// The tiles stay fixed above the list; else they scroll with it.
    pub dock_fixed: bool,
    /// A drag previews more tiles than fit, so the dock stops at its room.
    pub capped: bool,
}

/// `tilesFitDock`: no tiles, or a grid no taller than the room.
pub fn tiles_fit_dock(tiles: usize, grid_height: &dyn Fn(usize) -> f32, dock_room: f32) -> bool {
    tiles == 0 || grid_height(tiles) <= dock_room
}

/// `pageLayout` (`pageLayout.ts:29-35`): the choice is frozen during a drag.
pub fn page_layout(i: PageLayoutInput) -> PageLayout {
    let dock_fixed = if i.dragging {
        i.fixed_before_drag
    } else {
        tiles_fit_dock(i.tiles, i.grid_height, i.dock_room)
    };
    PageLayout {
        dock_fixed,
        capped: dock_fixed && i.dragging && (i.grid_height)(i.previewed) > i.dock_room,
    }
}

/// `clearlyOverflows` (`pageLayout.ts:37-39`): the rows overflow twice the height, so a page starts docked.
pub fn clearly_overflows(row_count: usize, height: f32) -> bool {
    height > 0.0 && row_count as f32 * row_pitch() > height * 2.0
}

/// `dockedAfter` (`pageLayout.ts:41-45`): dock when less than the slack is left; undock once any room returns. A
/// hidden card's growth counts as room, and an expansion that fills the room leaves the dock as it was.
pub fn docked_after(docked: bool, filler: f32, hidden_growth: f32) -> bool {
    if hidden_growth != 0.0 && filler < 1.0 {
        return docked;
    }
    let slack = filler + hidden_growth;
    if docked {
        slack < 1.0
    } else {
        slack < DOCK_SLACK
    }
}
