// Ported from ardia apps/browser/src/components/ui/reduceMotion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The motion settings every Ardia control reads through `motion.ts`: the press-motion mode
//! (`lib/pressMotion.ts`) and Reduce Motion (`reduceMotion.ts`).
//!
//! Placeholder: a store replaces this file's bodies and deletes nothing in a screen. Ardia reads
//! `pressMotion` from the settings store and Reduce Motion from the macOS accessibility setting;
//! Ria keeps both in thread-local cells behind the same getters and setters, as Ardia's
//! `pressMotion.ts:5-19` keeps its module-level `current`.

use std::cell::Cell;

/// Ardia's `PressMotion` (`lib/pressMotion.ts:1-3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PressMotion {
    #[default]
    Still,
    Bounce,
}

thread_local! {
    static PRESS_MOTION: Cell<PressMotion> = const { Cell::new(PressMotion::Still) };
    static REDUCE_MOTION: Cell<Option<bool>> = const { Cell::new(None) };
}

/// `pressMotionNow` (`lib/pressMotion.ts:8`). Placeholder: later the `pressMotion` setting; the
/// default is `Still`, as Ardia's `SETTING_SPECS.pressMotion.default` is.
pub fn press_motion() -> PressMotion {
    PRESS_MOTION.with(Cell::get)
}

/// `setPressMotion` (`lib/pressMotion.ts:10-14`). In the gallery it is the toggle that shows `Bounce`.
pub fn set_press_motion(next: PressMotion) {
    PRESS_MOTION.with(|cell| cell.set(next));
}

/// `reduceMotion` (`reduceMotion.ts:11`): `None` until the first answer, then the system setting.
/// Placeholder: later the macOS accessibility setting through the host.
pub fn reduce_motion() -> Option<bool> {
    REDUCE_MOTION.with(Cell::get)
}

/// The host's answer to the first `isReduceMotionEnabled` read and each later change
/// (`reduceMotion.ts:5-9`).
pub fn set_reduce_motion(next: Option<bool>) {
    REDUCE_MOTION.with(|cell| cell.set(next));
}

/// Whether motion may run: only a `Some(false)` answer turns it on. `usePressScaleMotion` and
/// `useHoverFill` test `reduceMotion() !== false` (`motion.ts:199`, `:222`), so unknown is reduced
/// (ANIMATIONS.md line 60).
pub fn motion_allowed() -> bool {
    reduce_motion() == Some(false)
}

/// Whether the press bounces (the press-motion setting, whatever Reduce Motion says).
pub fn bounce_on() -> bool {
    press_motion() == PressMotion::Bounce
}
