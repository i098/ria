// Ported from ardia apps/browser/src/components/sidebar/EdgeGlow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The edge glow (`EdgeGlow.tsx`): a 36 point band on the side of the sidebar that an edge hold of a tab drag
//! holds, fading in over 180 ms and out over 150 ms on `curve.fade` (A-118).
//!
//! Changes from Ardia:
//! - `GradientFill` takes the fill stops top to bottom and the fade mask across from the held side. Rune has one
//!   gradient per element, so the band is the horizontal fade, and the vertical fill is a soft clip of its top and
//!   bottom fifth of `height`.
//! - The fade in and out is the band's own insertion and removal transition on timing springs, so the side stays
//!   drawn until the fade out ends with no state.

use rune::{El, SpringPair, Transition, el};

use crate::sidebar::drag::profiles::Edge;
use crate::sidebar::kit::tokens::{edge_glow as glow, sidebar_tokens};
use crate::ui::floating::popover::timing_spring;
use crate::ui::primitives::GradientStop;
use crate::ui::theme::Theme;

/// `fadeFrom` (`EdgeGlow.tsx:9`): the fade stops from the held side across the band.
pub fn fade_from(side: Edge) -> Vec<GradientStop> {
    let stops = glow::FADE.iter().map(|&[at, alpha]| (at, alpha));
    match side {
        Edge::Left => stops.collect(),
        Edge::Right => stops.rev().map(|(at, alpha)| (1.0 - at, alpha)).collect(),
    }
}

/// `EdgeGlow` (`EdgeGlow.tsx:11-31`): the glow of `held` over a sidebar `height` points high, or nothing.
pub fn edge_glow(theme: &Theme, held: Option<Edge>, height: f32) -> Option<El> {
    let side = held?;
    let color = sidebar_tokens(theme.dark, theme.high_contrast_text).edge_glow;
    let colors: Vec<(f32, rune::Color)> = fade_from(side)
        .into_iter()
        .map(|(at, alpha)| (at, color.alpha(color.a * alpha)))
        .collect();
    let (left, right) = match side {
        Edge::Left => (Some(0.0), None),
        Edge::Right => (None, Some(0.0)),
    };
    // The vertical fill (`EDGE_GLOW.fill`): 0 at the ends, full from 20% to 80%.
    let ramp = height * glow::FILL[1][0];
    Some(
        el().key(format!("sidebar-edge-glow-{side:?}"))
            .pin(left, Some(0.0), right, Some(0.0))
            .w(glow::WIDTH)
            .linear_gradient(std::f32::consts::FRAC_PI_2, colors)
            .clip_fade_linear(0.0, ramp, 0.0, ramp)
            .inert()
            .transition(Transition::asymmetric(
                Transition::opacity().springs(SpringPair::new(
                    timing_spring(glow::IN_MS),
                    timing_spring(glow::IN_MS),
                )),
                Transition::opacity().springs(SpringPair::new(
                    timing_spring(glow::OUT_MS),
                    timing_spring(glow::OUT_MS),
                )),
            )),
    )
}
