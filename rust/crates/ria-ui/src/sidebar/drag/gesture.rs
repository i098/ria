// Ported from ardia apps/browser/src/components/sidebar/dragGesture.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pointer gesture of a sidebar drag (`dragGesture.ts`): a press becomes a drag once it leaves the click
//! slop, and a tail slot never drags.
//!
//! Changes from Ardia: React Native's pan responder asks on each move whether to take the press. Rune's
//! `on_drag` reports down, move and up, so [`DragGesture`] keeps whether the drag took the press and turns the
//! phases into `begin`, `move` and `end`. The responder's termination request is always refused in Ardia, and
//! Rune never takes a press from its element, so there is no equivalent here.

use rune::{Drag, Phase};

/// `TAB_CLICK_SLOP` (`state/sidebar/heldTabPress.ts:21`): the travel under which a press stays a click.
pub const TAB_CLICK_SLOP: f32 = 10.0;

/// What a drag gesture drives (`DragGestureTarget`, `dragGesture.ts:6-10`).
pub trait DragGestureTarget {
    fn begin(&mut self, x: f32, y: f32);
    fn move_to(&mut self, x: f32, y: f32);
    fn end(&mut self, commit: bool);
}

/// `leavesClickSlop` (`dragGesture.ts:12`).
pub fn leaves_click_slop(dx: f32, dy: f32) -> bool {
    dx.hypot(dy) > TAB_CLICK_SLOP
}

/// The state of one press (`dragGesture`, `dragGesture.ts:14-23`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragGesture {
    draggable: bool,
    start: (f32, f32),
    granted: bool,
}

impl DragGesture {
    pub fn new(draggable: bool) -> DragGesture {
        DragGesture {
            draggable,
            ..DragGesture::default()
        }
    }

    /// `onMoveShouldSetPanResponder`: whether a press that travelled (`dx`, `dy`) becomes a drag.
    pub fn should_set(&self, dx: f32, dy: f32) -> bool {
        self.draggable && leaves_click_slop(dx, dy)
    }

    /// The press went down at window point (`x`, `y`).
    pub fn down(&mut self, x: f32, y: f32) {
        self.start = (x, y);
        self.granted = false;
    }

    /// The pointer moved to (`x`, `y`), `dx`, `dy` from the press. The first move past the slop grants the drag
    /// at the press point (`onPanResponderGrant` with `x0`, `y0`); each move after it follows the pointer.
    pub fn moved(&mut self, target: &mut impl DragGestureTarget, x: f32, y: f32, dx: f32, dy: f32) {
        if !self.granted {
            if !self.should_set(dx, dy) {
                return;
            }
            self.granted = true;
            target.begin(self.start.0, self.start.1);
        }
        target.move_to(x, y);
    }

    /// The press ended: a release commits (`onPanResponderRelease`), a cancel does not
    /// (`onPanResponderTerminate`). A press that never left the slop ends nothing.
    pub fn up(&mut self, target: &mut impl DragGestureTarget, cancelled: bool) {
        if std::mem::take(&mut self.granted) {
            target.end(!cancelled);
        }
    }

    /// Whether this press is a drag.
    pub fn granted(&self) -> bool {
        self.granted
    }

    /// Runs one phase of a Rune drag.
    pub fn on_drag(&mut self, target: &mut impl DragGestureTarget, d: &Drag) {
        let [x, y] = d.window_point();
        match d.phase {
            Phase::Down => self.down(x, y),
            Phase::Move => self.moved(target, x, y, d.dx, d.dy),
            Phase::Up => self.up(target, d.cancelled()),
        }
    }
}
