// Ported from ardia apps/browser/src/components/sidebar/DragProvider.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The provider of a sidebar drag (`DragProvider.tsx`): the controller that a sidebar owns, the hooks that rows
//! and tiles read the marks through, and the wrapper that makes an element a drag item.
//!
//! Changes from Ardia:
//! - React contexts become a field of the host state: a sidebar state gives its [`DragProvider`] through
//!   [`DragHost`]. `DragScope` with `enabled: false` is a view that does not wrap its rows in [`drag_item`].
//! - Views report their frames through `on_drawn_layout`, into the controller's [`LayoutFrames`]; that replaces
//!   `measureInWindow` and the view refs of `useDragItem`, `useProfileTarget` and the regions.
//! - The `useXxx` mark hooks are methods of [`DragProvider`]. A Rune view builds from the state, so a mark that
//!   changes draws the views again without a subscription.
//! - Rune has no per-element timers. The owner calls [`DragProvider::poll`] from its poll with the clock, and
//!   passes [`DragProvider::wake`] to [`rune::Tx::wake_at`] after each handler.
//! - `WindowDropGlow` and the native `dragEscape` event belong to the tab strip and the host: the host calls
//!   [`DragProvider::escape`] on that event.

use std::collections::BTreeMap;

use rune::{Drag, El, Tx};

use super::controller::DragController;
use super::geometry::Shape;
use super::gesture::{DragGesture, DragGestureTarget};
use super::model::{
    DragStore, Frame, Ghost, ItemLook, ItemSpec, Kind, LayoutFrames, cell_key, drag_item_style,
    resting_tail,
};
use super::profiles::Edge;
use crate::sidebar::kit::geometry::PaneSlot;
use crate::ui::theme::layout;

/// The drag of one sidebar: its controller and the press of each item.
pub struct DragProvider<St: DragStore> {
    pub controller: DragController<St, LayoutFrames>,
    gestures: BTreeMap<String, DragGesture>,
}

/// A host state that owns a sidebar drag.
pub trait DragHost: 'static {
    type Store: DragStore + 'static;
    fn drag(&self) -> &DragProvider<Self::Store>;
    fn drag_mut(&mut self) -> &mut DragProvider<Self::Store>;
}

/// The controller with the key that the press began on (`begin: (x, y) => controller.begin(key, x, y)`).
struct Pressed<'a, St: DragStore> {
    controller: &'a mut DragController<St, LayoutFrames>,
    key: &'a str,
}

impl<St: DragStore> DragGestureTarget for Pressed<'_, St> {
    fn begin(&mut self, x: f32, y: f32) {
        self.controller.begin(self.key, x, y);
    }

    fn move_to(&mut self, x: f32, y: f32) {
        self.controller.move_to(x, y);
    }

    fn end(&mut self, commit: bool) {
        if commit {
            self.controller.end(true)
        } else {
            self.controller.interrupt()
        }
    }
}

impl<St: DragStore> DragProvider<St> {
    pub fn new(store: St) -> DragProvider<St> {
        DragProvider {
            controller: DragController::new(store, LayoutFrames::default()),
            gestures: BTreeMap::new(),
        }
    }

    /// The ghost that the sidebar draws over its rows (`children(ghost, controller)`).
    pub fn ghost(&self) -> Option<&Ghost> {
        self.controller.ghost.as_ref()
    }

    /// Fires the timers due at `clock` (seconds, [`rune::Tx::clock`]). It returns whether the drag still moves.
    pub fn poll(&mut self, clock: f64) -> bool {
        self.controller.advance(clock * 1000.0);
        self.take_scroll();
        self.controller.next_wake().is_some()
    }

    /// When the owner's poll must run next, in seconds.
    pub fn wake(&self) -> Option<f64> {
        self.controller.next_wake().map(|ms| ms / 1000.0)
    }

    /// The offset that the auto-scroll asks the list's scroll view to take, once.
    pub fn take_scroll(&mut self) -> Option<f32> {
        self.controller.scroll_to.take()
    }

    /// The native `dragEscape` event, and the sidebar leaving (`DragProvider.tsx:29-35`).
    pub fn escape(&mut self) {
        if self.controller.active() {
            self.controller.end(false);
        }
    }

    /// One phase of the press on `key`. A tail never drags (`dragGesture(spec.kind !== "tail")`).
    pub fn on_drag(&mut self, key: &str, tail: bool, d: &Drag, clock: f64) {
        self.controller.advance(clock * 1000.0);
        let gesture = self
            .gestures
            .entry(key.to_owned())
            .or_insert_with(|| DragGesture::new(!tail));
        gesture.on_drag(
            &mut Pressed {
                controller: &mut self.controller,
                key,
            },
            d,
        );
        if matches!(d.phase, rune::Phase::Up) {
            self.gestures.remove(key);
        }
    }

    /// An item's view was laid out at `frame`: register the item on first sight (`useDragItem`'s
    /// `items.add`), and keep its spec current (`Object.assign(item, spec)`).
    pub fn report_item(&mut self, key: &str, spec: ItemSpec, frame: Frame) {
        let c = &mut self.controller;
        c.world.items.insert(key.to_owned(), frame);
        match c.items.get(key) {
            Some(item) => *item.spec.borrow_mut() = spec,
            None => {
                let item = c.create(key, spec);
                c.items.set(item);
            }
        }
    }

    /// The header of a group or a live folder was laid out (`headerRef`).
    pub fn report_header(&mut self, key: &str, frame: Frame) {
        self.controller.world.headers.insert(key.to_owned(), frame);
    }

    /// A region was laid out: `tiles`, `pinnedGroups`, `list` or `folder`.
    pub fn report_region(&mut self, name: &str, frame: Frame) {
        self.controller.world.regions.insert(name.to_owned(), frame);
        if name == "tiles" && self.controller.active() {
            self.controller.tiles_laid_out();
        }
    }

    /// The root of the sidebar was laid out.
    pub fn report_root(&mut self, frame: Frame) {
        self.controller.world.root = Some(frame);
    }

    /// The scroll view of the list was laid out.
    pub fn report_viewport(&mut self, frame: Frame) {
        self.controller.world.viewport = Some(frame);
        self.controller.scrolls = true;
    }

    /// A profile icon was laid out (`useProfileTarget`).
    pub fn report_profile(&mut self, profile_id: &str, frame: Frame) {
        let profiles = &mut self.controller.world.profiles;
        match profiles.iter_mut().find(|(id, _)| id == profile_id) {
            Some(slot) => slot.1 = frame,
            None => profiles.push((profile_id.to_owned(), frame)),
        }
    }

    /// An item left the page (`items.add`'s cleanup).
    pub fn forget_item(&mut self, key: &str) {
        self.controller.items.delete(key);
        self.controller.world.items.remove(key);
        self.controller.world.headers.remove(key);
    }

    /// `useDropInto`.
    pub fn drop_into(&self, group_id: &str) -> bool {
        self.controller.marks.drop_into.as_deref() == Some(group_id)
    }

    /// `useDropTile`.
    pub fn drop_tile(&self) -> Option<Shape> {
        self.controller.marks.tile
    }

    /// `useDropRow`.
    pub fn drop_row(&self) -> Option<Shape> {
        self.controller.marks.row
    }

    /// `useDropPane`.
    pub fn drop_pane(&self) -> Option<PaneSlot> {
        self.controller.marks.pane
    }

    /// `useDropPins`.
    pub fn drop_pins(&self) -> bool {
        self.controller.marks.pins
    }

    /// `usePinSlots` (`DragProvider.tsx:66-77`): the slot of each tile cell, with room for the dropped tiles
    /// before `pinBefore`; a source keeps the slot of the cell after it.
    pub fn pin_slots(&self, cells: &[String]) -> Vec<usize> {
        let m = &self.controller.marks;
        let mut slot = 0;
        cells
            .iter()
            .map(|cell| {
                let key = cell_key(cell);
                if m.pin_before.as_deref() == Some(key.as_str()) {
                    slot += m.pin_count;
                }
                let at = slot;
                if !m.sources.contains(&key) {
                    slot += 1;
                }
                at
            })
            .collect()
    }

    /// `usePinnedCount` (`DragProvider.tsx:78-79`): the tiles that show, with the dropped ones.
    pub fn pinned_count(&self, cells: &[String]) -> usize {
        let m = &self.controller.marks;
        cells
            .iter()
            .filter(|c| !m.sources.contains(&cell_key(c)))
            .count()
            + m.pin_count
    }

    /// `useFolderTarget`.
    pub fn folder_target(&self, key: &str) -> bool {
        self.controller.marks.folder_target.as_deref() == Some(key)
    }

    /// `useFolderAway`.
    pub fn folder_away(&self) -> bool {
        self.controller.marks.folder_away
    }

    /// `useEdgeHold`.
    pub fn edge_hold(&self) -> Option<Edge> {
        self.controller.marks.edge_hold
    }

    /// `useOverProfiles`.
    pub fn over_profiles(&self) -> bool {
        self.controller.marks.over_profiles
    }

    /// `useProfileHold`.
    pub fn profile_hold(&self, profile_id: &str) -> bool {
        self.controller.marks.profile_hold.as_deref() == Some(profile_id)
    }

    /// `useDragFolded`.
    pub fn drag_folded(&self, key: &str) -> bool {
        self.controller.marks.folded.as_deref() == Some(key)
    }

    /// `useDragging`.
    pub fn dragging(&self) -> bool {
        !self.controller.marks.sources.is_empty()
    }

    /// `useCollapsingSlot` (`DragProvider.tsx:101-106`): a dragged row pulls the slot under it up by its gap.
    pub fn collapsing_slot(&self, key: &str, gap: f32) -> Option<f32> {
        let c = &self.controller;
        let item = c
            .marks
            .sources
            .contains(key)
            .then(|| c.items.get(key))
            .flatten()?;
        (!item.is_tile()).then_some(-gap)
    }

    /// The split half that `key` shows (`splitSide`).
    pub fn split_side(&self, key: &str) -> Option<ria_state::sidebar::SplitHalfMarkSide> {
        let split = self.controller.marks.split.as_ref()?;
        (split.key == key).then_some(split.side)
    }
}

/// Applies the style of a drag item at the controller's clock (`dragItemStyle`).
fn styled(mut child: El, style: super::model::DragStyle) -> El {
    if let Some(m) = style.margin_top {
        child = child.mt(m);
    }
    if let Some(h) = style.height {
        child = child.h(h);
    }
    if let Some(m) = style.margin_bottom {
        child = child.mb(m);
    }
    if let Some(p) = style.padding_top {
        child = child.pt(p);
    }
    if let Some(o) = style.opacity {
        child = child.opacity(o);
    }
    if style.clip {
        child = child.clip_rounded(0.0);
    }
    child
}

fn frame_of(r: [f32; 4]) -> Frame {
    Frame::new(r[0], r[1], r[2], r[3])
}

fn wake<S: DragHost>(state: &S, tx: &mut Tx) {
    if let Some(due) = state.drag().wake() {
        tx.wake_at(due);
    }
}

/// `useDragItem` (`DragProvider.tsx:108-155`): `child` as a drag item under `key`. It reports its frame, takes a
/// press as a drag, and shuts, hides or pads as the marks say. `in_fold` is `FoldEntryContext`, and `clipped` is
/// the clip of a sliding entry (`EntryMotion.tsx`).
pub fn drag_item<S: DragHost>(
    state: &S,
    key: &str,
    spec: ItemSpec,
    child: El,
    clipped: bool,
    in_fold: bool,
) -> El {
    let provider = state.drag();
    let c = &provider.controller;
    let tail = matches!(spec.kind, Kind::Tail);
    let child = match c.items.get(key) {
        Some(item) => {
            let mark = c.marks.mark_of(key);
            let look = ItemLook {
                source: mark & super::geometry::SOURCE != 0,
                landing: mark & super::geometry::LANDING != 0,
                clipped,
                in_fold,
                row_gap: layout::row_gap(),
            };
            styled(child, drag_item_style(&item, look, c.now))
        }
        None if tail => child.mt(resting_tail()),
        None => child,
    };
    let layout_key = key.to_owned();
    let press_key = key.to_owned();
    child
        .on_drawn_layout(move |s: &mut S, r| {
            s.drag_mut()
                .report_item(&layout_key, spec.clone(), frame_of(r))
        })
        .on_drag(move |s: &mut S, d: &mut Drag, tx| {
            s.drag_mut().on_drag(&press_key, tail, d, tx.clock());
            wake(s, tx);
        })
}

/// `headerRef`: `child` is the header of the group or live folder `key`.
pub fn drag_header<S: DragHost>(key: &str, child: El) -> El {
    let key = key.to_owned();
    child.on_drawn_layout(move |s: &mut S, r| s.drag_mut().report_header(&key, frame_of(r)))
}

/// `child` is the region `name` of the sidebar: `tiles`, `pinnedGroups`, `list` or `folder`.
pub fn drag_region<S: DragHost>(name: &'static str, child: El) -> El {
    child.on_drawn_layout(move |s: &mut S, r| s.drag_mut().report_region(name, frame_of(r)))
}

/// `child` is the root of the sidebar.
pub fn drag_root<S: DragHost>(child: El) -> El {
    child.on_drawn_layout(move |s: &mut S, r| s.drag_mut().report_root(frame_of(r)))
}

/// `child` is the scroll view of the list.
pub fn drag_viewport<S: DragHost>(child: El) -> El {
    child.on_drawn_layout(move |s: &mut S, r| s.drag_mut().report_viewport(frame_of(r)))
}

/// `useProfileTarget`: `child` is the icon of `profile_id`.
pub fn profile_target<S: DragHost>(profile_id: &str, child: El) -> El {
    let id = profile_id.to_owned();
    child.on_drawn_layout(move |s: &mut S, r| s.drag_mut().report_profile(&id, frame_of(r)))
}
