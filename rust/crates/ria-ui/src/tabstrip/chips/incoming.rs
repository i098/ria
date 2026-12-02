// Ported from ardia apps/browser/src/components/tabstrip/IncomingTab.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `IncomingGap` (`IncomingTab.tsx:45-60`), A-035: while another window's tab aims at a slot of this strip, a gap
//! there grows from nothing to a chip width over `INCOMING_GAP_MS`, and its gap to the next chip with it.
//!
//! Changes from Ardia:
//! - `useIncomingTab` and `incomingIndex` read the cross-window drag of the surface drag engine (issue #316). The
//!   chips read the slot and the width from [`super::state::StripUi::incoming`].
//! - The width and the margin ease with Rune's layout spring of the same time, not an `Animated.Value`.

use rune::{El, el};

use super::tokens::{GAP, INCOMING_GAP_MS, TOP_STRIP_HEIGHT};
use crate::ui::floating::timing_spring;

/// The gap at a slot: `width` wide when `open`, else nothing, with the chip gap folded away.
pub fn incoming_gap(open: bool, width: f32) -> El {
    el().h(TOP_STRIP_HEIGHT)
        .w(if open { width } else { 0.0 })
        .mr(if open { 0.0 } else { -GAP })
        .inert()
        .motion(timing_spring(INCOMING_GAP_MS))
}
