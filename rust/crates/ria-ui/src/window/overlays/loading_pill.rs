// Ported from ardia apps/browser/src/components/window/LoadingPill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The loading pill (`LoadingPill.tsx:14-95`; ANIMATIONS.md A-064, A-065, A-066): a small capsule at the top of
//! the page while a load lasts. A bar grows across its track, wipes out to the right, rests, and repeats. When the
//! load ends the pill fades and shrinks to `leave_scale`, then unmounts.
//!
//! Changes from Ardia:
//! - The sweep is one Rune slide loop (`rune::LoopSpec::slide`) whose curve holds the three legs of Ardia's
//!   `Animated.sequence` (grow, wipe, rest), so the renderer moves the bar and no view re-runs per frame. Reduce
//!   Motion holds a slide at its midpoint, the full bar, which is where Ardia's single grow step ends.
//! - Mount and unmount are a Rune `Transition` on the keyed pill: it shows on the opacity and leaves on opacity and
//!   scale, with springs of the show and hide durations in place of the timed curves.
//! - `notePageOverlay` telemetry is not ported: Ria has no usage telemetry.

use std::sync::LazyLock;

use rune::{Easing, El, LoopSpec, Spring, SpringPair, Transition, col, el};

use crate::ui::motion::motion::{Ease, LoopLeg, curve, duration, legs_easing};
use crate::ui::theme::tokens::{capsule, hairline};
use crate::ui::theme::use_theme;

use super::hud::{Shape, hud_plate};

/// `LOADING_PILL` (`window/tokens.ts:62-75`).
pub mod geometry {
    pub const WIDTH: f32 = 140.0;
    pub const HEIGHT: f32 = 10.0;
    pub const TOP: f32 = 4.0;
    pub const LEAVE_SCALE: f32 = 0.55;
    pub const LONG_SHOW_MS: f32 = 10_000.0;
    pub const TRACK_WIDTH: f32 = 128.0;
    pub const TRACK_HEIGHT: f32 = 3.0;
    pub const TRACK_OPACITY: f32 = 0.4;
    pub const FILL_OPACITY: f32 = 0.8;
    /// `motion.sweep.duration` and `motion.rest`, in ms.
    pub const SWEEP_MS: f32 = 330.0;
    pub const REST_MS: f32 = 330.0;
}

use geometry::*;

/// One pass of the sweep, in halves of the slide from `-width` to `+width`: grow to 0.5 (the bar fills the
/// track), wipe to 1 (the bar leaves at the right), then rest (`LoadingPill.tsx:33-35`).
const SWEEP_LEGS: [LoopLeg; 3] = [
    LoopLeg {
        to: 0.5,
        ms: SWEEP_MS,
        easing: curve::MOVE,
    },
    LoopLeg {
        to: 1.0,
        ms: SWEEP_MS,
        easing: curve::MOVE,
    },
    LoopLeg {
        to: 1.0,
        ms: REST_MS,
        easing: Ease::Linear,
    },
];

const STEPS: usize = 96;

static SWEEP: LazyLock<[[f32; 2]; STEPS + 1]> = LazyLock::new(|| {
    let (_, at) = legs_easing(&SWEEP_LEGS);
    std::array::from_fn(|i| {
        let x = i as f32 / STEPS as f32;
        [x, at(x)]
    })
});

/// The loop of the bar: one pass every `2 * SWEEP_MS + REST_MS`.
fn sweep() -> LoopSpec {
    let period = f64::from(2.0 * SWEEP_MS + REST_MS) / 1000.0;
    LoopSpec::slide(period, [-1.0, 0.0], [1.0, 0.0]).easing(Easing::Piecewise(&*SWEEP))
}

/// Shows on `motion.show`, leaves on `motion.hide` with the scale (`LoadingPill.tsx:42`, `:48-51`).
fn presence() -> Transition {
    let springs = SpringPair::new(
        Spring::new(duration::BASE / 1000.0, 0.0),
        Spring::new(duration::SLOW / 1000.0, 0.0),
    );
    Transition::asymmetric(
        Transition::opacity(),
        Transition::opacity().combined(Transition::scale(LEAVE_SCALE).allow_small_scale()),
    )
    .springs(springs)
}

/// The pill row at `TOP`, full width, that takes no pointer events. It holds the pill while `loading`; when the
/// load ends the pill leaves on its transition and the row stays empty.
pub fn loading_pill(loading: bool) -> El {
    let row = col().absolute(0.0, TOP).w_full().items_center().inert();
    if !loading {
        return row;
    }
    let roles = use_theme().roles;
    let ends = capsule(TRACK_HEIGHT);
    let track = el()
        .size(TRACK_WIDTH, TRACK_HEIGHT)
        .radius(ends)
        .fill(roles.progress_track)
        .layer_opacity(TRACK_OPACITY);
    let bar = el()
        .size(TRACK_WIDTH, TRACK_HEIGHT)
        .fill(roles.text_primary)
        .layer_opacity(FILL_OPACITY)
        .looping(sweep());
    let fill = el()
        .absolute(0.0, 0.0)
        .size(TRACK_WIDTH, TRACK_HEIGHT)
        .clip_rounded(ends)
        .child(bar);
    let body = el()
        .size(
            WIDTH + 2.0 * hairline::PANEL,
            HEIGHT + 2.0 * hairline::PANEL,
        )
        .center()
        .child(
            el().size(TRACK_WIDTH, TRACK_HEIGHT)
                .child(track)
                .child(fill),
        );
    let plate = hud_plate(Shape::Capsule, HEIGHT, body)
        .key("loading-pill")
        .role("progressbar")
        .label("Loading page")
        .transition(presence());
    row.child(plate)
}
