// Ported from ardia apps/browser/src/components/downloads/downloadsPlacement.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Where the downloads panel goes: under or over the visible downloads button, its arrow at the button's
//! centre, or a fallback place when no button measures.
//!
//! Changes from Ardia:
//! - A rectangle is Rune's `[x, y, width, height]`; a size is `[width, height]`.
//! - `useDownloadsPlacement.ts` (the measure and the 120 ms deadline) is [`place`]: Rune reads the button's
//!   window rectangle by its key and runs the view again when it moves, so a stale measurement cannot land.

use std::time::Duration;

use crate::ui::theme::space;

use super::tokens::list;

pub const WIDTH: f32 = 300.0;
pub const MARGIN: f32 = space::M;
pub const ARROW_WIDTH: f32 = 20.0;
pub const ARROW_HEIGHT: f32 = 9.0;
pub const ARROW_GAP: f32 = 1.0;

const FALLBACK_TOP: f32 = 44.0;
const FALLBACK_SIDEBAR_LEFT: f32 = 10.0;

/// `DownloadsFallback`: the chrome the panel falls back to when no button measures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fallback {
    pub top_strip: bool,
    pub footer: bool,
    pub footer_bottom: f32,
    pub sidebar_right: bool,
}

/// The edge of the panel that the arrow sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Top,
    Bottom,
    None,
}

/// `DownloadsPlacement`: `top` for a panel that opens down, `bottom` for one that opens up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub width: f32,
    pub left: f32,
    pub top: Option<f32>,
    pub bottom: Option<f32>,
    pub arrow: Arrow,
    pub arrow_x: f32,
    pub room: f32,
}

impl Placement {
    pub fn upward(&self) -> bool {
        self.bottom.is_some()
    }
}

/// `anchorInside`: a measured, non-empty rectangle that lies inside the viewport.
pub fn anchor_inside(viewport: [f32; 2], anchor: Option<[f32; 4]>) -> Option<[f32; 4]> {
    let a = anchor?;
    let inside = a[2] > 0.0
        && a[3] > 0.0
        && a[0] >= 0.0
        && a[1] >= 0.0
        && a[0] + a[2] <= viewport[0]
        && a[1] + a[3] <= viewport[1];
    inside.then_some(a)
}

/// `downloadsPlacement`.
pub fn placement(viewport: [f32; 2], anchor: Option<[f32; 4]>, fallback: Fallback) -> Placement {
    let width = WIDTH.min(viewport[0] - MARGIN * 2.0).max(0.0);
    let Some(a) = anchor_inside(viewport, anchor) else {
        let left = if fallback.top_strip {
            MARGIN.max(viewport[0] - MARGIN - width)
        } else if fallback.sidebar_right {
            MARGIN.max(viewport[0] - FALLBACK_SIDEBAR_LEFT - width)
        } else {
            FALLBACK_SIDEBAR_LEFT
        };
        let base = Placement {
            width,
            left,
            top: None,
            bottom: None,
            arrow: Arrow::None,
            arrow_x: width / 2.0,
            room: 0.0,
        };
        return if fallback.footer {
            Placement {
                bottom: Some(fallback.footer_bottom),
                room: viewport[1] - fallback.footer_bottom - MARGIN,
                ..base
            }
        } else {
            Placement {
                top: Some(FALLBACK_TOP),
                room: viewport[1] - FALLBACK_TOP - MARGIN,
                ..base
            }
        };
    };
    let centre = a[0] + a[2] / 2.0;
    let left = MARGIN.max((centre - width / 2.0).min(viewport[0] - MARGIN - width));
    let arrow_x = centre - left;
    if a[1] + a[3] / 2.0 > viewport[1] / 2.0 {
        return Placement {
            width,
            left,
            top: None,
            bottom: Some(viewport[1] - a[1] + ARROW_GAP),
            arrow: Arrow::Bottom,
            arrow_x,
            room: a[1] - ARROW_GAP - ARROW_HEIGHT - MARGIN,
        };
    }
    let top = a[1] + a[3] + ARROW_GAP;
    Placement {
        width,
        left,
        top: Some(top),
        bottom: None,
        arrow: Arrow::Top,
        arrow_x,
        room: viewport[1] - top - ARROW_HEIGHT - MARGIN,
    }
}

/// `useDownloadsPlacement`: the place of a panel open for `open_for`. A visible button places it at once; with
/// none, the panel waits [`list::PLACE_DEADLINE_MS`] for one and then takes the fallback. `None` draws nothing
/// yet.
pub fn place(
    viewport: [f32; 2],
    button: Option<[f32; 4]>,
    fallback: Fallback,
    open_for: Duration,
) -> Option<Placement> {
    if anchor_inside(viewport, button).is_some()
        || open_for >= Duration::from_millis(list::PLACE_DEADLINE_MS)
    {
        Some(placement(viewport, button, fallback))
    } else {
        None
    }
}

/// The height the list may take: the room left by the chrome, at least one row and at most eight.
pub fn list_max(placed: Option<&Placement>) -> f32 {
    let cap = list::VISIBLE_ROWS * list::ROW;
    placed.map_or(cap, |p| list::ROW.max(cap.min(p.room - list::CHROME)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: [f32; 2] = [1000.0, 700.0];

    #[test]
    fn upper_anchor_opens_down_with_the_arrow_at_its_centre() {
        let p = placement(VIEW, Some([950.0, 5.0, 34.0, 34.0]), Fallback::default());
        assert_eq!(p.arrow, Arrow::Top);
        assert_eq!(p.top, Some(40.0));
        assert_eq!(p.left, 1000.0 - MARGIN - WIDTH);
        assert_eq!(p.arrow_x, 967.0 - p.left);
    }

    #[test]
    fn lower_anchor_opens_up() {
        let p = placement(VIEW, Some([10.0, 660.0, 34.0, 34.0]), Fallback::default());
        assert_eq!(p.arrow, Arrow::Bottom);
        assert_eq!(p.bottom, Some(41.0));
        assert_eq!(p.left, MARGIN);
        assert_eq!(p.room, 660.0 - ARROW_GAP - ARROW_HEIGHT - MARGIN);
    }

    #[test]
    fn narrow_viewport_clamps_the_width() {
        let p = placement(
            [200.0, 700.0],
            Some([10.0, 5.0, 34.0, 34.0]),
            Fallback::default(),
        );
        assert_eq!(p.width, 200.0 - MARGIN * 2.0);
        assert_eq!(p.left, MARGIN);
    }

    #[test]
    fn hidden_or_outside_anchor_takes_the_fallback() {
        assert_eq!(anchor_inside(VIEW, Some([0.0, 0.0, 0.0, 34.0])), None);
        assert_eq!(anchor_inside(VIEW, Some([990.0, 0.0, 34.0, 34.0])), None);
        let strip = Fallback {
            top_strip: true,
            ..Fallback::default()
        };
        let p = placement(VIEW, None, strip);
        assert_eq!(
            (p.arrow, p.top, p.left),
            (Arrow::None, Some(44.0), 1000.0 - MARGIN - WIDTH)
        );
        let footer = Fallback {
            footer: true,
            footer_bottom: 43.0,
            ..Fallback::default()
        };
        let p = placement(VIEW, None, footer);
        assert_eq!((p.bottom, p.left), (Some(43.0), 10.0));
        let right = Fallback {
            sidebar_right: true,
            ..Fallback::default()
        };
        assert_eq!(placement(VIEW, None, right).left, 1000.0 - 10.0 - WIDTH);
    }

    #[test]
    fn place_waits_for_the_deadline_only_without_a_button() {
        let f = Fallback::default();
        assert!(place(VIEW, None, f, Duration::from_millis(10)).is_none());
        assert!(place(VIEW, None, f, Duration::from_millis(120)).is_some());
        assert!(place(VIEW, Some([10.0, 5.0, 34.0, 34.0]), f, Duration::ZERO).is_some());
    }

    #[test]
    fn list_fits_between_one_and_eight_rows() {
        assert_eq!(list_max(None), 320.0);
        let tight = placement(
            [1000.0, 120.0],
            Some([10.0, 5.0, 34.0, 34.0]),
            Fallback::default(),
        );
        assert_eq!(list_max(Some(&tight)), list::ROW);
    }
}
