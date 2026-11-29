// Ported from ardia apps/browser/src/components/onboarding/previews/geometry.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The geometry of the mock window: the 860 × 600 design, its scale to the bounds, and the shared sidebar, tab,
//! field, toolbar and card measurements, in design points.
//!
//! Changes from Ardia:
//! - `at` places a Rune element instead of returning a style; `fill` is [`fill`], which pins all four edges.

use rune::El;

use crate::ui::theme::space;

/// The scale of a preview and its size in design points (`Geo`, geometry.ts:5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo {
    pub s: f32,
    pub w: f32,
    pub h: f32,
}

/// A rectangle in design points (`Rect`, geometry.ts:6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// `DESIGN` (geometry.ts:8): the size the mock window is drawn at before it scales.
pub const DESIGN: (f32, f32) = (860.0, 600.0);

/// `geo` (geometry.ts:10-13): the scale that fits the design in `width` × `height` points.
pub fn geo(width: f32, height: f32) -> Geo {
    let s = (width / DESIGN.0).min(height / DESIGN.1);
    Geo {
        s,
        w: width / s,
        h: height / s,
    }
}

pub const SIDEBAR_W: f32 = 190.0;

/// `ROW` (geometry.ts:16): a sidebar tab row.
pub mod row {
    pub const X: f32 = 6.0;
    pub const W: f32 = 178.0;
    pub const H: f32 = 34.0;
    pub const PITCH: f32 = 37.0;
    pub const TOP: f32 = 62.0;
    pub const TOP_WITH_FIELD: f32 = 94.0;
}

/// `FIELD` (geometry.ts:17): the sidebar address field.
pub const FIELD: Rect = Rect {
    x: 6.0,
    y: 46.0,
    w: 178.0,
    h: 34.0,
};
pub const TOOLBAR_H: f32 = 41.0;
pub const CRUMB_X: f32 = 153.0;
pub const STRIP_H: f32 = 42.0;

/// `CHIP` (geometry.ts:21): a top tab.
pub mod chip {
    pub const X: f32 = 76.0;
    pub const W: f32 = 173.0;
    pub const GAP: f32 = super::space::XS;
    pub const TOP: f32 = 5.0;
    pub const H: f32 = 32.0;
}

/// `CARD` (geometry.ts:22): the inset of the page card, `CARD_INSET` of the window layout.
pub const CARD: f32 = ria_state::shared::window_layout::CARD_INSET as f32;
pub const SIDE_CARD_X: f32 = SIDEBAR_W + CARD - row::X;

/// `LIGHTS_Y` (geometry.ts:24): the centre line of the window buttons in each layout.
pub mod lights_y {
    pub const TOOLBAR: f32 = super::CARD + 21.0;
    pub const FIELD: f32 = 24.0;
    pub const STRIP: f32 = 20.75;
}

pub const TOOLBAR_ICONS: [f32; 4] = [21.0, 56.0, 92.0, 127.0];
pub const SIDEBAR_ICONS: [f32; 3] = [98.0, 133.0, 168.0];

/// `rowY` (geometry.ts:27): the top of row `i` of a list that starts at `top`.
pub fn row_y(i: usize, top: f32) -> f32 {
    top + i as f32 * row::PITCH
}

/// `sideCard` (geometry.ts:29): the page card beside the sidebar.
pub fn side_card(g: Geo) -> Rect {
    Rect {
        x: SIDE_CARD_X,
        y: CARD,
        w: g.w - SIDE_CARD_X - CARD,
        h: g.h - 2.0 * CARD,
    }
}

/// `topCard` (geometry.ts:30): the page card under top tabs.
pub fn top_card(g: Geo) -> Rect {
    Rect {
        x: CARD,
        y: STRIP_H,
        w: g.w - 2.0 * CARD,
        h: g.h - STRIP_H - CARD,
    }
}

/// `at` (geometry.ts:32): `e` out of flow at `x, y`, `w` × `h` design points.
pub fn at(g: Geo, e: El, x: f32, y: f32, w: f32, h: f32) -> El {
    e.absolute(x * g.s, y * g.s).size(w * g.s, h * g.s)
}

/// `atRect` (geometry.ts:33).
pub fn at_rect(g: Geo, e: El, r: Rect) -> El {
    at(g, e, r.x, r.y, r.w, r.h)
}

/// `StyleSheet.hairlineWidth` on a Retina screen.
pub const HAIRLINE: f32 = 0.5;

/// `StyleSheet.absoluteFill` (geometry.ts:35): `e` stretched over its parent.
pub fn fill(e: El) -> El {
    e.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geo_fits_the_design_by_its_tighter_side() {
        let g = geo(430.0, 400.0);
        assert_eq!(g.s, 0.5);
        assert_eq!((g.w, g.h), (860.0, 800.0));
        let g = geo(860.0, 300.0);
        assert_eq!(g.s, 0.5);
        assert_eq!((g.w, g.h), (1720.0, 600.0));
    }

    #[test]
    fn cards_sit_inside_the_window_by_the_card_inset() {
        let g = geo(860.0, 600.0);
        assert_eq!(SIDE_CARD_X, 193.0);
        assert_eq!(
            side_card(g),
            Rect {
                x: 193.0,
                y: 9.0,
                w: 658.0,
                h: 582.0
            }
        );
        assert_eq!(
            top_card(g),
            Rect {
                x: 9.0,
                y: 42.0,
                w: 842.0,
                h: 549.0
            }
        );
        assert_eq!(row_y(2, row::TOP_WITH_FIELD), 168.0);
    }
}
