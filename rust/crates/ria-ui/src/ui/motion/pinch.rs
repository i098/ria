// Ported from ardia apps/browser/src/components/ui/pinch.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pinch math of Ardia's tab-switcher and window gestures (`pinch.ts`), the gesture area
//! that drives it (`PinchArea.tsx`) and the spring its values settle on (`PinchArea.tsx:7-11`).
//!
//! Changes from Ardia:
//! - `PinchMotion` is a trait the owner of the values implements; Ardia passes a record of closures.
//! - `PinchArea` is a function that adds the handler to an `El`. Ardia's `MagnifyArea` reports a
//!   magnification per phase; Rune's `MagnifyEvent` carries a delta, so the area sums the deltas
//!   of one gesture into the magnification `pinch_step` takes.
//! - `overshootClamping: true` becomes a baked tween that stops where the snappy spring first
//!   reaches its target: Rune's `Spring` has no clamp.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::{Anim, El, GesturePhase, MagnifyEvent, Tx};

use super::css_motion;

pub const PINCH_OPEN_AT: f32 = 0.3;
pub const PINCH_CLOSE_AT: f32 = -0.25;
const SPREAD_TO_TAB: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinchOutcome {
    Open,
    Close,
    Stay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinchPhase {
    Began,
    Changed,
    Ended,
    Cancelled,
}

/// `pinchOutcome` (`pinch.ts:8-12`).
pub fn pinch_outcome(magnification: f32) -> PinchOutcome {
    if magnification >= PINCH_OPEN_AT {
        PinchOutcome::Open
    } else if magnification <= PINCH_CLOSE_AT {
        PinchOutcome::Close
    } else {
        PinchOutcome::Stay
    }
}

/// What the owner of the pinch values does, one method per `PinchMotion` callback (`pinch.ts:26-34`).
pub trait PinchMotion {
    fn reduce(&self) -> bool;
    fn idle(&self) -> bool;
    fn begin(&mut self);
    fn follow(&mut self, magnification: f32);
    fn settle(&mut self);
    fn open(&mut self);
    fn close(&mut self);
}

/// `pinchStep` (`pinch.ts:36-47`).
pub fn pinch_step<M: PinchMotion + ?Sized>(motion: &mut M, phase: PinchPhase, magnification: f32) {
    if motion.idle() {
        return;
    }
    let reduce = motion.reduce();
    if phase == PinchPhase::Began && !reduce {
        motion.begin();
    }
    if phase == PinchPhase::Ended || phase == PinchPhase::Cancelled {
        let outcome = if phase == PinchPhase::Ended {
            pinch_outcome(magnification)
        } else {
            PinchOutcome::Stay
        };
        return match outcome {
            PinchOutcome::Close => motion.close(),
            PinchOutcome::Open => motion.open(),
            PinchOutcome::Stay if !reduce => motion.settle(),
            PinchOutcome::Stay => {}
        };
    }
    if !reduce {
        motion.follow(magnification);
    }
}

/// `pinchFollow` (`pinch.ts:16-19`): `(progress, expand)`.
pub fn pinch_follow(magnification: f32, start_scale: f32) -> (f32, f32) {
    let unit = |v: f32| v.clamp(0.0, 1.0);
    if magnification >= 0.0 {
        return (1.0, unit(magnification / SPREAD_TO_TAB));
    }
    (
        unit((1.0 + magnification - start_scale) / (1.0 - start_scale)),
        0.0,
    )
}

/// `pinchScale` (`pinch.ts:21-24`).
pub fn pinch_scale(magnification: f32, smallest: f32, largest: f32) -> f32 {
    if magnification >= 0.0 {
        return 1.0 + (largest - 1.0) * (magnification / SPREAD_TO_TAB).clamp(0.0, 1.0);
    }
    (1.0 + magnification).max(smallest)
}

/// `PINCH_SPRING` (`PinchArea.tsx:7`): the snappy spring with `overshootClamping`, which is
/// [`css_motion::clamped_snappy`] in Rune.
pub fn pinch_spring() -> Anim {
    Anim::new(css_motion::clamped_snappy())
}

/// `PinchArea` (`PinchArea.tsx:13-17`): trackpad pinches over `area` drive `motion` through
/// [`pinch_step`]. A pinch is taken only while `enabled`.
pub fn pinch_area<S: 'static>(area: El, motion: Rc<RefCell<dyn PinchMotion>>, enabled: bool) -> El {
    let magnification = Cell::new(0.0f32);
    area.on_magnify(move |_: &mut S, ev: MagnifyEvent, _: &mut Tx| {
        if !enabled {
            return false;
        }
        // One gesture's deltas add up to its magnification.
        let phase = match ev.phase {
            GesturePhase::Began => PinchPhase::Began,
            GesturePhase::Moved => PinchPhase::Changed,
            GesturePhase::Ended => PinchPhase::Ended,
        };
        let before = if phase == PinchPhase::Began {
            0.0
        } else {
            magnification.get()
        };
        magnification.set(before + ev.delta);
        pinch_step(&mut *motion.borrow_mut(), phase, magnification.get());
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    // pinch.test.mjs
    #[test]
    fn a_small_pinch_either_way_springs_back_and_only_a_deliberate_one_opens_or_closes() {
        for m in [
            0.0,
            0.05,
            -0.05,
            0.1,
            -0.1,
            0.2,
            -0.2,
            PINCH_OPEN_AT - 0.01,
            PINCH_CLOSE_AT + 0.01,
        ] {
            assert_eq!(pinch_outcome(m), PinchOutcome::Stay, "{m}");
        }
        assert_eq!(pinch_outcome(PINCH_OPEN_AT), PinchOutcome::Open);
        assert_eq!(pinch_outcome(0.8), PinchOutcome::Open);
        assert_eq!(pinch_outcome(PINCH_CLOSE_AT), PinchOutcome::Close);
        assert_eq!(pinch_outcome(-0.7), PinchOutcome::Close);
    }

    #[test]
    fn the_card_follows_the_fingers() {
        assert_eq!(pinch_follow(0.0, 0.12), (1.0, 0.0));
        let pinched = pinch_follow(-0.25, 0.12);
        assert_eq!(pinched.1, 0.0);
        assert!((0.12 + 0.88 * pinched.0 - 0.75).abs() < 1e-6);
        assert_eq!(pinch_follow(-2.0, 0.12), (0.0, 0.0));
        assert!(near(pinch_follow(0.2, 0.12).1, 0.5));
        assert_eq!(pinch_follow(3.0, 0.12), (1.0, 1.0));
        let mut last = -1.0;
        let mut m = 0.0;
        while m <= 0.5 {
            let expand = pinch_follow(m, 0.12).1;
            assert!(expand >= last, "expand goes down at {m}");
            last = expand;
            m += 0.05;
        }
    }

    #[test]
    fn a_window_follows_the_fingers_within_its_bounds() {
        assert_eq!(pinch_scale(0.0, 0.6, 1.04), 1.0);
        assert!(near(pinch_scale(-0.2, 0.6, 1.04), 0.8));
        assert_eq!(pinch_scale(-0.9, 0.6, 1.04), 0.6);
        assert!(near(pinch_scale(0.2, 0.6, 1.04), 1.02));
        assert_eq!(pinch_scale(5.0, 0.6, 1.04), 1.04);
    }

    struct Recorder {
        reduce: bool,
        idle: bool,
        calls: Vec<String>,
    }

    impl PinchMotion for Recorder {
        fn reduce(&self) -> bool {
            self.reduce
        }
        fn idle(&self) -> bool {
            self.idle
        }
        fn begin(&mut self) {
            self.calls.push("begin".into());
        }
        fn follow(&mut self, m: f32) {
            self.calls.push(format!("follow {m}"));
        }
        fn settle(&mut self) {
            self.calls.push("settle".into());
        }
        fn open(&mut self) {
            self.calls.push("open".into());
        }
        fn close(&mut self) {
            self.calls.push("close".into());
        }
    }

    fn recorder(reduce: bool, idle: bool) -> Recorder {
        Recorder {
            reduce,
            idle,
            calls: Vec::new(),
        }
    }

    fn run(motion: &mut Recorder, steps: &[(PinchPhase, f32)]) {
        for (phase, m) in steps {
            pinch_step(motion, *phase, *m);
        }
    }

    #[test]
    fn a_gesture_follows_live_then_commits_past_a_threshold_or_settles_back() {
        let mut spring = recorder(false, false);
        run(
            &mut spring,
            &[
                (PinchPhase::Began, 0.0),
                (PinchPhase::Changed, -0.1),
                (PinchPhase::Ended, -0.1),
            ],
        );
        assert_eq!(spring.calls, ["begin", "follow 0", "follow -0.1", "settle"]);
        let mut closing = recorder(false, false);
        run(
            &mut closing,
            &[
                (PinchPhase::Began, 0.0),
                (PinchPhase::Changed, -0.3),
                (PinchPhase::Ended, -0.3),
            ],
        );
        assert_eq!(closing.calls.last().map(String::as_str), Some("close"));
        let mut opening = recorder(false, false);
        run(
            &mut opening,
            &[
                (PinchPhase::Began, 0.0),
                (PinchPhase::Changed, 0.35),
                (PinchPhase::Ended, 0.35),
            ],
        );
        assert_eq!(opening.calls.last().map(String::as_str), Some("open"));
        let mut cancelled = recorder(false, false);
        run(
            &mut cancelled,
            &[
                (PinchPhase::Began, 0.0),
                (PinchPhase::Changed, 0.5),
                (PinchPhase::Cancelled, 0.5),
            ],
        );
        assert_eq!(cancelled.calls.last().map(String::as_str), Some("settle"));
    }

    #[test]
    fn with_reduce_motion_nothing_follows_the_fingers_and_only_the_thresholds_act() {
        let mut still = recorder(true, false);
        run(
            &mut still,
            &[
                (PinchPhase::Began, 0.0),
                (PinchPhase::Changed, -0.1),
                (PinchPhase::Ended, -0.1),
                (PinchPhase::Began, 0.0),
                (PinchPhase::Ended, -0.3),
            ],
        );
        assert_eq!(still.calls, ["close"]);
        let mut gone = recorder(false, true);
        run(
            &mut gone,
            &[(PinchPhase::Began, 0.0), (PinchPhase::Ended, 0.5)],
        );
        assert!(gone.calls.is_empty());
    }
}
