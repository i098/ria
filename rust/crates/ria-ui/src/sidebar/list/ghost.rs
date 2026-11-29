// Ported from ardia apps/browser/src/components/sidebar/GhostEntry.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The ghost of an entry that left a list (`GhostEntry.tsx`): the closed tab, split or group fades out at its old
//! place while the rows under it slide up.
//!
//! Changes from Ardia:
//! - Ardia snapshots the store before a change (`snapshotEntry`) and draws the snapshot again in a `GhostSlot`.
//!   Rune keeps a removed node on screen through its removal transition and draws the frame it had last, so the
//!   ghost is the closed row itself: its real content, in the hovered or the plain form it had when it closed,
//!   with its sound and close marks. The snapshot types and their drawing are not ported.
//! - The removal pops the node out of the flow (`pop_layout`), as `GhostSlot` floats at the old top, so the rows
//!   under it slide at once.

use rune::{Spring, SpringPair, Transition};

use crate::sidebar::kit::tokens::sidebar_motion;

/// The fade of a ghost (A-116): `SIDEBAR_MOTION.listFade` with no bounce.
// shortcut: Rune transitions run on springs, so `curve.cssEaseOut` is a spring of the same length.
pub fn fade_spring() -> Spring {
    Spring::new(sidebar_motion::LIST_FADE / 1000.0, 0.0)
}

/// The transition of an entry of a list: it appears at once, and it leaves as a ghost that fades out in place.
/// A list that does not animate drops its entries at once.
pub fn ghost_transition(animated: bool) -> Transition {
    if !animated {
        return Transition::none();
    }
    let fade = fade_spring();
    Transition::asymmetric(
        Transition::none(),
        Transition::opacity().springs(SpringPair::new(fade, fade)),
    )
}
