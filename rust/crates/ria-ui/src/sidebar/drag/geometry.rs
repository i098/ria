// Ported from ardia apps/browser/src/components/sidebar/dragGeometry.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The geometry of a drag (`dragGeometry.ts`): the session, the marks that rows and tiles read, and where an item
//! shows while the drag opens and closes room.
//!
//! Changes from Ardia:
//! - `DragGeometry` is the first part of [`DragController`]; this file holds its geometry methods.
//! - A timer is a deadline on the controller's clock (`due`), fired by [`DragController::advance`].
//! - `state/sidebar/dragMarks.ts` is [`DragMarks`]: a plain value that the controller patches, not a store. A row
//!   reads its bits with [`DragMarks::mark_of`].

use std::rc::Rc;

use ria_state::browser::SidebarSide;
use ria_state::sidebar::{SplitHalfMark, SplitHalfMarkSide};

use super::controller::DragController;
use super::model::{
    DragDrop, DragHome, DragStore, DragWorld, Frame, Ghost, HopBy, Item, Keys, Kind, NO_DROP, Part,
    Pointed, Section, TailPlace, apart, pin_slot_pitch, tail_key,
};
use super::pin_zone::{Area, TILE_GAP, over_pins, pin_grid, pin_slot};
use super::profiles::Edge;
use crate::sidebar::kit::geometry::{PaneRow, PaneSlot, preview_pane_slot};
use crate::sidebar::kit::scroll_edge::SCROLL_EDGE;
use crate::ui::theme::layout;

/// The width and the height of a ghost shape (`GhostShapeMark`, `dragMarks.ts:5`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub w: f32,
    pub h: f32,
}

/// The marks of a drag that rows and tiles read (`DragMarks`, `dragMarks.ts:8-27`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DragMarks {
    pub sources: Keys,
    pub drop_into: Option<String>,
    pub split: Option<SplitHalfMark>,
    pub tile: Option<Shape>,
    pub row: Option<Shape>,
    pub pane: Option<PaneSlot>,
    pub landing: Option<String>,
    pub pins: bool,
    pub pin_count: usize,
    pub pin_before: Option<String>,
    pub folded: Option<String>,
    pub folder_target: Option<String>,
    pub folder_away: bool,
    pub profile_hold: Option<String>,
    pub over_profiles: bool,
    pub edge_hold: Option<Edge>,
}

/// The bit of a source (`dragMarks.ts:37`).
pub const SOURCE: u8 = 1;
/// The bit of the landing row (`dragMarks.ts:38`).
pub const LANDING: u8 = 2;
/// The bit of a left split half (`dragMarks.ts:39`).
pub const SPLIT_LEFT: u8 = 4;
/// The bit of a right split half (`dragMarks.ts:40`).
pub const SPLIT_RIGHT: u8 = 8;

impl DragMarks {
    /// `markOf` (`dragMarks.ts:42-43`): the bits of one key.
    pub fn mark_of(&self, key: &str) -> u8 {
        let source = if self.sources.contains(key) {
            SOURCE
        } else {
            0
        };
        let landing = if self.landing.as_deref() == Some(key) {
            LANDING
        } else {
            0
        };
        let split = match &self.split {
            Some(s) if s.key == key && s.side == SplitHalfMarkSide::Left => SPLIT_LEFT,
            Some(s) if s.key == key => SPLIT_RIGHT,
            _ => 0,
        };
        source | landing | split
    }

    /// The marks of a target that a reset or a remeasure clears (`dragController.ts:191`).
    pub(super) fn clear_targets(&mut self) {
        self.drop_into = None;
        self.split = None;
        self.tile = None;
        self.row = None;
        self.pane = None;
        self.pins = false;
        self.pin_count = 0;
        self.pin_before = None;
        self.folder_target = None;
        self.folder_away = false;
    }
}

/// The folder hold of a drag (`hold`, `dragGeometry.ts:33`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hold {
    pub key: Option<String>,
    pub ready: Option<String>,
    pub due: Option<f64>,
}

/// The split hold of a drag (`splitHold`, `dragGeometry.ts:34`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplitHold {
    pub key: Option<String>,
    pub ready: bool,
    pub at: (f32, f32),
    pub due: Option<f64>,
}

/// One drag (`DragSession`, `dragGeometry.ts:14-43`).
#[derive(Clone, Debug)]
pub struct DragSession {
    pub sources: Vec<Rc<Item>>,
    pub pointer: (f32, f32),
    pub start_scroll_y: f32,
    pub measured: bool,
    pub region_frames: Vec<(String, Option<Frame>)>,
    pub viewport: Option<Frame>,
    pub grab: (f32, f32),
    pub ghost: Option<Ghost>,
    pub gap_key: Option<String>,
    pub pitch: f32,
    pub into: Option<String>,
    pub drop_key: Option<DragDrop>,
    pub drop: DragDrop,
    pub grid_base: Option<Frame>,
    pub grid_growth: f32,
    pub external: usize,
    pub escapable: bool,
    /// The speed and the next tick of the auto-scroll (`scrollTimer`).
    pub scroll: Option<(f32, f64)>,
    pub hold: Hold,
    pub split_hold: SplitHold,
    pub home: Option<DragHome>,
    pub shown: Option<String>,
    pub over_profile: Option<String>,
    pub hopping: Option<(String, HopBy)>,
    pub edge: Option<Edge>,
    pub edge_spent: bool,
    pub closed_in_frames: bool,
    pub measures: u32,
}

/// `newDragSession` (`dragGeometry.ts:45-74`).
pub fn new_drag_session(sources: Vec<Rc<Item>>, pointer: (f32, f32), scroll_y: f32) -> DragSession {
    DragSession {
        sources,
        pointer,
        start_scroll_y: scroll_y,
        measured: false,
        region_frames: Vec::new(),
        viewport: None,
        grab: (0.0, 0.0),
        ghost: None,
        gap_key: None,
        pitch: 0.0,
        into: None,
        drop_key: None,
        drop: NO_DROP,
        grid_base: None,
        grid_growth: 0.0,
        external: 0,
        escapable: false,
        scroll: None,
        hold: Hold::default(),
        split_hold: SplitHold::default(),
        home: None,
        shown: None,
        over_profile: None,
        hopping: None,
        edge: None,
        edge_spent: false,
        closed_in_frames: false,
        measures: 0,
    }
}

impl DragSession {
    /// `regionFrames.get(name)`.
    pub fn region(&self, name: &str) -> Option<Frame> {
        self.region_frames
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, f)| *f)
    }

    /// `regionFrames.set(name, frame)`.
    pub fn set_region(&mut self, name: &str, frame: Option<Frame>) {
        match self.region_frames.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = frame,
            None => self.region_frames.push((name.to_owned(), frame)),
        }
    }
}

impl<St: DragStore, W: DragWorld> DragController<St, W> {
    /// `this.drag`: the running session.
    pub(super) fn drag(&self) -> &DragSession {
        self.session.as_ref().expect("a drag runs")
    }

    pub(super) fn drag_mut(&mut self) -> &mut DragSession {
        self.session.as_mut().expect("a drag runs")
    }

    /// `crossed`: the drag shows another profile than its home.
    pub(super) fn crossed(&self) -> bool {
        let d = self.drag();
        d.home
            .as_ref()
            .is_some_and(|h| d.shown.as_deref() != Some(h.profile_id.as_str()))
    }

    /// `still`: an item that does not scroll.
    pub(super) fn still(&self, i: &Item) -> bool {
        (self.tiles_fixed && i.section() == Section::Tiles) || i.section() == Section::Folder
    }

    /// `at`: a measured frame where it is now, after the scroll and the growth of the grid.
    pub(super) fn at(&self, f: Option<Frame>, fixed: bool) -> Option<Frame> {
        let f = f?;
        if fixed {
            return Some(f);
        }
        let d = self.drag();
        let below = d
            .grid_base
            .is_some_and(|g| self.tiles_fixed || f.y >= g.y + g.h);
        let grow = if below { d.grid_growth } else { 0.0 };
        Some(Frame {
            y: f.y - (self.scroll_y - d.start_scroll_y) + grow,
            ..f
        })
    }

    /// `pinFloor`: the top of what is under the tiles.
    pub(super) fn pin_floor(&self, live: &[Rc<Item>], tiles: Frame) -> f32 {
        let d = self.drag();
        let list = self.at(d.region("list"), false);
        let pinned_area = self.at(d.region("pinnedGroups"), false);
        let rows = live
            .iter()
            .filter(|i| {
                !i.is_tail() && matches!(i.section(), Section::PinnedRows | Section::PinnedGroups)
            })
            .filter_map(|i| self.at(i.frame.get(), false).map(|f| f.y));
        let top = rows
            .chain([
                list.map_or(tiles.y + tiles.h + TILE_GAP, |l| l.y),
                pinned_area.map_or(f32::INFINITY, |p| p.y),
            ])
            .fold(f32::INFINITY, f32::min);
        if self.tiles_fixed {
            top.max(tiles.y + tiles.h + d.grid_growth + SCROLL_EDGE.gap + SCROLL_EDGE.line)
        } else {
            top
        }
    }

    /// `overPinnedRows`.
    pub(super) fn over_pinned_rows(&self, y: f32) -> bool {
        let list = self.at(self.drag().region("list"), false);
        list.is_some_and(|l| {
            over_pins(
                y,
                l.y,
                self.row_pinning(),
                super::pin_zone::PIN_ZONE_HYSTERESIS,
            )
        })
    }

    /// `inGrid`.
    pub(super) fn in_grid(&self, i: &Item) -> bool {
        i.section() == Section::Tiles && self.drag().grid_base.is_some()
    }

    /// `pinning`: the drop pins the tabs as tiles.
    pub(super) fn pinning(&self) -> bool {
        self.drag()
            .drop
            .tabs()
            .is_some_and(|p| p.pinned && p.row != Some(true))
    }

    /// `rowPinning`: the drop pins the tabs as rows.
    pub(super) fn row_pinning(&self) -> bool {
        self.drag()
            .drop
            .tabs()
            .is_some_and(|p| p.pinned && p.row == Some(true))
    }

    /// `shown`: where an item shows with the room that the drag opened and closed.
    pub(super) fn shown(&self, i: &Item) -> Frame {
        let f = self.at(i.frame.get(), self.still(i)).unwrap_or_default();
        let d = self.drag();
        let Some(frame) = i.frame.get() else { return f };
        if d.drop_key.is_none() {
            return f;
        }
        let (top, bottom) = (frame.y, frame.y + frame.h);
        let (mut dy, mut dh) = (0.0, 0.0);
        let gap = d.gap_key.as_deref().and_then(|k| self.items.get(k));
        if let Some(gap) = gap
            && let Some(gf) = gap.frame.get()
            && !self.in_grid(&gap)
            && !apart(&gap, i)
        {
            if gf.y <= top {
                dy += d.pitch;
            } else if gf.y < bottom {
                dh += d.pitch;
            }
        }
        if !(self.crossed() || d.closed_in_frames) {
            for s in &d.sources {
                let Some(sf) = s.frame.get() else { continue };
                if s.is_tile() || std::ptr::eq(&**s, i) || apart(s, i) {
                    continue;
                }
                let closed = sf.h + layout::row_gap();
                if sf.y < top {
                    dy -= closed;
                } else if sf.y < bottom {
                    dh -= closed;
                }
            }
        }
        Frame {
            y: f.y + dy,
            h: f.h + dh,
            ..f
        }
    }

    /// `splitTarget`: the middle half of a row, strictly between 25% and 75% of its height, by its x half.
    pub(super) fn split_target(&self, live: &[Rc<Item>], x: f32, y: f32) -> Option<SplitHalfMark> {
        live.iter()
            .filter(|i| {
                matches!(i.kind(), Kind::Row | Kind::Split) && i.section() != Section::Folder
            })
            .find_map(|i| {
                let f = self.shown(i);
                let hit =
                    x >= f.x && x <= f.x + f.w && y > f.y + f.h * 0.25 && y < f.y + f.h * 0.75;
                let side = if x < f.x + f.w / 2.0 {
                    SplitHalfMarkSide::Left
                } else {
                    SplitHalfMarkSide::Right
                };
                hit.then(|| SplitHalfMark {
                    key: i.key.clone(),
                    side,
                })
            })
    }

    /// `pointed`: the tile cell under the pointer and the part of it.
    #[allow(clippy::too_many_arguments)] // the arguments of `pointed` in Ardia
    pub(super) fn pointed(
        &self,
        tiles: Frame,
        cells: &[Rc<Item>],
        mut count: usize,
        home: Option<usize>,
        x: f32,
        y: f32,
        folders: bool,
    ) -> Option<Pointed> {
        let marks = &self.marks;
        self.drag().grid_base?;
        if !marks.pins && home.is_none() {
            count = 0;
        }
        let total = cells.len() + count;
        if total == 0 {
            return None;
        }
        let balanced = self.store.settings().balanced_top_apps;
        let area = Area {
            x: tiles.x,
            y: tiles.y,
            w: tiles.w,
        };
        let slot = pin_slot(area, total, layout::pinned_height(), x, y, balanced);
        let gap = self.pin_gap(cells, home);
        let index = if slot < gap {
            Some(slot)
        } else if slot >= gap + count {
            Some(slot - count)
        } else {
            None
        };
        let Some((index, cell)) = index.and_then(|i| cells.get(i).map(|c| (i, c.clone()))) else {
            return Some(Pointed {
                cell: None,
                index: gap,
                gap,
                part: Part::Gap,
            });
        };
        let part = self.part_at(tiles, total, slot, &cell, (x, y), folders);
        Some(Pointed {
            cell: Some(cell),
            index,
            gap,
            part,
        })
    }

    /// The index of the gap in the grid: the drag's home while it is off the pins, else the cell it goes before.
    fn pin_gap(&self, cells: &[Rc<Item>], home: Option<usize>) -> usize {
        let marks = &self.marks;
        if !marks.pins {
            return home.unwrap_or(cells.len());
        }
        if marks.pin_before.as_deref()
            == Some(tail_key(TailPlace::Section(Section::Tiles)).as_str())
        {
            return cells.len();
        }
        cells
            .iter()
            .position(|c| Some(&c.key) == marks.pin_before.as_ref())
            .unwrap_or(cells.len())
    }

    /// The part of the tile in `slot` under the pointer: its centre takes a folder, else its halves.
    fn part_at(
        &self,
        tiles: Frame,
        total: usize,
        slot: usize,
        cell: &Item,
        (x, y): (f32, f32),
        folders: bool,
    ) -> Part {
        let balanced = self.store.settings().balanced_top_apps;
        let grid = pin_grid(total, tiles.w, balanced);
        let mid =
            tiles.x + (slot % grid.columns) as f32 * (grid.width + TILE_GAP) + grid.width / 2.0;
        let top = tiles.y + (slot / grid.columns) as f32 * pin_slot_pitch();
        let reach = if self.drag().hold.ready.as_deref() == Some(cell.key.as_str()) {
            0.45
        } else {
            0.3
        };
        let tile = layout::pinned_height();
        let centre = folders
            && (x - mid).abs() < grid.width * reach
            && (y - (top + tile / 2.0)).abs() <= (tile + TILE_GAP) / 2.0;
        if centre {
            Part::Centre
        } else if x < mid {
            Part::Before
        } else {
            Part::After
        }
    }

    /// `markPane` (`dragTargeting.ts:246-251`): the slot of the pane preview on a split half.
    pub(super) fn mark_pane(&mut self, split: Option<&SplitHalfMark>) {
        let slot = split.and_then(|split| {
            let target = self.items.get(&split.key)?;
            target.frame.get()?;
            let row = self.shown(&target);
            let side = match split.side {
                SplitHalfMarkSide::Left => SidebarSide::Left,
                SplitHalfMarkSide::Right => SidebarSide::Right,
            };
            let panes = if target.is_split() {
                target.tab_ids().len()
            } else {
                1
            };
            let at = PaneRow {
                x: row.x - self.root_frame.x,
                y: row.y - self.root_frame.y,
                w: row.w,
            };
            preview_pane_slot(at, panes, side)
        });
        self.marks.pane = slot;
    }
}
