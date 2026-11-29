// Ported from ardia apps/browser/src/components/tabstrip/WindowDropGlow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `WindowDropGlow` (`WindowDropGlow.tsx:11-31`), A-056: while a dragged tab is over this window, an accent ring
//! and the drop-zone fill fade in over `DROP_GLOW_MS` on the curve `enter`, and out again when it leaves.
//!
//! Changes from Ardia:
//! - `useTabDrag((d) => d.overWindow === windowId)` is [`super::state::StripUi::drop_over`]. `DropGlowPlace` is a
//!   pin of the four edges and a radius.
//! - Reduce Motion lands the glow at once, as the hover fill does.

use rune::{Anim, Curve, El, el};

use super::tokens::{DROP_GLOW_MS, DROP_RING_WIDTH};
use crate::ui::motion::{curve, reduce_motion};
use crate::ui::theme::Theme;

/// Where the glow sits in its parent: the left, top, right and bottom pins, and the radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropGlowPlace {
    pub pins: [Option<f32>; 4],
    pub radius: f32,
}

/// `WindowDropGlow`.
pub fn window_drop_glow(theme: &Theme, place: DropGlowPlace, over: bool) -> El {
    let [left, top, right, bottom] = place.pins;
    let anim = if reduce_motion() != Some(false) {
        Anim::INSTANT
    } else {
        Anim::new(Curve::tween(DROP_GLOW_MS / 1000.0, curve::ENTER.easing()))
    };
    el().pin(left, top, right, bottom)
        .radius(place.radius)
        .border(DROP_RING_WIDTH, theme.accent)
        .fill(theme.drop_zone_fill)
        .inert()
        .opacity(if over { 1.0 } else { 0.0 })
        .opacity_motion(anim)
}
