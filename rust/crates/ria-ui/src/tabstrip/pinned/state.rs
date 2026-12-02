// Ported from ardia apps/browser/src/components/tabstrip/PinnedDock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the dock reads (`PinnedDock.tsx:3-10`, `PinnedFace.tsx:2-13`): the pinned cells, their tabs, the tile
//! themes and the settings, behind [`PinnedStore`], and the drag in flight.
//!
//! Changes from Ardia:
//! - Ardia reads the browser, pins, favicon and settings stores through hooks. A later `ria-state` pins and tabs
//!   module implements [`PinnedStore`]; until then [`super::placeholder_dock`] does.

use rune::Color;

use super::cross::Shifts;
use crate::media::players::fixture::MediaAccess;
use crate::sidebar::pinned::placeholder::{TileData, TopAppLook};

/// `FOLDER_CELL` (`state/pins/tileFolders.ts:8`): the prefix of a dock cell that holds a folder.
pub const FOLDER_CELL: &str = "folder:";

/// `folderIdOfCell` (`tileFolders.ts:10`).
pub fn folder_id_of_cell(cell: &str) -> Option<&str> {
    cell.strip_prefix(FOLDER_CELL)
}

/// `folderCell` (`tileFolders.ts:9`).
pub fn folder_cell(folder: &str) -> String {
    format!("{FOLDER_CELL}{folder}")
}

/// The tile theme of a site (`useTileTheme`, `state/favicons/tileTheme`): what `DockSelection` draws in the face
/// of the active glass tile.
#[derive(Clone, Debug, PartialEq)]
pub enum TileTheme {
    /// A template: the face fill and the ring stroke.
    Template { fill: Color, stroke: Color },
    /// An emoji drawn behind the icon.
    Emoji(String),
}

/// What is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragKind {
    /// A pinned tab cell: it reorders in the dock and pins out to the strip.
    Tile,
    /// A folder cell: it reorders in the dock only (`local`).
    Folder,
    /// A strip tab: it pins in to the dock.
    Tab,
}

/// The drag in flight (`useStripDrag`): its slot, its travel and where the pointer holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockDrag {
    pub kind: DragKind,
    pub from: usize,
    pub dx: f32,
    /// The pointer from the left of the dragged slot.
    pub grab: f32,
    /// The drag passed [`super::LIFT_SLOP`].
    pub lifted: bool,
    /// The dragged item is over the other zone.
    pub crossed: bool,
}

/// The dock store.
pub trait PinnedStore {
    /// The dock cells in order: a tab id, or [`folder_cell`] of a folder.
    fn pinned_ids(&self) -> Vec<String>;
    /// The folder of a dock cell (`folderIdOfCell`).
    fn folder_of_cell(&self, cell: &str) -> Option<String> {
        folder_id_of_cell(cell).map(str::to_owned)
    }
    /// The tabs of a folder (`geometry.slots[i].tabIds`).
    fn folder_members(&self, folder: &str) -> Vec<String>;
    /// `useTileFolderLabel`.
    fn folder_label(&self, folder: &str) -> String;
    /// The strip tabs after the dock, in order.
    fn strip_ids(&self) -> Vec<String>;
    /// `useTab`.
    fn tab(&self, id: &str) -> Option<TileData>;
    /// `useTileTheme`.
    fn tile_theme(&self, id: &str) -> Option<TileTheme>;
    /// `usePage(tabId).mediaAccess`, for the tab badges.
    fn access(&self, id: &str) -> Option<MediaAccess>;
    /// `useIsActiveTab`.
    fn is_active(&self, id: &str) -> bool;
    /// `useChipHovered`: the cell under the pointer.
    fn hovered(&self, id: &str) -> bool;
    /// The cell under a held press.
    fn pressed(&self, id: &str) -> bool;
    /// `showTopAppBadges`.
    fn badges(&self) -> bool;
    /// `useMinimalism`.
    fn minimal(&self) -> bool;
    /// `useGlass`.
    fn glass(&self) -> bool;
    /// `useSelectedTopApp`.
    fn top_app(&self) -> TopAppLook;
    /// The grow value of the plate (`strip.grow`).
    fn dock_grow(&self) -> f32 {
        self.shifts().grow
    }
    /// The width a tab takes in the strip (`strip.chip`).
    fn chip(&self) -> f32;
    /// The shifts the cross drags ask for.
    fn shifts(&self) -> Shifts;
    /// The drag in flight.
    fn drag(&self) -> Option<DockDrag>;
}
