// Ported from ardia apps/browser/src/components/ui/EmptyState.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `empty_state`, `progress_track` and `gradient_fill`.
//!
//! Changes from Ardia:
//! - `progress_track` takes a plain fraction. A caller that animates it rebuilds it with each value; Rune moves the fill on the layout spring.
//! - `gradient_fill` paints a Rune linear gradient: the fade mask is multiplied into the colour stops, since a gradient has one alpha channel.

use rune::{Align, Color, El, col, el};

use super::symbol::symbol;
use super::text::Role;
use super::text::Text;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::{capsule, empty_state as token, space};
use crate::ui::theme::use_theme;

/// EmptyState.tsx:7-26: a centred symbol, a title and a subtitle, lifted 80 pt from the bottom.
pub fn empty_state(symbol_name: &str, title: &str, subtitle: Option<&str>) -> El {
    let roles = &use_theme().roles;
    let mut e = col()
        .grow(1.0)
        .center()
        .gap(space::M)
        .pb(token::LIFT_BOTTOM);
    e = e.child(
        el().size(token::ICON_BOX, token::ICON_BOX)
            .center()
            .child(symbol(
                symbol_name,
                token::ICON,
                WeightName::Regular,
                roles.text_tertiary,
            )),
    );
    e = e.child(
        Text::new(title)
            .size(TypeSize::Title)
            .weight(WeightName::Medium)
            .tone(|r| r.text_secondary)
            .build(),
    );
    if let Some(subtitle) = subtitle {
        e = e.child(
            el().max_w(token::SUBTITLE_MAX_WIDTH).center().child(
                Text::new(subtitle)
                    .tone(|r| r.text_tertiary)
                    .build()
                    .align(Align::Center),
            ),
        );
    }
    e
}

/// ProgressTrack.tsx:5-28.
#[derive(Clone, Copy)]
pub struct ProgressTrack {
    value: f32,
    height: f32,
    tone: Role,
    color: Option<Color>,
    track: bool,
}

impl ProgressTrack {
    pub fn new(value: f32) -> ProgressTrack {
        ProgressTrack {
            value,
            height: 3.0,
            tone: |r| r.accent,
            color: None,
            track: true,
        }
    }
    pub fn height(mut self, height: f32) -> ProgressTrack {
        self.height = height;
        self
    }
    pub fn tone(mut self, tone: Role) -> ProgressTrack {
        self.tone = tone;
        self
    }
    /// An explicit colour wins over the tone.
    pub fn color(mut self, color: Color) -> ProgressTrack {
        self.color = Some(color);
        self
    }
    /// Draws the fill without the track behind it.
    pub fn hide_track(mut self) -> ProgressTrack {
        self.track = false;
        self
    }

    pub fn build(self) -> El {
        let roles = &use_theme().roles;
        let ends = capsule(self.height);
        let fill = el()
            .w_frac(self.value.clamp(0.0, 1.0))
            .h(self.height)
            .radius(ends)
            .fill(self.color.unwrap_or_else(|| (self.tone)(roles)));
        let track = el().h(self.height).radius(ends).clip_rounded(ends);
        (if self.track {
            track.fill(roles.progress_track)
        } else {
            track
        })
        .child(fill)
    }
}

/// GradientFill.tsx:6: a position along the gradient, 0 to 1, and an alpha.
pub type GradientStop = (f32, f32);

/// The alpha at `at` on the piecewise-linear `stops`, held flat before the first and after the last.
fn alpha_at(stops: &[GradientStop], at: f32) -> f32 {
    let Some(&(first_at, first)) = stops.first() else {
        return 1.0;
    };
    if at <= first_at {
        return first;
    }
    for pair in stops.windows(2) {
        let [(a0, v0), (a1, v1)] = [pair[0], pair[1]];
        if at <= a1 {
            return if a1 > a0 {
                v0 + (v1 - v0) * (at - a0) / (a1 - a0)
            } else {
                v1
            };
        }
    }
    stops[stops.len() - 1].1
}

/// The stops of `stops` with the `fade` mask multiplied in: every place either list names, with the product of the two alphas there.
fn baked_stops(stops: &[GradientStop], fade: Option<&[GradientStop]>) -> Vec<GradientStop> {
    let Some(fade) = fade else {
        return stops.to_vec();
    };
    let mut places: Vec<f32> = stops.iter().chain(fade).map(|&(at, _)| at).collect();
    places.sort_by(f32::total_cmp);
    places.dedup();
    places
        .into_iter()
        .map(|at| (at, alpha_at(stops, at) * alpha_at(fade, at)))
        .collect()
}

/// GradientFill.tsx:6-15: `color` top to bottom with an alpha at each stop, and an optional alpha mask with its own stops. Never takes a click.
pub fn gradient_fill(color: Color, stops: &[GradientStop], fade: Option<&[GradientStop]>) -> El {
    let colors: Vec<(f32, Color)> = baked_stops(stops, fade)
        .into_iter()
        .map(|(at, alpha)| (at, color.alpha(color.a * alpha)))
        .collect();
    el().linear_gradient(std::f32::consts::PI, colors).inert()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_mask_the_stops_are_kept() {
        assert_eq!(
            baked_stops(&[(0.0, 1.0), (1.0, 0.0)], None),
            [(0.0, 1.0), (1.0, 0.0)]
        );
    }

    #[test]
    fn the_mask_multiplies_the_stops_at_every_place_of_either() {
        let baked = baked_stops(
            &[(0.0, 1.0), (1.0, 0.0)],
            Some(&[(0.0, 0.0), (0.5, 1.0), (1.0, 1.0)]),
        );
        assert_eq!(baked, [(0.0, 0.0), (0.5, 0.5), (1.0, 0.0)]);
    }

    #[test]
    fn alpha_holds_flat_outside_the_stops() {
        assert_eq!(alpha_at(&[(0.2, 0.4), (0.6, 0.8)], 0.0), 0.4);
        assert_eq!(alpha_at(&[(0.2, 0.4), (0.6, 0.8)], 1.0), 0.8);
    }
}
