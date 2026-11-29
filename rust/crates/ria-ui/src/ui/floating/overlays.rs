// Ported from ardia apps/browser/src/components/ui/HoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports TooltipAbove.tsx.

//! The small overlays: the hover card and the tooltip drawn above a point (A-024).
//!
//! Changes from Ardia:
//! - The tooltip's 500 ms delay is Rune's `enter_delay`, and its 100 ms fade a spring of that duration, so the
//!   owner builds it while it is active and keeps no timer. An entrance nobody sees lands at once, so a tooltip
//!   active on a window's first frame shows without the delay.
//! - The hover card returns its panel; the caller adds its children, as a `Panel`'s style does.

use rune::{El, Spring, SpringPair, Transition, el};

use super::panel::{Panel, shadow_of};
use super::popover::timing_spring;
use crate::ui::motion::duration;
use crate::ui::primitives::Text;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, hairline, radius, shadow, surface_theme, tooltip, use_theme,
};

/// `HoverCard` (`HoverCard.tsx:6-12`): a panel `width` points wide with the card shadow and an optional
/// padding.
pub fn hover_card(width: f32, pad: Option<f32>) -> El {
    let card = Panel::new(radius(RadiusName::Panel))
        .shadow(shadow::CARD)
        .build()
        .w(width);
    match pad {
        Some(points) => card.padding(points),
        None => card,
    }
}

/// `SHOW_DELAY_MS` (`TooltipAbove.tsx:8`).
pub const SHOW_DELAY_MS: f32 = 500.0;
/// The width of the room the tooltip is centred in (`TooltipAbove.tsx:11`).
pub const SPAN: f32 = 280.0;
const RING: f32 = hairline::RING;

/// The tooltip's entrance: after the delay, a fade over `duration.fast`; it goes at once.
pub fn tooltip_transition() -> Transition {
    Transition::opacity().springs(SpringPair::new(timing_spring(duration::FAST), Spring::NONE))
}

/// `TooltipAbove` (`TooltipAbove.tsx:26-67`): one line of `text` in a ringed tooltip, centred on `center_x` and
/// standing on `bottom` points above the bottom of the layer. Build it while the pointer rests on its owner
/// (`active`); it shows after the delay, draws nothing for an empty text, and never takes input.
pub fn tooltip_above(
    key: &str,
    text: &str,
    active: bool,
    center_x: f32,
    bottom: f32,
) -> Option<El> {
    if !active || text.is_empty() {
        return None;
    }
    let theme = surface_theme(&use_theme());
    let r = radius(RadiusName::Control);
    let inner = el()
        .fill(theme.tooltip_fill)
        .radius(r)
        .border(1.0, theme.panel_border)
        .px(tooltip::PAD_X)
        .py(tooltip::PAD_Y)
        .child(
            Text::new(text)
                .size(TypeSize::Small)
                .weight(WeightName::Medium)
                .color(theme.tooltip_text)
                .lines(1)
                .build(),
        );
    let ring = el()
        .radius(r + RING)
        .border(RING, theme.tooltip_ring)
        .box_shadow(shadow_of(&shadow::TOOLTIP, &theme))
        .padding(RING)
        .child(inner);
    Some(
        rune::row()
            .key(key)
            .pin(Some(center_x - SPAN / 2.0), None, None, Some(bottom - RING))
            .w(SPAN)
            .justify_center()
            .child(ring)
            .inert()
            .enter_delay(SHOW_DELAY_MS / 1000.0)
            .transition(tooltip_transition()),
    )
}
