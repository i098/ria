// Ported from ardia apps/browser/src/components/tabstrip/dockCross.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The two cross-zone drags of the dock: a tile that leaves the dock for the strip (`pinOut`) and a strip tab
//! that enters the dock (`tabIn`). Each one finds its landing index, makes room on both sides and springs the
//! grow value of the dock plate; `settle` puts every shift back when a landing commits.
//!
//! Changes from Ardia:
//! - Ardia keeps the shifts in `Animated.Value`s that it springs from here. Here the functions write the target
//!   shifts into [`Shifts`]; the elements spring to them with [`super::slide_or_step`].
//! - `stripGroups.ts` (`CELL_STEP`, `dockWidth`, `dropIndex`) and `stripReorder.ts` (`shiftRoom`) are not on
//!   main yet, so the parts the dock needs live here.
//! - The origin of the geometry is the left of the first strip slot: the dock has a negative `dock_left`, as
//!   `strip.dock.left` has in Ardia.

use super::{DOCK_GAP, GAP, PINNED_CELL, PINNED_SPACING};

/// `CELL_STEP` (`stripGroups.ts:139`).
pub const CELL_STEP: f32 = PINNED_CELL + PINNED_SPACING;

/// `dockWidth` (`stripGroups.ts:140`); no cells have no width.
pub fn dock_width(cells: usize) -> f32 {
    if cells == 0 {
        0.0
    } else {
        cells as f32 * CELL_STEP - PINNED_SPACING
    }
}

/// The slots of one zone (`DragGeometry`): the left and the width of each slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    pub lefts: Vec<f32>,
    pub widths: Vec<f32>,
}

impl Geometry {
    /// Slots of `widths` in a row with `gap` between them, from 0.
    pub fn row(widths: &[f32], gap: f32) -> Geometry {
        let mut left = 0.0;
        let lefts = widths
            .iter()
            .map(|w| {
                let at = left;
                left += w + gap;
                at
            })
            .collect();
        Geometry {
            lefts,
            widths: widths.to_vec(),
        }
    }

    pub fn len(&self) -> usize {
        self.lefts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lefts.is_empty()
    }

    /// The right edge of the last slot.
    pub fn end(&self) -> Option<f32> {
        Some(self.lefts.last()? + self.widths.last()?)
    }
}

/// The strip as the drags see it (`Strip`, `model.ts`): the dock cells, the strip slots and the chip width.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    /// The left of the dock from the first strip slot: below zero.
    pub dock_left: f32,
    pub dock: Geometry,
    pub top: Geometry,
    /// The width a tab takes in the strip (`strip.chip`).
    pub chip: f32,
}

impl Room {
    /// The room of `cells` dock cells before strip slots of `widths`.
    pub fn new(cells: usize, widths: &[f32], chip: f32) -> Room {
        Room {
            dock_left: -(dock_width(cells) + DOCK_GAP),
            dock: Geometry::row(&vec![PINNED_CELL; cells], PINNED_SPACING),
            top: Geometry::row(widths, GAP),
            chip,
        }
    }
}

/// The shifts the drags ask for: one per dock cell, one per strip slot, and the grow value of the plate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shifts {
    pub dock: Vec<f32>,
    pub top: Vec<f32>,
    pub grow: f32,
}

impl Shifts {
    pub fn dock_at(&self, i: usize) -> f32 {
        self.dock.get(i).copied().unwrap_or(0.0)
    }

    pub fn top_at(&self, i: usize) -> f32 {
        self.top.get(i).copied().unwrap_or(0.0)
    }
}

/// `shiftRoom`: every slot but `skip` takes the shift that `offset_of` gives.
fn shift_room(
    shifts: &mut Vec<f32>,
    len: usize,
    skip: Option<usize>,
    offset_of: impl Fn(usize) -> f32,
) {
    shifts.resize(len, 0.0);
    for (i, shift) in shifts.iter_mut().enumerate() {
        if Some(i) != skip {
            *shift = offset_of(i);
        }
    }
}

/// `settleStrip` (`dockCross.ts:15-21`): a committed landing clears both room sets and the grow value.
pub fn settle(shifts: &mut Shifts) {
    *shifts = Shifts::default();
}

/// `slotStart` (`dockCross.ts:23-24`): where slot `k` of the strip starts, or the room after the last one.
fn slot_start(top: &Geometry, k: usize) -> f32 {
    if k < top.len() {
        top.lefts[k]
    } else {
        top.end().map_or(0.0, |end| end + GAP)
    }
}

/// `dockShrink` (`dockCross.ts:26`): how much the dock gives back when a tile leaves it.
fn dock_shrink(cells: usize) -> f32 {
    if cells > 1 {
        CELL_STEP
    } else {
        PINNED_CELL + DOCK_GAP
    }
}

/// `pinOutIndex` (`dockCross.ts:28-34`): the strip slot that tile `from` lands before, or `None` while it is
/// still over the dock.
pub fn pin_out_index(room: &Room, from: usize, dx: f32) -> Option<usize> {
    let left = room.dock_left + room.dock.lefts.get(from)? + dx;
    if left < -DOCK_GAP {
        return None;
    }
    let shrink = dock_shrink(room.dock.len());
    Some(
        (0..room.top.len())
            .filter(|&i| room.top.lefts[i] - shrink + room.top.widths[i] / 2.0 < left)
            .count(),
    )
}

/// `pinOut.at` (`dockCross.ts:38-47`): while the tile is over the strip, the cells after it close up, the strip
/// slots make room for the chip and the plate shrinks by one cell. False while the tile is over the dock.
pub fn pin_out_at(room: &Room, from: usize, dx: f32, shifts: &mut Shifts) -> bool {
    let Some(k) = pin_out_index(room, from, dx) else {
        return false;
    };
    let cells = room.dock.len();
    let shrink = dock_shrink(cells);
    shift_room(&mut shifts.dock, cells, Some(from), |i| {
        if i > from { -CELL_STEP } else { 0.0 }
    });
    shift_room(&mut shifts.top, room.top.len(), None, |i| {
        -shrink + if i >= k { room.chip + GAP } else { 0.0 }
    });
    shifts.grow = if cells > 1 { -CELL_STEP } else { -PINNED_CELL };
    true
}

/// `pinOut.land` (`dockCross.ts:48-60`): the strip index the tile lands at and the travel that puts it there.
pub fn pin_out_land(room: &Room, from: usize, dx: f32) -> Option<(usize, f32)> {
    let k = pin_out_index(room, from, dx)?;
    let target = slot_start(&room.top, k) - dock_shrink(room.dock.len());
    Some((k, target - (room.dock_left + room.dock.lefts[from])))
}

/// `pinOut.clear` (`dockCross.ts:61-66`): back over the dock, the strip closes and the plate grows back.
pub fn pin_out_clear(room: &Room, shifts: &mut Shifts) {
    shift_room(&mut shifts.top, room.top.len(), None, |_| 0.0);
    shifts.grow = 0.0;
}

/// `dockCellLeft` (`dockCross.ts:70`): the left of dock cell `j`, or of the cell after the last one.
fn dock_cell_left(dock: &Geometry, j: usize) -> f32 {
    match dock.lefts.get(j) {
        Some(left) => *left,
        None => dock.lefts.last().copied().unwrap_or(-CELL_STEP) + CELL_STEP,
    }
}

/// `tabInIndex` (`dockCross.ts:72-78`): the dock cell that strip tab `from` lands before, or `None` while it is
/// still over the strip. `grab` is where the pointer holds the chip.
pub fn tab_in_index(room: &Room, from: usize, dx: f32, grab: f32) -> Option<usize> {
    let left = room.top.lefts.get(from)? + dx;
    if left >= -DOCK_GAP {
        return None;
    }
    let tile =
        (left + grab - PINNED_CELL / 2.0).min(room.dock_left + room.dock.len() as f32 * CELL_STEP);
    Some(
        room.dock
            .lefts
            .iter()
            .filter(|l| room.dock_left + *l + PINNED_CELL / 2.0 < tile)
            .count(),
    )
}

/// `tabIn.at` (`dockCross.ts:82-90`): over the dock, the cells from the landing open one cell of room, the strip
/// slots follow the dock and close the gap of the tab, and the plate grows by one cell.
pub fn tab_in_at(room: &Room, from: usize, dx: f32, grab: f32, shifts: &mut Shifts) -> bool {
    let Some(j) = tab_in_index(room, from, dx, grab) else {
        return false;
    };
    let width = room.top.widths[from];
    shift_room(&mut shifts.dock, room.dock.len(), None, |i| {
        if i >= j { CELL_STEP } else { 0.0 }
    });
    shift_room(&mut shifts.top, room.top.len(), Some(from), |i| {
        CELL_STEP - if i > from { width + GAP } else { 0.0 }
    });
    shifts.grow = CELL_STEP;
    true
}

/// `tabIn.land` (`dockCross.ts:91-103`): the dock index the tab lands at and the travel that puts its tile there.
pub fn tab_in_land(room: &Room, from: usize, dx: f32, grab: f32) -> Option<(usize, f32)> {
    let j = tab_in_index(room, from, dx, grab)?;
    let target = room.dock_left + dock_cell_left(&room.dock, j);
    Some((
        j,
        target - (room.top.lefts[from] + grab - PINNED_CELL / 2.0),
    ))
}

/// `tabIn.clear` (`dockCross.ts:104-110`): back over the strip, the dock closes and the plate shrinks back.
pub fn tab_in_clear(room: &Room, shifts: &mut Shifts) {
    shift_room(&mut shifts.dock, room.dock.len(), None, |_| 0.0);
    shifts.grow = 0.0;
}

/// `tileHold` (`dockCross.ts:113-114`): the counter-shift that holds a tile at `limit` once the drag passes it.
pub fn tile_hold(dx: f32, limit: f32) -> f32 {
    if dx <= limit { 0.0 } else { limit - dx }
}

/// `dropIndex` (`stripGroups.ts:91-100`): the slot that slot `from`, moved by `dx`, takes in its own zone.
pub fn drop_index(geometry: &Geometry, from: usize, dx: f32) -> usize {
    let left = geometry.lefts[from] + dx;
    let right = left + geometry.widths[from];
    (0..geometry.len())
        .filter(|&i| {
            let centre = geometry.lefts[i] + geometry.widths[i] / 2.0;
            if i < from {
                centre < left
            } else {
                i > from && centre < right
            }
        })
        .count()
}

/// The shifts of a reorder inside one zone (`useStripDrag` with `local`): the slots between `from` and its drop
/// index `to` step aside by the slot width and `gap`.
pub fn reorder_room(geometry: &Geometry, from: usize, to: usize, gap: f32, shifts: &mut Vec<f32>) {
    let step = geometry.widths[from] + gap;
    shift_room(shifts, geometry.len(), Some(from), |i| {
        if i > from && i <= to {
            -step
        } else if i < from && i >= to {
            step
        } else {
            0.0
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three dock cells before three strip tabs of 150 points.
    fn room() -> Room {
        Room::new(3, &[150.0; 3], 150.0)
    }

    #[test]
    fn dock_width_follows_the_cells() {
        assert_eq!(dock_width(0), 0.0);
        assert_eq!(dock_width(1), PINNED_CELL);
        assert_eq!(dock_width(3), 3.0 * CELL_STEP - PINNED_SPACING);
    }

    #[test]
    fn pin_out_waits_until_the_tile_reaches_the_strip() {
        let room = room();
        let mut shifts = Shifts::default();
        assert!(!pin_out_at(&room, 0, 10.0, &mut shifts));
        assert_eq!(shifts, Shifts::default());
        // Tile 2 crosses the dock gap: it lands before the first tab, which makes room for one chip.
        assert!(pin_out_at(&room, 2, 60.0, &mut shifts));
        assert_eq!(pin_out_index(&room, 2, 60.0), Some(0));
        assert_eq!(shifts.grow, -CELL_STEP);
        assert_eq!(shifts.top[0], -CELL_STEP + room.chip + GAP);
        pin_out_clear(&room, &mut shifts);
        assert_eq!(shifts.grow, 0.0);
        assert!(shifts.top.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn pin_out_lands_past_the_tabs_it_passed() {
        let room = room();
        // Far right: after every tab.
        let (k, dx) = pin_out_land(&room, 0, 1000.0).unwrap();
        assert_eq!(k, 3);
        let end = room.top.end().unwrap() + GAP - CELL_STEP;
        assert_eq!(dx, end - room.dock_left);
    }

    #[test]
    fn the_last_tile_gives_back_the_dock_gap() {
        let room = Room::new(1, &[150.0], 150.0);
        let mut shifts = Shifts::default();
        assert!(pin_out_at(&room, 0, 40.0, &mut shifts));
        assert_eq!(shifts.grow, -PINNED_CELL);
        assert_eq!(shifts.top[0], -(PINNED_CELL + DOCK_GAP) + room.chip + GAP);
    }

    #[test]
    fn tab_in_opens_a_cell_where_the_tile_lands() {
        let room = room();
        let mut shifts = Shifts::default();
        assert!(!tab_in_at(&room, 0, 0.0, 20.0, &mut shifts));
        // The first tab drags left over the middle of the dock.
        let dx = room.dock_left + CELL_STEP * 1.5 - 20.0 + PINNED_CELL / 2.0;
        let j = tab_in_index(&room, 0, dx, 20.0).unwrap();
        assert!(tab_in_at(&room, 0, dx, 20.0, &mut shifts));
        assert_eq!(shifts.grow, CELL_STEP);
        assert!(shifts.dock[..j].iter().all(|s| *s == 0.0));
        assert!(shifts.dock[j..].iter().all(|s| *s == CELL_STEP));
        // The other tabs close the gap of the dragged one.
        assert_eq!(shifts.top[1], CELL_STEP - (150.0 + GAP));
        tab_in_clear(&room, &mut shifts);
        assert_eq!(shifts.grow, 0.0);
        assert!(shifts.dock.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn tab_in_past_the_dock_end_lands_last() {
        let room = room();
        let (j, _) = tab_in_land(&room, 0, -DOCK_GAP - 1.0, 140.0).unwrap();
        assert_eq!(j, 3);
    }

    #[test]
    fn tile_hold_counters_travel_past_the_limit() {
        assert_eq!(tile_hold(5.0, 10.0), 0.0);
        assert_eq!(tile_hold(25.0, 10.0), -15.0);
    }

    #[test]
    fn drop_index_and_reorder_room_move_one_cell() {
        let dock = room().dock;
        assert_eq!(drop_index(&dock, 0, CELL_STEP), 1);
        assert_eq!(drop_index(&dock, 2, -2.0 * CELL_STEP), 0);
        let mut shifts = Vec::new();
        reorder_room(&dock, 0, 2, PINNED_SPACING, &mut shifts);
        assert_eq!(shifts, vec![0.0, -CELL_STEP, -CELL_STEP]);
        let mut back = Vec::new();
        reorder_room(&dock, 2, 0, PINNED_SPACING, &mut back);
        assert_eq!(back, vec![CELL_STEP, CELL_STEP, 0.0]);
    }
}
