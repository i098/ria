// Ported from ardia apps/browser/src/components/sidebar/dragTargeting.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The targeting of a drag (`dragTargeting.ts`): the holds over a folder tile and a split half, the room that
//! opens at the gap, and `retarget`, which turns the pointer into a drop and its marks.
//!
//! Changes from Ardia:
//! - `DragTargeting` is the second part of [`DragController`]; this file holds its targeting methods.
//! - A hold timer is a deadline in the session; [`DragController::advance`] fires it.
//! - The room is one spring per value. Each spring has `ROOM_SPRING`'s physics and comes to rest at 0.002 of its
//!   own travel, so every value follows the same progress curve as Ardia's one progress spring.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::rc::Rc;

use ria_state::drag::{DragSource, DragSourceKind, Drop};
use ria_state::sidebar::SplitHalfMark;

use super::controller::DragController;
use super::geometry::Shape;
use super::model::{
    DragDrop, DragStore, DragWorld, EntryKind, FOLDER_HOLD_MS, Frame, Item, Kind, Part, Pointed,
    SPLIT_REST_SLOP, Section, SpringConfig, boxed, entry_key, folder_of, inside, pinned_block,
    room_spring,
};
use super::pin_zone::{PIN_ZONE_HYSTERESIS, over_pins, pin_grid, pin_grid_height};
use super::zones::{Aim, Kept, Pointing, aim_at};
use crate::ui::theme::layout;

impl<St: DragStore, W: DragWorld> DragController<St, W> {
    /// `clearHold`.
    pub(super) fn clear_hold(&mut self) {
        if let Some(s) = self.session.as_mut() {
            s.hold = Default::default();
        }
    }

    /// `clearSplitHold`.
    pub(super) fn clear_split_hold(&mut self) {
        if let Some(s) = self.session.as_mut() {
            s.split_hold = Default::default();
        }
    }

    /// `splitArmed` (`dragTargeting.ts:36-51`): a split half arms after it is held at rest.
    pub(super) fn split_armed(&mut self, key: &str) -> bool {
        let now = self.now;
        let hold_ms = self.split_hold_ms;
        let s = self.drag_mut();
        let (x, y) = s.pointer;
        let hold = &mut s.split_hold;
        if hold.key.as_deref() == Some(key)
            && (hold.ready || (x - hold.at.0).hypot(y - hold.at.1) <= SPLIT_REST_SLOP)
        {
            return hold.ready;
        }
        *hold = Default::default();
        hold.key = Some(key.to_owned());
        hold.at = (x, y);
        if hold_ms <= 0.0 {
            hold.ready = true;
            return true;
        }
        hold.due = Some(now + hold_ms);
        false
    }

    /// `gapBeside` (`dragTargeting.ts:53-61`): the gap is at the key or right after it.
    pub(super) fn gap_beside(
        &self,
        key: &str,
        live: &[Rc<Item>],
        by_y: &dyn Fn(&Item, &Item) -> Ordering,
    ) -> bool {
        let Some(gap_key) = self.drag().gap_key.as_deref() else {
            return false;
        };
        if gap_key == key {
            return true;
        }
        let Some(row) = self.items.get(key) else {
            return false;
        };
        let mut siblings: Vec<&Rc<Item>> = live
            .iter()
            .filter(|i| {
                i.section() == row.section()
                    && i.parent_group() == row.parent_group()
                    && (!i.is_tail() || i.key == gap_key)
            })
            .collect();
        siblings.sort_by(|a, b| by_y(a, b));
        let at = siblings.iter().position(|i| Rc::ptr_eq(i, &row));
        at.and_then(|a| siblings.get(a + 1))
            .is_some_and(|n| n.key == gap_key)
    }

    /// `stopRoom`: holds every value of the room where it is.
    pub(super) fn stop_room(&mut self) {
        if !std::mem::take(&mut self.room) {
            return;
        }
        let now = self.now;
        for i in self.items.values() {
            i.gap.stop(now);
            i.size.stop(now);
        }
    }

    /// `moveRoom` (`dragTargeting.ts:73-96`): opens the gap and closes the sources.
    pub(super) fn move_room(&mut self) {
        self.stop_room();
        let now = self.now;
        let d = self.drag();
        let (pitch, crossed) = (d.pitch, self.crossed());
        let opening = d.gap_key.clone();
        let mut moves: Vec<(&super::model::Value, f32)> = Vec::new();
        let items = self.items.values();
        for i in &items {
            if !self.in_grid(i) {
                moves.push((
                    &i.gap,
                    if opening.as_deref() == Some(i.key.as_str()) {
                        pitch
                    } else {
                        0.0
                    },
                ));
            }
        }
        if !crossed {
            for s in d.sources.iter().filter(|s| !s.is_tile()) {
                moves.push((&s.size, 0.0));
            }
        }
        let mut moving = false;
        for (value, to) in moves {
            let from = value.stop(now);
            if from == to {
                continue;
            }
            let travel = (to - from).abs();
            let base = room_spring();
            let spring = SpringConfig {
                rest_displacement: base.rest_displacement * travel,
                rest_speed: base.rest_speed * travel,
                ..base
            };
            value.spring_to(now, to, spring);
            moving = true;
        }
        self.room = moving;
    }

    /// `holdOver` (`dragTargeting.ts:98-111`): a tile held for 400 ms takes a folder; a folder tile at once.
    pub(super) fn hold_over(&mut self, target: &Item) {
        let now = self.now;
        let folders = self.store.settings().top_app_folders;
        let hold = &mut self.drag_mut().hold;
        if hold.key.as_deref() == Some(target.key.as_str()) {
            return;
        }
        *hold = Default::default();
        hold.key = Some(target.key.clone());
        if folder_of(target).is_some() {
            hold.ready = Some(target.key.clone());
            return;
        }
        if folders {
            hold.due = Some(now + FOLDER_HOLD_MS);
        }
    }

    /// `cy`: the middle of an item's header, or of the item, where it shows.
    fn cy(&self, i: &Item) -> f32 {
        let f = self.shown(i);
        f.y + f.h.min(i.header_frame.get().map_or(f.h, |h| h.h)) / 2.0
    }

    /// `byY`: the order of two items top to bottom, then left to right.
    fn by_y(&self, a: &Item, b: &Item) -> Ordering {
        let (fa, fb) = (
            a.frame.get().unwrap_or_default(),
            b.frame.get().unwrap_or_default(),
        );
        let ya = self.at(Some(fa), self.still(a)).map_or(0.0, |f| f.y);
        let yb = self.at(Some(fb), self.still(b)).map_or(0.0, |f| f.y);
        ya.total_cmp(&yb).then(fa.x.total_cmp(&fb.x))
    }

    /// `retarget` (`dragTargeting.ts:113-244`).
    pub(super) fn retarget(&mut self) {
        let s = self.scan();
        let t = self.scan_tiles(&s);
        let list = self.at(self.drag().region("list"), false);
        let in_panel = self.in_panel(&s, t.away);
        let spot = self.tile_spot(&s, &t);
        let target = spot
            .as_ref()
            .filter(|p| p.part == Part::Centre)
            .and_then(|p| p.cell.clone());
        match &target {
            Some(c) => self.hold_over(c),
            None => self.clear_hold(),
        }
        let held = target.filter(|c| self.drag().hold.ready.as_deref() == Some(c.key.as_str()));
        let drop_was_split = matches!(self.drag().drop.drop, Drop::Split { .. });
        let in_pinned = list.is_some_and(|l| s.y < l.y);
        let (aim, offered) = self.aim(&s, &t, spot, in_panel, held, in_pinned);
        let by_y = |a: &Item, b: &Item| self.by_y(a, b);
        let beside = offered
            .as_ref()
            .filter(|_| aim.split.is_none() && !drop_was_split)
            .is_some_and(|o| self.gap_beside(&o.key, &s.live, &by_y));
        match &offered {
            Some(o) => {
                self.split_armed(&o.key);
            }
            None => self.clear_split_hold(),
        }
        if !beside {
            self.apply_aim(&s, &t, aim, list, in_panel);
        }
    }

    /// The facts of the sources that `retarget` reads before it aims.
    fn scan(&self) -> Scan {
        let d = self.drag();
        let (x, y) = d.pointer;
        let external = d.external;
        let source = d.sources[0].clone();
        let dragged = self.dragged_tabs();
        let kind = source.kind();
        let tabs_drag = matches!(kind, Kind::Row | Kind::Tile { .. });
        let crossed = self.crossed();
        let folder = folder_of(&source);
        let single = d.sources.len() == 1 && dragged.len() == 1 && folder.is_none();
        let splits =
            self.split_view && tabs_drag && external == 0 && !crossed && d.edge.is_none() && single;
        let count = match (external, &folder) {
            (0, Some(_)) => 1,
            (0, None) => dragged.len(),
            (n, _) => n,
        };
        Scan {
            x,
            y,
            external,
            row_pitch: self.row_pitch(&source, &kind, external),
            drag_source: drag_source_of(&source, folder.clone(), external),
            live: self.live_targets(),
            source,
            dragged,
            tabs_drag,
            crossed,
            folder,
            splits,
            count,
        }
    }

    /// The items a drag can aim at: laid out, not a source, and not in the subtree of a dragged group.
    fn live_targets(&self) -> Vec<Rc<Item>> {
        let d = self.drag();
        let source_keys: BTreeSet<&str> = d.sources.iter().map(|s| s.key.as_str()).collect();
        let subtree: BTreeSet<String> = d.sources[0]
            .group_id()
            .map(|g| {
                let mut set: BTreeSet<String> =
                    self.store.descendant_groups(&g).into_iter().collect();
                set.insert(g);
                set
            })
            .unwrap_or_default();
        let in_subtree = |i: &Item| {
            i.parent_group().is_some_and(|p| subtree.contains(&p))
                || i.group_id().is_some_and(|g| subtree.contains(&g))
        };
        self.items
            .values()
            .into_iter()
            .filter(|i| {
                !source_keys.contains(i.key.as_str()) && i.frame.get().is_some() && !in_subtree(i)
            })
            .collect()
    }

    /// The tab ids of the sources, each once, in order.
    fn dragged_tabs(&self) -> Vec<String> {
        let mut dragged = Vec::new();
        for id in self.drag().sources.iter().flat_map(|s| s.tab_ids()) {
            if !dragged.contains(&id) {
                dragged.push(id);
            }
        }
        dragged
    }

    /// The pitch of what a drag moves: a boxed source's folded height, else one row pitch per ghost row.
    fn row_pitch(&self, source: &Item, kind: &Kind, external: usize) -> f32 {
        if boxed(source) {
            return source.folded_height() + layout::row_gap();
        }
        let rows = match (kind, &self.drag().ghost) {
            (Kind::Split, _) => 1,
            (_, Some(g)) => g.count.max(1),
            _ => external.max(1),
        };
        (layout::row_height() + layout::row_gap()) * rows as f32
    }

    /// `moved`: the entry keys of the sources that are laid out, top to bottom.
    fn moved_keys(&self) -> Vec<String> {
        let mut sources: Vec<&Rc<Item>> = self
            .drag()
            .sources
            .iter()
            .filter(|s| s.frame.get().is_some())
            .collect();
        sources.sort_by(|a, b| self.by_y(a, b));
        sources
            .iter()
            .flat_map(|s| match s.kind() {
                Kind::Group { .. } | Kind::Live { .. } | Kind::Split => vec![s.key.clone()],
                _ => s
                    .tab_ids()
                    .iter()
                    .map(|id| entry_key(EntryKind::Tab, id))
                    .collect(),
            })
            .collect()
    }

    /// The top apps of the drag: the pointer over them, the grid cells, and the grid grown to take the drag.
    fn scan_tiles(&mut self, s: &Scan) -> TileScan {
        let d = self.drag();
        let sidebar = d.viewport.unwrap_or(self.root_frame);
        let tiles = self.at(d.region("tiles"), self.tiles_fixed);
        let away = s.x > sidebar.x + sidebar.w + 40.0
            || s.x < sidebar.x - 40.0
            || self.store.tab_drag_outside()
            || d.over_profile.is_some();
        let grid_base = d.grid_base;
        let mut cells: Vec<Rc<Item>> = s.live.iter().filter(|i| i.is_tile()).cloned().collect();
        cells.sort_by(|a, b| self.by_y(a, b));
        let over_tiles = !away
            && s.tabs_drag
            && tiles.is_some_and(|t| self.over_tile_zone(&s.live, t, s.x, s.y));
        let balanced = self.store.settings().balanced_top_apps;
        if let Some(g) = grid_base {
            let grown = cells.len() + if over_tiles { s.count } else { 0 };
            self.grow_grid(g, grown, balanced);
        }
        TileScan {
            tiles,
            balanced,
            away,
            cells,
            over_tiles,
            grid: grid_base.is_some(),
        }
    }

    /// Whether the pointer is over the top apps: past the pin zone edge once a grid is laid out.
    fn over_tile_zone(&self, live: &[Rc<Item>], tiles: Frame, x: f32, y: f32) -> bool {
        match self.drag().grid_base {
            Some(_) => over_pins(
                y,
                self.pin_floor(live, tiles),
                self.pinning(),
                PIN_ZONE_HYSTERESIS,
            ),
            None => inside(tiles, x, y, 6.0),
        }
    }

    /// Grows the grid to hold `grown` cells, up to the room of the dock.
    fn grow_grid(&mut self, grid: Frame, grown: usize, balanced: bool) {
        let height = pin_grid_height(grown, grid.w, layout::pinned_height(), balanced);
        let room = if self.tiles_fixed {
            self.tiles_room
        } else {
            f32::INFINITY
        };
        self.drag_mut().grid_growth = height.min(room) - grid.h;
    }

    /// Whether the pointer is in the open folder panel, and the drag may drop there.
    fn in_panel(&self, s: &Scan, away: bool) -> bool {
        let panel = if self.store.folder_panel_open() {
            self.drag().region("folder")
        } else {
            None
        };
        !away
            && !self.marks.folder_away
            && s.tabs_drag
            && s.external == 0
            && panel.is_some_and(|f| inside(f, s.x, s.y, 0.0))
    }

    /// The tile cell under the pointer, while the pointer is over the top apps.
    fn tile_spot(&self, s: &Scan, t: &TileScan) -> Option<Pointed> {
        let tiles = t.tiles.filter(|_| !t.away && s.tabs_drag && t.over_tiles)?;
        let can_folder = s.tabs_drag && s.external == 0 && !s.crossed && s.folder.is_none();
        let home =
            (s.source.section() == Section::Tiles && s.source.frame.get().is_some() && !s.crossed)
                .then(|| {
                    t.cells
                        .iter()
                        .filter(|c| self.by_y(c, &s.source) == Ordering::Less)
                        .count()
                });
        self.pointed(tiles, &t.cells, s.count, home, s.x, s.y, can_folder)
    }

    /// The split half under the pointer that the dragged tab may split.
    fn split_offer(&self, s: &Scan) -> Option<SplitHalfMark> {
        let hit = self.split_target(&s.live, s.x, s.y)?;
        let lead = s.dragged.first()?;
        let row_tab = self.items.get(&hit.key)?.tab_ids().into_iter().next()?;
        self.store.splits_on_row(lead, &row_tab).then_some(hit)
    }

    /// The answer that `splitArmed` gives for `key`, read without changing the hold.
    fn split_ready(&self, key: &str, x: f32, y: f32) -> bool {
        let hold = &self.drag().split_hold;
        let kept = hold.key.as_deref() == Some(key)
            && (hold.ready || (x - hold.at.0).hypot(y - hold.at.1) <= SPLIT_REST_SLOP);
        if kept {
            hold.ready
        } else {
            self.split_hold_ms <= 0.0
        }
    }

    /// Runs the zones (`aimAt`), and gives the aim and the split half that the pointer was offered.
    fn aim(
        &self,
        s: &Scan,
        t: &TileScan,
        spot: Option<Pointed>,
        in_panel: bool,
        held: Option<Rc<Item>>,
        in_pinned: bool,
    ) -> (Aim, Option<SplitHalfMark>) {
        let d = self.drag();
        let kept = Kept {
            gap_key: d.gap_key.clone(),
            pitch: d.pitch,
        };
        let mut blocks: Vec<Rc<Item>> =
            s.live.iter().filter(|i| pinned_block(i)).cloned().collect();
        blocks.sort_by(|a, b| self.by_y(a, b));
        // `splitTarget` asks `splitArmed`, which changes the hold; the zones only read here, and the hold changes
        // after them with the same answer.
        let offered = RefCell::new(None::<SplitHalfMark>);
        let split_target = || {
            let hit = self.split_offer(s)?;
            *offered.borrow_mut() = Some(hit.clone());
            self.split_ready(&hit.key, s.x, s.y).then_some(hit)
        };
        let first_tab = |i: Option<&Item>| {
            i.and_then(|i| i.tab_ids().into_iter().find(|id| !s.dragged.contains(id)))
        };
        let cy = |i: &Item| self.cy(i);
        let by_y = |a: &Item, b: &Item| self.by_y(a, b);
        let shown = |i: &Item| self.shown(i);
        let at = |f| self.at(f, false);
        let over_rows = || self.over_pinned_rows(s.y);
        let lead_tab = |key: &str| {
            self.items
                .get(key)
                .and_then(|i| i.tab_ids().into_iter().next())
                .unwrap_or_default()
        };
        let aim = aim_at(&Pointing {
            x: s.x,
            y: s.y,
            source: s.source.clone(),
            live: s.live.clone(),
            cy: &cy,
            by_y: &by_y,
            first_tab: &first_tab,
            tabs_drag: s.tabs_drag,
            external: s.external > 0,
            blocks,
            moved: self.moved_keys(),
            away: t.away,
            in_panel,
            held,
            over_tiles: t.over_tiles,
            tiles: t.tiles,
            spot,
            cells: t.cells.clone(),
            count: s.count,
            balanced: t.balanced,
            grid: t.grid,
            in_pinned,
            kept,
            shown: &shown,
            at: &at,
            splits: s.splits,
            split_target: &split_target,
            over_pinned_rows: &over_rows,
            lead_tab: &lead_tab,
        });
        (aim, offered.into_inner())
    }

    /// Resolves the aim to a drop, and moves the session, the marks and the room to it.
    fn apply_aim(&mut self, s: &Scan, t: &TileScan, aim: Aim, list: Option<Frame>, in_panel: bool) {
        let resolved = self.store.resolve_drop(&s.drag_source, aim.spot.as_ref());
        let dropped = resolved != Drop::None;
        let drop = DragDrop {
            sequence: aim.sequence.clone().filter(|_| dropped),
            drop: resolved,
        };
        let gap_key = aim.gap_key.clone().filter(|_| dropped);
        let into = aim.into.clone().filter(|_| dropped);
        let split = aim
            .split
            .clone()
            .filter(|_| matches!(drop.drop, Drop::Split { .. }));
        self.marks.folder_away = s.source.section() == Section::Folder && !in_panel;
        self.marks.row = self.row_shape(s, t, list, dropped);
        let session_gap = self.drag().gap_key.clone();
        if self.drag().drop_key.as_ref() == Some(&drop) && gap_key == session_gap {
            return self.mark_pane(split.as_ref());
        }
        if self.drag().drop_key.is_some() && dropped {
            self.store.haptic_tick();
        }
        let pinning = drop.tabs().is_some_and(|p| p.pinned && p.row != Some(true))
            || (matches!(drop.drop, Drop::Folder { .. }) && !in_panel);
        let tile = t
            .tiles
            .filter(|_| pinning && s.source.is_row())
            .map(|g| Shape {
                w: pin_grid(t.cells.len() + s.count, g.w, t.balanced).width,
                h: layout::pinned_height(),
            });
        let d = self.drag_mut();
        d.drop_key = Some(drop.clone());
        d.drop = drop;
        d.into = into.clone();
        let m = &mut self.marks;
        m.drop_into = into;
        m.split = split.clone();
        m.tile = tile;
        m.folder_target = aim.folder_target;
        m.pins = pinning;
        m.pin_count = if pinning { s.count } else { 0 };
        m.pin_before = gap_key.clone().filter(|_| pinning);
        if gap_key != session_gap {
            let d = self.drag_mut();
            d.gap_key = gap_key;
            d.pitch = aim.pitch.unwrap_or(s.row_pitch);
            self.move_room();
        }
        self.mark_pane(split.as_ref());
    }

    /// The row shape of a tile dragged over the list: the width of a list row.
    fn row_shape(
        &self,
        s: &Scan,
        t: &TileScan,
        list: Option<Frame>,
        dropped: bool,
    ) -> Option<Shape> {
        if !(s.source.is_tile() && s.folder.is_none() && !t.over_tiles && dropped) {
            return None;
        }
        s.live
            .iter()
            .find(|i| i.is_row() && i.section() == Section::List && i.parent_group().is_none())
            .and_then(|i| i.frame.get())
            .or(list)
            .map(|l| Shape {
                w: l.w,
                h: layout::row_height(),
            })
    }
}

/// What `retarget` reads from the sources before it aims.
struct Scan {
    x: f32,
    y: f32,
    external: usize,
    source: Rc<Item>,
    live: Vec<Rc<Item>>,
    dragged: Vec<String>,
    tabs_drag: bool,
    crossed: bool,
    folder: Option<String>,
    splits: bool,
    count: usize,
    row_pitch: f32,
    drag_source: DragSource,
}

/// What `retarget` reads from the top apps.
struct TileScan {
    tiles: Option<Frame>,
    balanced: bool,
    away: bool,
    cells: Vec<Rc<Item>>,
    over_tiles: bool,
    grid: bool,
}

/// The source of a drag as the store sees it.
fn drag_source_of(source: &Item, folder: Option<String>, external: usize) -> DragSource {
    DragSource {
        kind: match source.kind() {
            Kind::Group { .. } => DragSourceKind::Group,
            Kind::Split => DragSourceKind::Split,
            Kind::Live { .. } => DragSourceKind::Live,
            _ => DragSourceKind::Tab,
        },
        group_id: source.group_id(),
        folder_id: folder,
        external: Some(external > 0),
    }
}
