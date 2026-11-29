// Ported from ardia apps/browser/src/components/find/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The appear animation and the width of the find bar.
//!
//! Changes from Ardia: Rune runs the enter of an element on a spring, not on a timing curve, so `FIND_APPEAR`
//! (`duration.base` on `curve.enter`) is a critically damped spring of the same `duration.base`.

use rune::{Spring, SpringPair, Transition};

use crate::ui::motion::duration;

/// `tokens.ts:3`, `FindBar.tsx:36-39`: the bar fades in from opacity 0 and moves down from −6 pt (ANIMATIONS A-091).
pub fn find_appear() -> Transition {
    let spring = Spring::smooth(duration::BASE / 1000.0, 0.0);
    Transition::offset(0.0, -6.0)
        .combined(Transition::opacity())
        .springs(SpringPair::new(spring, spring))
}

/// `tokens.ts:5`: the width of the bar, in points.
pub const FIND_WIDTH: f32 = 340.0;
