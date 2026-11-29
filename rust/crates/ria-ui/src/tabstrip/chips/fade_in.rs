// Ported from ardia apps/browser/src/components/tabstrip/FadeIn.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `FadeIn` (`FadeIn.tsx:6-15`), A-032: a part that mounts fades in over `FADE_IN_MS`. The chips and the pinned
//! dock use it.
//!
//! Changes from Ardia:
//! - Rune plays the entrance of an element as a transition, so the fade is a [`Transition::opacity`] that springs
//!   over the same time rather than an `Animated.timing` started in an effect. The element is not absolutely placed
//!   here: the caller places it.

use rune::{El, Spring, SpringPair, Transition};

use super::tokens::FADE_IN_MS;
use crate::ui::floating::timing_spring;

/// The entrance of a part that fades in.
pub fn fade_in_transition() -> Transition {
    Transition::opacity().springs(SpringPair::new(timing_spring(FADE_IN_MS), Spring::NONE))
}

/// `FadeIn`: `body` takes no pointer and fades in when it mounts.
pub fn fade_in(body: El) -> El {
    body.inert().transition(fade_in_transition())
}
