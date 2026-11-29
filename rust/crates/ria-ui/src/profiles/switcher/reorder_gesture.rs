// Ported from ardia apps/browser/src/components/profiles/useDotReorder.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The reorder gesture of the switcher row (`useDotReorder.ts:9-96`): a horizontal drag lifts one mark, its
//! neighbours make room, and the release commits the new order.
//!
//! Changes from Ardia:
//! - A plain state value replaces the hook's refs and pan responders; the row calls [`ReorderGesture::moved`] and
//!   [`ReorderGesture::end`] from one Rune `on_drag` per cell, with the pointer travel Rune gives.
//! - Rune runs `on_press` on a release inside the cell even after a drag, so the gesture swallows that one press
//!   ([`ReorderGesture::take_press`]); React Native's pan responder took the touch away from the `Pressable`.
//! - The haptic tick is returned to the caller, which asks the host for it.

use std::collections::HashMap;

use rune::{Anim, Curve};

use super::dot_reorder::{dot_drag, dot_shifts, moved_order};
use crate::ui::motion::{curve, duration};

/// `DRAG_START_DISTANCE` (`useDotReorder.ts:9`).
pub const DRAG_START_DISTANCE: f32 = 4.0;

/// The state of one switcher row's reorder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReorderGesture {
    /// The id of the lifted mark.
    pub dragging: Option<String>,
    to: Option<usize>,
    offsets: HashMap<String, f32>,
    /// The order was just committed: the cells take their new places at once, with no settle.
    committed: bool,
    swallow_press: bool,
}

/// What a move asks of the host.
#[derive(Clone, Debug, PartialEq)]
pub enum Moved {
    Nothing,
    /// The insertion slot changed: one haptic tick (`useDotReorder.ts:53`).
    SlotChanged,
}

impl ReorderGesture {
    /// The shift of `id` now (`offsetOf`).
    pub fn offset_of(&self, id: &str) -> f32 {
        self.offsets.get(id).copied().unwrap_or(0.0)
    }

    /// The curve the shift of `id` takes: the lifted mark follows the pointer, a commit lands at once, and every
    /// other change settles over `duration.base` on `curve.enter` (`useDotReorder.ts:11`).
    pub fn offset_anim(&self, id: &str) -> Anim {
        if self.committed || self.dragging.as_deref() == Some(id) {
            Anim::INSTANT
        } else {
            Anim::new(Curve::tween(duration::BASE / 1000.0, curve::ENTER.easing()))
        }
    }

    /// A press lands on a mark (`onStartShouldSetPanResponderCapture`).
    pub fn down(&mut self) {
        self.committed = false;
        self.swallow_press = false;
    }

    /// The pointer moved `(dx, dy)` since the press on `id`. Lifts the mark once the travel is more than
    /// [`DRAG_START_DISTANCE`] and more horizontal than vertical (`useDotReorder.ts:80`), then moves it
    /// (`moveTo`, `useDotReorder.ts:43-56`).
    pub fn moved(&mut self, ids: &[String], widths: &[f32], id: &str, dx: f32, dy: f32) -> Moved {
        let Some(from) = ids.iter().position(|other| other == id) else {
            return Moved::Nothing;
        };
        match self.dragging.as_deref() {
            Some(lifted) if lifted != id => Moved::Nothing,
            Some(_) => self.slide(ids, widths, id, from, dx),
            None => self.start(ids, widths, id, from, dx, dy),
        }
    }

    /// Lifts the mark once the travel is more than [`DRAG_START_DISTANCE`] and more horizontal than vertical
    /// (`useDotReorder.ts:80`), and places it.
    fn start(
        &mut self,
        ids: &[String],
        widths: &[f32],
        id: &str,
        from: usize,
        dx: f32,
        dy: f32,
    ) -> Moved {
        if dx.abs() <= DRAG_START_DISTANCE || dx.abs() <= dy.abs() {
            return Moved::Nothing;
        }
        self.dragging = Some(id.to_owned());
        self.to = Some(from);
        self.slide(ids, widths, id, from, dx)
    }

    /// Moves the lifted `from` by `dx` (`moveTo`, `useDotReorder.ts:43-56`), and shifts its neighbours towards the
    /// gap when the slot changes.
    fn slide(&mut self, ids: &[String], widths: &[f32], id: &str, from: usize, dx: f32) -> Moved {
        let drag = dot_drag(widths, from, dx);
        self.offsets.insert(id.to_owned(), drag.shift);
        if self.to == Some(drag.to) {
            return Moved::Nothing;
        }
        self.to = Some(drag.to);
        for (other, shift) in ids.iter().zip(dot_shifts(widths, from, drag.to)) {
            if other != id {
                self.offsets.insert(other.clone(), shift);
            }
        }
        Moved::SlotChanged
    }

    /// The press on `id` ended (`end`, `useDotReorder.ts:57-69`). Returns the new order to commit, or `None` when the
    /// gesture was cancelled, never lifted or left the mark where it was; then every cell settles back.
    pub fn end(&mut self, ids: &[String], id: &str, commit: bool) -> Option<Vec<String>> {
        if self.dragging.as_deref() != Some(id) {
            return None;
        }
        self.dragging = None;
        self.swallow_press = true;
        let from = ids.iter().position(|other| other == id);
        let to = self.to.take();
        self.offsets.clear();
        match (commit, from, to) {
            (true, Some(from), Some(to)) if from != to => {
                self.committed = true;
                Some(moved_order(ids, from, to))
            }
            _ => None,
        }
    }

    /// Whether the press that ends now may switch the profile: not when it ended a reorder.
    pub fn take_press(&mut self) -> bool {
        !std::mem::take(&mut self.swallow_press)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Vec<String> {
        ["a", "b", "c"].map(String::from).to_vec()
    }

    const W: [f32; 3] = [12.0, 12.0, 12.0];

    #[test]
    fn a_reorder_starts_only_after_four_points_of_mostly_horizontal_travel() {
        let mut g = ReorderGesture::default();
        g.down();
        assert_eq!(g.moved(&ids(), &W, "a", 4.0, 0.0), Moved::Nothing);
        assert_eq!(g.moved(&ids(), &W, "a", 5.0, 6.0), Moved::Nothing);
        assert_eq!(g.dragging, None);
        g.moved(&ids(), &W, "a", 5.0, 1.0);
        assert_eq!(g.dragging.as_deref(), Some("a"));
        assert_eq!(g.offset_of("a"), 5.0);
        // A plain click still switches.
        let mut click = ReorderGesture::default();
        click.down();
        assert_eq!(click.end(&ids(), "a", true), None);
        assert!(click.take_press());
    }

    #[test]
    fn each_slot_change_ticks_once_and_shifts_the_neighbours() {
        let mut g = ReorderGesture::default();
        g.down();
        assert_eq!(g.moved(&ids(), &W, "a", 12.0, 0.0), Moved::SlotChanged);
        assert_eq!(g.offset_of("b"), -12.0);
        assert_eq!(g.offset_of("c"), 0.0);
        assert_eq!(g.moved(&ids(), &W, "a", 13.0, 0.0), Moved::Nothing);
        assert_eq!(g.moved(&ids(), &W, "a", 30.0, 0.0), Moved::SlotChanged);
        assert_eq!((g.offset_of("a"), g.offset_of("c")), (24.0, -12.0));
        // Another mark cannot move while one is lifted.
        assert_eq!(g.moved(&ids(), &W, "b", 30.0, 0.0), Moved::Nothing);
    }

    #[test]
    fn release_commits_and_swallows_the_press() {
        let mut g = ReorderGesture::default();
        g.down();
        g.moved(&ids(), &W, "a", 30.0, 0.0);
        assert_eq!(
            g.end(&ids(), "a", true),
            Some(["b", "c", "a"].map(String::from).to_vec())
        );
        assert_eq!(g.offset_anim("b"), Anim::INSTANT);
        assert!(!g.take_press());
        assert!(g.take_press());
    }

    #[test]
    fn cancel_or_no_op_settles_every_cell() {
        let mut g = ReorderGesture::default();
        g.down();
        g.moved(&ids(), &W, "a", 30.0, 0.0);
        assert_eq!(g.end(&ids(), "a", false), None);
        assert_eq!(g.offset_of("b"), 0.0);
        assert_ne!(g.offset_anim("b"), Anim::INSTANT);
        // Lifted, then brought back: no commit.
        g.down();
        g.moved(&ids(), &W, "a", 12.0, 0.0);
        g.moved(&ids(), &W, "a", 6.0, 0.0);
        assert_eq!(g.end(&ids(), "a", true), None);
        assert_eq!(g.offset_of("a"), 0.0);
    }
}
