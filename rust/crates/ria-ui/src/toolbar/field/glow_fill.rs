// Ported from ardia apps/browser/src/components/toolbar/FieldGlowFill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `FieldGlowFill`: the look and the timings that Ardia hands a native glow view (`FieldGlowView`) to draw the load
//! fill on the platform.
//!
//! Changes from Ardia: Ria has no native glow view, so [`FIELD_GLOW_AVAILABLE`] is false and the address field
//! draws the fill of `load_fill.rs`; the look and timings stay here, checked against the calibration of
//! `glow_calibration.rs`, for the native view to take.

use rune::Color;

use crate::toolbar::bar::tokens::FIELD_LOAD;
use crate::ui::primitives::GradientStop;

/// `fieldGlowAvailable` (state/tabs/fieldGlow.ts:4).
pub const FIELD_GLOW_AVAILABLE: bool = false;

/// `FIELD_GLOW_TIMINGS` (FieldGlowFill.tsx:13): show, progress, finish, hold and hide, in milliseconds.
pub fn field_glow_timings() -> [f32; 5] {
    let m = &FIELD_LOAD.motion;
    [
        m.show.duration,
        m.progress.duration,
        m.finish.duration,
        m.hold,
        m.hide.duration,
    ]
}

/// `FieldGlowLook` (`components/ui`): what the native view draws.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldGlowLook {
    pub color: Color,
    pub glow: Vec<GradientStop>,
    pub tail_fade: Vec<f32>,
    pub cap_fade: Vec<f32>,
    pub tail: f32,
    pub cap: f32,
    pub front_share: f32,
    pub tail_ceiling: f32,
    pub line: f32,
    pub floor: f32,
}

/// `fieldGlowLook` (FieldGlowFill.tsx:26-37).
pub fn field_glow_look(color: Color) -> FieldGlowLook {
    FieldGlowLook {
        color,
        glow: FIELD_LOAD.glow.to_vec(),
        tail_fade: FIELD_LOAD.tail_fade.to_vec(),
        cap_fade: FIELD_LOAD.cap_fade.to_vec(),
        tail: FIELD_LOAD.tail,
        cap: FIELD_LOAD.cap,
        front_share: FIELD_LOAD.front_share_of_field,
        tail_ceiling: FIELD_LOAD.tail_ceiling,
        line: FIELD_LOAD.line,
        floor: FIELD_LOAD.floor,
    }
}

#[cfg(test)]
mod tests {
    use super::super::glow_calibration::{HOLD, STEPS};
    use super::*;

    #[test]
    fn the_timings_are_the_calibrated_steps() {
        let [show, progress, finish, hold, hide] = field_glow_timings();
        let durations: Vec<f32> = STEPS.iter().map(|s| s.duration).collect();
        assert_eq!(durations, [show, progress, finish, hide]);
        assert_eq!(hold, HOLD);
    }
}
