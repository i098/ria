// Ported from ardia apps/browser/src/components/toolbar/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The sizes and the motion of the toolbar row.
//!
//! Changes from Ardia: the durations are milliseconds as `f32`, as [`crate::ui::motion::duration`] keeps them.
//! `DEVELOPER_ROW` and `DEVELOPER_BAR` belong to the developer bar of issue #322.

use crate::ui::motion::motion::Ease;
use crate::ui::motion::{curve, duration};
use crate::ui::theme::look::WeightName;

pub const GLYPH: f32 = 13.0;

pub const SYMBOL_BOX: f32 = 16.0;

/// `HISTORY_GLYPH`: the back and forward chevrons.
pub const HISTORY_GLYPH: (f32, WeightName) = (GLYPH, WeightName::Medium);

/// `TOOLBAR_MOTION`.
pub struct ToolbarMotion {
    pub dim: f32,
    pub hide: f32,
    pub show: f32,
    pub settle: f32,
}

pub const TOOLBAR_MOTION: ToolbarMotion = ToolbarMotion {
    dim: duration::BASE,
    hide: duration::BASE,
    show: duration::BASE,
    settle: 0.0,
};

/// `RELOAD_BUTTON_MOTION`.
pub struct ReloadButtonMotion {
    pub state_in: f32,
    pub state_out: f32,
    pub breathe_cycle: f32,
    pub hidden_scale: f32,
    pub breathe_scale: [f32; 2],
    pub breathe_opacity: [f32; 2],
    pub return_rotation: f32,
}

pub const RELOAD_BUTTON_MOTION: ReloadButtonMotion = ReloadButtonMotion {
    state_in: duration::BASE,
    state_out: duration::SLOW,
    breathe_cycle: 1420.0,
    hidden_scale: 0.72,
    breathe_scale: [0.96, 1.06],
    breathe_opacity: [0.86, 1.0],
    return_rotation: 28.0,
};

/// One timed step of the load fill.
pub struct Timing {
    pub duration: f32,
    pub easing: Ease,
}

/// `FIELD_LOAD.motion`.
pub struct FieldLoadMotion {
    pub show: Timing,
    pub progress: Timing,
    pub finish: Timing,
    pub hold: f32,
    pub hide: Timing,
}

/// `FIELD_LOAD`: the load fill of the address field.
pub struct FieldLoad {
    pub floor: f32,
    pub accent_apart_from_band: f64,
    pub tail: f32,
    pub front_share_of_field: f32,
    pub tail_fade: [f32; 6],
    pub tail_ceiling: f32,
    pub cap: f32,
    pub cap_fade: [f32; 10],
    pub line: f32,
    pub glow: [(f32, f32); 8],
    pub motion: FieldLoadMotion,
}

pub const FIELD_LOAD: FieldLoad = FieldLoad {
    floor: 0.1,
    accent_apart_from_band: 0.25,
    tail: 120.0,
    front_share_of_field: 0.4,
    tail_fade: [1.0, 0.55, 0.38, 0.33, 0.3, 0.0],
    tail_ceiling: 0.2,
    cap: 72.0,
    cap_fade: [1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0],
    line: 1.5,
    glow: [
        (0.0, 0.08),
        (0.07, 0.13),
        (0.45, 0.17),
        (0.65, 0.2),
        (0.78, 0.28),
        (0.87, 0.4),
        (0.94, 0.6),
        (1.0, 0.7),
    ],
    motion: FieldLoadMotion {
        show: Timing {
            duration: 200.0,
            easing: curve::ENTER,
        },
        progress: Timing {
            duration: duration::SLOW,
            easing: curve::ENTER,
        },
        finish: Timing {
            duration: 300.0,
            easing: curve::ENTER,
        },
        hold: 200.0,
        hide: Timing {
            duration: duration::SLOW,
            easing: curve::EXIT,
        },
    },
};

/// `HISTORY_BUTTON_MOTION`: the handoff of the back and forward glyphs.
pub struct HistoryButtonMotion {
    pub duration: f32,
    pub incoming_delay: f32,
    pub travel: f32,
}

pub const HISTORY_BUTTON_MOTION: HistoryButtonMotion = HistoryButtonMotion {
    duration: duration::SLOW + 50.0,
    incoming_delay: 35.0,
    travel: 4.0,
};
