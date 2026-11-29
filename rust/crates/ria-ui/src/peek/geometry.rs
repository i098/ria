// Ported from ardia apps/browser/src/components/peek/peekGeometry.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `peekGeometry`: the rectangles of the Peek stage (the page, the card, the page at rest in the card, the source
//! of the link) and its radii.
//!
//! Changes from Ardia:
//! - `PeekStageGeometry` of `components/ui` lives here: Ria has no native Peek stage.
//! - The math is in `f64`, as Ardia's JS numbers are.

/// `PeekRect`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PeekRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `sideRoom`: the room the side buttons keep on each side of the card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SideRoom {
    pub left: f64,
    pub right: f64,
}

/// `PeekLayoutInput`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeekLayoutInput {
    pub width: f64,
    pub height: f64,
    pub page_top: f64,
    pub bar: f64,
    pub inset: f64,
    pub rest_radius: f64,
    pub pane_radius: f64,
    pub from: Option<[f64; 2]>,
    pub fullscreen: bool,
    /// `pageAtTabSize`: the page keeps the size of the tab and the card fits it at one scale.
    pub page_at_tab_size: bool,
    pub side_room: SideRoom,
}

/// `PeekStageGeometry`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeekStageGeometry {
    pub width: f64,
    pub height: f64,
    pub page: PeekRect,
    pub rest: PeekRect,
    pub card: PeekRect,
    pub source: PeekRect,
    pub rest_radius: f64,
    pub tab_top_radius: f64,
    pub tab_bottom_radius: f64,
    pub fullscreen: bool,
}

const INSET_FRACTION: f64 = 0.055;
const MIN_INSET: f64 = 16.0;
const SOURCE_WIDTH: f64 = 28.0;
const SOURCE_HEIGHT: f64 = 18.0;

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(lo.max(hi))
}

/// `peekGeometry`.
pub fn peek_geometry(o: &PeekLayoutInput) -> PeekStageGeometry {
    let page = if o.fullscreen {
        PeekRect {
            x: 0.0,
            y: 0.0,
            width: o.width,
            height: o.height,
        }
    } else {
        PeekRect {
            x: 0.0,
            y: o.page_top,
            width: o.width,
            height: (o.height - o.page_top).max(1.0),
        }
    };
    let ix = MIN_INSET.max((o.width * INSET_FRACTION).round());
    let iy = MIN_INSET.max((o.height * INSET_FRACTION).round());
    let left = ix.max(o.side_room.left);
    let right = ix.max(o.side_room.right);
    let room_width = (o.width - left - right - 2.0 * o.inset).max(1.0);
    let room_height = (o.height - 2.0 * iy - o.bar - o.inset).max(1.0);
    let k = (room_width / page.width)
        .min(room_height / page.height)
        .min(1.0)
        .max(0.05);
    let (rest_width, rest_height) = (page.width * k, page.height * k);
    let card_width = rest_width + 2.0 * o.inset;
    let card_height = rest_height + o.bar + o.inset;
    let fitted = o.page_at_tab_size;
    let card = if fitted {
        PeekRect {
            x: left + (o.width - left - right - card_width) / 2.0,
            y: (o.height - card_height) / 2.0,
            width: card_width,
            height: card_height,
        }
    } else {
        PeekRect {
            x: left,
            y: iy,
            width: (o.width - left - right).max(1.0),
            height: (o.height - 2.0 * iy).max(1.0),
        }
    };
    let rest = if fitted {
        PeekRect {
            x: card.x + o.inset,
            y: card.y + o.bar,
            width: rest_width,
            height: rest_height,
        }
    } else {
        PeekRect {
            x: card.x + o.inset,
            y: card.y + o.bar,
            width: (card.width - 2.0 * o.inset).max(1.0),
            height: (card.height - o.bar - o.inset).max(1.0),
        }
    };
    let [at_x, at_y] = o
        .from
        .unwrap_or([card.x + card.width / 2.0, card.y + card.height / 2.0]);
    let source = PeekRect {
        x: clamp(at_x - SOURCE_WIDTH / 2.0, 0.0, o.width - SOURCE_WIDTH),
        y: clamp(at_y - SOURCE_HEIGHT / 2.0, 0.0, o.height - SOURCE_HEIGHT),
        width: SOURCE_WIDTH,
        height: SOURCE_HEIGHT,
    };
    PeekStageGeometry {
        width: o.width,
        height: o.height,
        page: if fitted || o.fullscreen { page } else { rest },
        rest,
        card,
        source,
        rest_radius: o.rest_radius,
        tab_top_radius: if o.fullscreen || o.page_top > 0.0 {
            0.0
        } else {
            o.pane_radius
        },
        tab_bottom_radius: if o.fullscreen { 0.0 } else { o.pane_radius },
        fullscreen: o.fullscreen,
    }
}

/// `peekRestScale`: the scale of the page at rest in the card.
pub fn peek_rest_scale(g: &PeekStageGeometry) -> f64 {
    g.rest.width / g.page.width
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> PeekLayoutInput {
        PeekLayoutInput {
            width: 1200.0,
            height: 800.0,
            page_top: 44.0,
            bar: 38.0,
            inset: 6.0,
            rest_radius: 10.0,
            pane_radius: 10.0,
            from: Some([300.0, 200.0]),
            fullscreen: false,
            page_at_tab_size: true,
            side_room: SideRoom::default(),
        }
    }

    #[test]
    fn a_fitted_card_keeps_the_tab_size_page_at_one_scale_and_centres_between_the_side_buttons() {
        let g = peek_geometry(&PeekLayoutInput {
            side_room: SideRoom {
                left: 100.0,
                right: 0.0,
            },
            ..input()
        });
        assert_eq!(
            g.page,
            PeekRect {
                x: 0.0,
                y: 44.0,
                width: 1200.0,
                height: 756.0
            }
        );
        assert!((g.rest.width / g.page.width - g.rest.height / g.page.height).abs() < 1e-9);
        assert!(g.card.x >= 100.0);
        assert!((g.card.x - 100.0 - (1200.0 - 66.0 - (g.card.x + g.card.width))).abs() < 1e-9);
        assert_eq!(g.rest.x, g.card.x + 6.0);
        assert_eq!(g.rest.y, g.card.y + 38.0);
        assert_eq!(g.tab_top_radius, 0.0, "the page starts under the toolbar");
        assert_eq!(g.tab_bottom_radius, 10.0);
        assert_eq!(
            g.source,
            PeekRect {
                x: 286.0,
                y: 191.0,
                width: 28.0,
                height: 18.0
            }
        );
    }

    #[test]
    fn an_unfitted_card_fills_the_room_and_full_screen_shows_the_page_over_the_stage() {
        let g = peek_geometry(&PeekLayoutInput {
            page_at_tab_size: false,
            ..input()
        });
        let card = PeekRect {
            x: 66.0,
            y: 44.0,
            width: 1068.0,
            height: 712.0,
        };
        let rest = PeekRect {
            x: 72.0,
            y: 82.0,
            width: 1056.0,
            height: 668.0,
        };
        assert_eq!((g.card, g.rest, g.page), (card, rest, rest));

        for page_at_tab_size in [true, false] {
            let g = peek_geometry(&PeekLayoutInput {
                fullscreen: true,
                page_at_tab_size,
                ..input()
            });
            assert_eq!(
                g.page,
                PeekRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1200.0,
                    height: 800.0
                }
            );
            assert_eq!((g.tab_top_radius, g.tab_bottom_radius), (0.0, 0.0));
        }
    }
}
