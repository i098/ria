// Ported from ardia apps/browser/src/components/bookmarks/barMotion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The motion of the bookmarks bar (`barMotion.ts:1-25`; rust/ANIMATIONS.md A-148 to A-152).
//!
//! Changes from Ardia:
//! - `useEased` and `useSlide` are hooks over an `Animated.Value`. Rune runs the motion: the view states the target
//!   (an opacity or an offset) and these return the [`Anim`] that reaches it.
//! - `measureRect` reads a view's window rectangle. A Rune element reports its rectangle through `on_layout`, so the
//!   bar keeps the rectangles of the last frame and this module has no `measure_rect`.
//! - Under Reduce Motion, or while it is unknown, the fades and the slide land at once, as the kit hover fill does.

use rune::Anim;

use super::tokens::bookmarks_bar::{HOVER_IN, HOVER_OUT};
use crate::ui::motion::motion::SpringSpec;
use crate::ui::motion::{curve, reduce_motion};

/// `SLIDE` of `tabstrip/tokens.ts:80-82`: a critically damped spring with `omega` 90 (`REORDER_OMEGA`).
const SLIDE: SpringSpec = SpringSpec {
    response: std::f32::consts::TAU / 90.0,
    damping: 1.0,
};

fn instant() -> bool {
    reduce_motion() != Some(false)
}

/// `useEased(on)`: a plate, a ring or the drop line eases in over `hoverIn` and out over `hoverOut` on
/// `curve.enter` (A-149, A-150, A-152).
pub fn eased(on: bool) -> Anim {
    if instant() {
        return Anim::INSTANT;
    }
    Anim::new(curve::ENTER.tween(if on { HOVER_IN } else { HOVER_OUT }))
}

/// `useSlide`: a chip or the drop line springs to its new offset on `SLIDE` (A-148, A-152).
pub fn slide() -> Anim {
    if instant() {
        return Anim::INSTANT;
    }
    SLIDE.anim()
}
