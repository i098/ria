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
    DragDrop, DragStore, DragWorld, EntryKind, FOLDER_HOLD_MS, Item, Kind, Part, SPLIT_REST_SLOP,
    Section, SpringConfig, boxed, entry_key, folder_of, inside, pinned_block, room_spring,
};
use super::pin_zone::{PIN_ZONE_HYSTERESIS, over_pins, pin_grid, pin_grid_height};
use super::zones::{Kept, Pointing, aim_at};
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
        let d = self.drag();
        let (x, y) = d.pointer;
        let external = d.external;
        let source = d.sources[0].clone();
        let source_keys: BTreeSet<&str> = d.sources.iter().map(|s| s.key.as_str()).collect();
        let subtree: Option<BTreeSet<String>> = source.group_id().map(|g| {
            let mut set: BTreeSet<String> = self.store.descendant_groups(&g).into_iter().collect();
            set.insert(g);
            set
        });
        let live: Vec<Rc<Item>> = self
            .items
            .values()
            .into_iter()
            .filter(|i| {
                !source_keys.contains(i.key.as_str())
                    && i.frame.get().is_some()
                    && !subtree.as_ref().is_some_and(|sub| {
                        i.parent_group().is_some_and(|p| sub.contains(&p))
                            || i.group_id().is_some_and(|g| sub.contains(&g))
                    })
            })
            .collect();
        let mut dragged: Vec<String> = Vec::new();
        for id in d.sources.iter().flat_map(|s| s.tab_ids()) {
            if !dragged.contains(&id) {
                dragged.push(id);
            }
        }
        let first_tab = |i: Option<&Item>| {
            i.and_then(|i| i.tab_ids().into_iter().find(|id| !dragged.contains(id)))
        };
        let kind = source.kind();
        let tabs_drag = matches!(kind, Kind::Row | Kind::Tile { .. });
        let crossed = self.crossed();
        let folder = folder_of(&source);
        let splits = self.split_view
            && tabs_drag
            && external == 0
            && !crossed
            && d.edge.is_none()
            && d.sources.len() == 1
            && dragged.len() == 1
            && folder.is_none();
        let count = if external > 0 {
            external
        } else if folder.is_some() {
            1
        } else {
            dragged.len()
        };
        let row_pitch = if boxed(&source) {
            source.folded_height() + layout::row_gap()
        } else {
            let rows = match (&kind, &d.ghost) {
                (Kind::Split, _) => 1,
                (_, Some(g)) => g.count.max(1),
                _ => external.max(1),
            };
            (layout::row_height() + layout::row_gap()) * rows as f32
        };
        let mut blocks: Vec<Rc<Item>> = live.iter().filter(|i| pinned_block(i)).cloned().collect();
        blocks.sort_by(|a, b| self.by_y(a, b));
        let mut moved_sources: Vec<&Rc<Item>> = d
            .sources
            .iter()
            .filter(|s| s.frame.get().is_some())
            .collect();
        moved_sources.sort_by(|a, b| self.by_y(a, b));
        let moved: Vec<String> = moved_sources
            .iter()
            .flat_map(|s| match s.kind() {
                Kind::Group { .. } | Kind::Live { .. } | Kind::Split => vec![s.key.clone()],
                _ => s
                    .tab_ids()
                    .iter()
                    .map(|id| entry_key(EntryKind::Tab, id))
                    .collect(),
            })
            .collect();
        let drag_source = DragSource {
            kind: match kind {
                Kind::Group { .. } => DragSourceKind::Group,
                Kind::Split => DragSourceKind::Split,
                Kind::Live { .. } => DragSourceKind::Live,
                _ => DragSourceKind::Tab,
            },
            group_id: source.group_id(),
            folder_id: folder.clone(),
            external: Some(external > 0),
        };

        let sidebar = d.viewport.unwrap_or(self.root_frame);
        let tiles = self.at(d.region("tiles"), self.tiles_fixed);
        let balanced = self.store.settings().balanced_top_apps;
        let away = x > sidebar.x + sidebar.w + 40.0
            || x < sidebar.x - 40.0
            || self.store.tab_drag_outside()
            || d.over_profile.is_some();
        let mut cells: Vec<Rc<Item>> = live.iter().filter(|i| i.is_tile()).cloned().collect();
        cells.sort_by(|a, b| self.by_y(a, b));
        let grid_base = d.grid_base;
        let over_tiles = !away
            && tabs_drag
            && tiles.is_some_and(|t| match grid_base {
                Some(_) => over_pins(
                    y,
                    self.pin_floor(&live, t),
                    self.pinning(),
                    PIN_ZONE_HYSTERESIS,
                ),
                None => inside(t, x, y, 6.0),
            });
        if let Some(g) = grid_base {
            let grown = cells.len() + if over_tiles { count } else { 0 };
            let height = pin_grid_height(grown, g.w, layout::pinned_height(), balanced);
            let room = if self.tiles_fixed {
                self.tiles_room
            } else {
                f32::INFINITY
            };
            self.drag_mut().grid_growth = height.min(room) - g.h;
        }
        let d = self.drag();
        let list = self.at(d.region("list"), false);
        let panel_frame = if self.store.folder_panel_open() {
            d.region("folder")
        } else {
            None
        };
        let in_panel = !away
            && !self.marks.folder_away
            && tabs_drag
            && external == 0
            && panel_frame.is_some_and(|f| inside(f, x, y, 0.0));
        let folder_away = source.section() == Section::Folder && !in_panel;
        let can_folder = tabs_drag && external == 0 && !crossed && folder.is_none();
        let home = (source.section() == Section::Tiles && source.frame.get().is_some() && !crossed)
            .then(|| {
                cells
                    .iter()
                    .filter(|c| self.by_y(c, &source) == Ordering::Less)
                    .count()
            });
        let spot = match tiles {
            Some(t) if !away && tabs_drag && over_tiles => {
                self.pointed(t, &cells, count, home, x, y, can_folder)
            }
            _ => None,
        };
        let target = spot
            .as_ref()
            .filter(|s| s.part == Part::Centre)
            .and_then(|s| s.cell.clone());
        match &target {
            Some(t) => self.hold_over(t),
            None => self.clear_hold(),
        }

        let d = self.drag();
        let kept = Kept {
            gap_key: d.gap_key.clone(),
            pitch: d.pitch,
        };
        let held = target
            .clone()
            .filter(|t| d.hold.ready.as_deref() == Some(t.key.as_str()));
        let drop_was_split = matches!(d.drop.drop, Drop::Split { .. });
        let split_hold = d.split_hold.clone();
        let hold_ms = self.split_hold_ms;
        // `splitTarget` asks `splitArmed`, which changes the hold; the zones only read here, and the hold changes
        // after them with the same answer.
        let offered = RefCell::new(None::<SplitHalfMark>);
        let split_target = || {
            let hit = self.split_target(&live, x, y)?;
            let lead = dragged.first()?;
            let row_tab = self.items.get(&hit.key)?.tab_ids().into_iter().next()?;
            if !self.store.splits_on_row(lead, &row_tab) {
                return None;
            }
            *offered.borrow_mut() = Some(hit.clone());
            let kept = split_hold.key.as_deref() == Some(hit.key.as_str())
                && (split_hold.ready
                    || (x - split_hold.at.0).hypot(y - split_hold.at.1) <= SPLIT_REST_SLOP);
            let ready = if kept {
                split_hold.ready
            } else {
                hold_ms <= 0.0
            };
            ready.then_some(hit)
        };
        let cy = |i: &Item| self.cy(i);
        let by_y = |a: &Item, b: &Item| self.by_y(a, b);
        let shown = |i: &Item| self.shown(i);
        let at = |f| self.at(f, false);
        let over_rows = || self.over_pinned_rows(y);
        let lead_tab = |key: &str| {
            self.items
                .get(key)
                .and_then(|i| i.tab_ids().into_iter().next())
                .unwrap_or_default()
        };
        let aim = aim_at(&Pointing {
            x,
            y,
            source: source.clone(),
            live: live.clone(),
            cy: &cy,
            by_y: &by_y,
            first_tab: &first_tab,
            tabs_drag,
            external: external > 0,
            blocks,
            moved,
            away,
            in_panel,
            held,
            over_tiles,
            tiles,
            spot,
            cells: cells.clone(),
            count,
            balanced,
            grid: grid_base.is_some(),
            in_pinned: list.is_some_and(|l| y < l.y),
            kept,
            shown: &shown,
            at: &at,
            splits,
            split_target: &split_target,
            over_pinned_rows: &over_rows,
            lead_tab: &lead_tab,
        });
        let offered = offered.into_inner();
        let waiting = offered
            .as_ref()
            .filter(|_| aim.split.is_none())
            .map(|o| o.key.clone());
        let beside = waiting
            .as_ref()
            .is_some_and(|w| !drop_was_split && self.gap_beside(w, &live, &by_y));
        match &offered {
            Some(o) => {
                self.split_armed(&o.key);
            }
            None => self.clear_split_hold(),
        }
        if beside {
            return;
        }
        let resolved = self.store.resolve_drop(&drag_source, aim.spot.as_ref());
        let dropped = resolved != Drop::None;
        let drop = DragDrop {
            sequence: if dropped { aim.sequence.clone() } else { None },
            drop: resolved,
        };
        let gap_key = if dropped { aim.gap_key.clone() } else { None };
        let pitch = aim.pitch.unwrap_or(row_pitch);
        let into = if dropped { aim.into.clone() } else { None };
        let split = if matches!(drop.drop, Drop::Split { .. }) {
            aim.split.clone()
        } else {
            None
        };

        let list_row = live
            .iter()
            .find(|i| i.is_row() && i.section() == Section::List && i.parent_group().is_none())
            .and_then(|i| i.frame.get())
            .or(list);
        let row = list_row
            .filter(|_| source.is_tile() && folder.is_none() && !over_tiles && dropped)
            .map(|l| Shape {
                w: l.w,
                h: layout::row_height(),
            });
        self.marks.folder_away = folder_away;
        self.marks.row = row;
        let s = self.drag();
        let session_gap = s.gap_key.clone();
        if s.drop_key.as_ref() == Some(&drop) && gap_key == session_gap {
            return self.mark_pane(split.as_ref());
        }
        if s.drop_key.is_some() && dropped {
            self.store.haptic_tick();
        }
        let pins = drop.tabs().is_some_and(|p| p.pinned && p.row != Some(true));
        let held = matches!(drop.drop, Drop::Folder { .. }) && !in_panel;
        let tile = tiles
            .filter(|_| (pins || held) && source.is_row())
            .map(|t| Shape {
                w: pin_grid(cells.len() + count, t.w, balanced).width,
                h: layout::pinned_height(),
            });
        let s = self.drag_mut();
        s.drop_key = Some(drop.clone());
        s.drop = drop;
        s.into = into.clone();
        let m = &mut self.marks;
        m.drop_into = into;
        m.split = split.clone();
        m.tile = tile;
        m.folder_target = aim.folder_target;
        m.pins = pins || held;
        m.pin_count = if pins || held { count } else { 0 };
        m.pin_before = if pins || held { gap_key.clone() } else { None };
        if gap_key != session_gap {
            let s = self.drag_mut();
            s.gap_key = gap_key;
            s.pitch = pitch;
            self.move_room();
        }
        self.mark_pane(split.as_ref());
    }
}
