// Ported from ardia apps/browser/src/components/ui/HoverFill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover fill (`HoverFill.tsx`, `useHoverFill` in `motion.ts:101-124`, `:214-232`): a
//! rounded wash that fades in over 50 ms when a control is hovered and out over 200 ms when
//! the pointer leaves. [`HoverSwap`] swaps a rest color for the hover color the same way.
//!
//! Changes from Ardia:
//! - A hook cannot keep "was it ever shown" between views, so the fill is always built, with
//!   opacity 0 until the first hover. The first build sets its opacity at once, as Rune does
//!   for every new element, so a fill built shown appears without a fade, as Ardia's
//!   `fromMount: false` fill does.
//! - Rune runs the fade: the view states `shown`, and the fill states the [`Anim`] for it.

use rune::{Anim, Color, Curve, El, el};

use super::motion::curve;
use super::source::reduce_motion;

/// `hoverFade` (`motion.ts:101`): in 50 ms, out 200 ms, on `curve.fade`.
pub mod hover_fade {
    pub const SHOW_MS: f32 = 50.0;
    pub const HIDE_MS: f32 = 200.0;
}

/// How the fill reaches `shown` (`useHoverFill`, `motion.ts:221-232`): at once when `instant`
/// or when Reduce Motion is on or unknown (`reduceMotion() !== false`), else the fade.
pub fn hover_anim(shown: bool, instant: bool) -> Anim {
    if instant || reduce_motion() != Some(false) {
        return Anim::INSTANT;
    }
    let ms = if shown {
        hover_fade::SHOW_MS
    } else {
        hover_fade::HIDE_MS
    };
    Anim::new(Curve::tween(ms / 1000.0, curve::FADE.easing()))
}

/// `HoverFill` (`HoverFill.tsx:5-9`).
#[derive(Clone, Copy, Debug)]
pub struct HoverFill {
    shown: bool,
    instant: bool,
    color: Color,
    radius: f32,
}

/// A hover fill: set [`HoverFill::shown`] from the owner's hover state.
pub fn hover_fill() -> HoverFill {
    HoverFill {
        shown: false,
        instant: false,
        color: Color::TRANSPARENT,
        radius: 0.0,
    }
}

impl HoverFill {
    pub fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }

    pub fn instant(mut self, instant: bool) -> Self {
        self.instant = instant;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn build(self) -> El {
        layer(
            self.color,
            self.radius,
            0.0,
            if self.shown { 1.0 } else { 0.0 },
            hover_anim(self.shown, self.instant),
        )
    }
}

impl From<HoverFill> for El {
    fn from(fill: HoverFill) -> El {
        fill.build()
    }
}

/// `HoverSwap` (`HoverFill.tsx:14-31`): the rest color fades out as the hover color fades in.
#[derive(Clone, Copy, Debug)]
pub struct HoverSwap {
    fill: HoverFill,
    rest: Option<Color>,
    under_border: f32,
}

/// A hover swap; `rest` is the color shown while not hovered (`None` shows nothing).
pub fn hover_swap(rest: Option<Color>) -> HoverSwap {
    HoverSwap {
        fill: hover_fill(),
        rest,
        under_border: 0.0,
    }
}

impl HoverSwap {
    pub fn shown(mut self, shown: bool) -> Self {
        self.fill = self.fill.shown(shown);
        self
    }

    pub fn instant(mut self, instant: bool) -> Self {
        self.fill = self.fill.instant(instant);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.fill = self.fill.color(color);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.fill = self.fill.radius(radius);
        self
    }

    /// `underBorder`: the layers reach this far past the frame, under its border.
    pub fn under_border(mut self, points: f32) -> Self {
        self.under_border = points;
        self
    }

    pub fn build(self) -> El {
        let HoverFill {
            shown,
            instant,
            color,
            radius,
        } = self.fill;
        let anim = hover_anim(shown, instant);
        let bleed = self.under_border;
        let mut layers = Vec::with_capacity(2);
        if let Some(rest) = self.rest {
            layers.push(layer(
                rest,
                radius,
                bleed,
                if shown { 0.0 } else { 1.0 },
                anim,
            ));
        }
        layers.push(layer(
            color,
            radius,
            bleed,
            if shown { 1.0 } else { 0.0 },
            anim,
        ));
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .children(layers)
    }
}

impl From<HoverSwap> for El {
    fn from(swap: HoverSwap) -> El {
        swap.build()
    }
}

/// One absolutely placed, click-through layer of `color`.
fn layer(color: Color, radius: f32, bleed: f32, opacity: f32, anim: Anim) -> El {
    el().pin(Some(-bleed), Some(-bleed), Some(-bleed), Some(-bleed))
        .fill(color)
        .radius(radius)
        .inert()
        .opacity(opacity)
        .opacity_motion(anim)
}

#[cfg(test)]
mod tests {
    use super::super::source::set_reduce_motion;
    use super::*;

    #[test]
    fn the_fill_fades_in_over_50_ms_and_out_over_200_ms() {
        set_reduce_motion(Some(false));
        let show = hover_anim(true, false);
        let hide = hover_anim(false, false);
        assert_eq!(show.curve, Curve::tween(0.05, curve::FADE.easing()));
        assert_eq!(hide.curve, Curve::tween(0.2, curve::FADE.easing()));
    }

    #[test]
    fn instant_or_unknown_or_reduced_motion_jumps() {
        set_reduce_motion(Some(false));
        assert_eq!(hover_anim(true, true), Anim::INSTANT);
        for reduced in [Some(true), None] {
            set_reduce_motion(reduced);
            assert_eq!(hover_anim(true, false), Anim::INSTANT, "{reduced:?}");
        }
    }
}
