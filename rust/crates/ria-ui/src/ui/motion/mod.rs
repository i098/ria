// Ported from ardia apps/browser/src/components/ui/motion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Ardia's motion, as Rune values and builders: curves, durations, springs, press feedback,
//! the hover fill and slot, the hover-shift check and the pinch math. `source` holds the two
//! settings every control reads (press motion and Reduce Motion).

pub mod css_motion;
mod gallery;
pub mod hover;
pub mod hover_shift;
pub mod hover_slot;
#[allow(clippy::module_inception)] // the issue names `motion/motion.rs`
pub mod motion;
pub mod pinch;
pub mod press;
pub mod settled;
pub mod source;

pub use gallery::gallery;
pub use hover::{HoverFill, HoverSwap, hover_anim, hover_fade, hover_fill, hover_swap};
pub use hover_slot::{Align, HOVER_SLOT_WIDTH, Reserve, Slot, SlotState, Width, slot};
pub use motion::{curve, duration, period, spring, springs};
pub use press::{
    Press, PressScale, SquishKind, bounce_dip, press_release_delay, press_scale, squish,
};
pub use source::{
    PressMotion, bounce_on, motion_allowed, press_motion, reduce_motion, set_press_motion,
    set_reduce_motion,
};

/// `motion.ts:54`: one turn of a spinner, in milliseconds.
pub const PERIOD_SPINNER: f32 = period::SPINNER;
