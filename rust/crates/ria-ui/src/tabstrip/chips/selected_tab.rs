// Ported from ardia apps/browser/src/components/tabstrip/SelectedTab.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SelectedTab` (`SelectedTab.tsx:14-89`): the card of the selected chip. On the strip it rises from the tab top
//! to the bottom of the row with rounded top corners and a flare on each side that curves into the row bottom; its
//! fills stack the opaque window tint (while it drags), the card and the site band, each with its own flare pair;
//! a half-point rim over the card fades from the top down. On a floating strip it is a rounded card with a hairline
//! border and no flares.
//!
//! Changes from Ardia:
//! - `Surface`'s `borderColors` run is Rune's [`rune::El::border_gradient`] from the first stop of the rim to its
//!   last. The band eases as a colour of the layer (A-051) rather than an `Animated` fill.

use rune::{Color, El, el};

use super::tokens::{
    CHIP_HAIRLINE, FLARE, ITEM_HEIGHT, ITEM_TOP, RIM_HEIGHT, RIM_WIDTH, TAB_TOP, TOP_STRIP_HEIGHT,
    band_spring, tab_radius,
};
use crate::ui::theme::{Theme, ink, with_alpha};

/// The rim and floating border colours of the strip (`STRIP_COLORS`, `tokens.ts:37-45`, `:86-97`).
pub struct StripColors {
    pub floating_tab_border: Color,
    pub selected_rim: [Color; 2],
}

pub fn strip_colors(dark: bool) -> StripColors {
    let white = |a: f32| with_alpha(ink::WHITE, a);
    if dark {
        StripColors {
            floating_tab_border: white(0.15),
            selected_rim: [white(f32::from(0x3B_u8) / 255.0), white(0.0)],
        }
    } else {
        StripColors {
            floating_tab_border: with_alpha(ink::BLACK, 0.08),
            selected_rim: [white(f32::from(0xFA_u8) / 255.0), white(0.0)],
        }
    }
}

/// `Flare`: a quarter ring of width `FLARE` whose inside curves from the card side into the row bottom.
fn flare(x: f32, left: bool, color: Color) -> El {
    let outer = FLARE * 2.0;
    el().absolute(x, TOP_STRIP_HEIGHT - FLARE)
        .size(FLARE, FLARE)
        .clip_rounded(0.0)
        .child(
            el().absolute(if left { -outer } else { FLARE - outer }, -outer)
                .size(outer * 2.0, outer * 2.0)
                .radius(outer)
                .border(FLARE, color)
                .motion(band_spring()),
        )
}

/// `SelectedTab`: the card of a chip `width` wide. `band` is the eased site colour; `opaque` puts the window tint
/// under the card while the chip drags.
pub fn selected_tab(
    theme: &Theme,
    width: f32,
    band: Option<Color>,
    opaque: bool,
    floating: bool,
) -> El {
    let r = tab_radius();
    if floating {
        let card = || {
            el().absolute(0.0, ITEM_TOP)
                .size(width, ITEM_HEIGHT)
                .radius(r)
        };
        let mut layer = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
        if opaque {
            layer = layer.child(card().fill(theme.window_tint[0]));
        }
        return layer.child(
            card()
                .fill(theme.card)
                .border(CHIP_HAIRLINE, strip_colors(theme.dark).floating_tab_border),
        );
    }
    let body = width - 1.0;
    let fills = opaque
        .then_some(theme.window_tint[0])
        .into_iter()
        .chain([theme.card])
        .chain(band);
    let [rim_top, rim_bottom] = strip_colors(theme.dark).selected_rim;
    el().absolute(0.0, 0.0)
        .size(width, TOP_STRIP_HEIGHT)
        .inert()
        .children(fills.flat_map(|fill| {
            [
                el().absolute(0.5, TAB_TOP)
                    .size(body, TOP_STRIP_HEIGHT - TAB_TOP)
                    .corners([r, r, 0.0, 0.0])
                    .fill(fill)
                    .motion(band_spring()),
                flare(0.5 - FLARE, true, fill),
                flare(body + 0.5, false, fill),
            ]
        }))
        .child(
            el().absolute(0.0, TAB_TOP - 0.5)
                .size(width, RIM_HEIGHT * 2.0)
                .child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .radius(r + 0.5)
                        .border_gradient(RIM_WIDTH, rim_top, rim_bottom),
                ),
        )
}
