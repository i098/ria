// Ported from ardia apps/browser/src/components/window/swipeClose.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SwipeCloseContext` (`swipeClose.ts:4-8`): the close of a pane by a back swipe.
//!
//! Changes from Ardia: Ardia's pane passes its close callback down a React context; Ria's pane is the swipe store,
//! so [`use_swipe_close`] asks the store whether the pane has one and [`swipe_close`] runs it. The close runs when
//! the swipe lifts past one swipe unit or flicks.

use super::motion::SWIPE_UNIT;
use super::state::{with_store, with_store_mut};
use super::{Phase, SwipeEvent};

/// `useSwipeClose()`: whether the pane has a swipe close.
pub fn use_swipe_close() -> bool {
    with_store(|s| s.has_swipe_close())
}

/// The `SwipeClose` callback of the pane: one event of a back swipe that closes it.
pub fn swipe_close(e: &SwipeEvent) {
    let closes = match e.phase {
        Phase::Swipe => true,
        Phase::Ended => e.distance >= SWIPE_UNIT,
        _ => false,
    };
    if closes {
        with_store_mut(|s| s.close_pane());
    }
}
