// Ported from ardia apps/browser/src/components/split/SplitChrome.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SplitFocusRing` (`SplitChrome.tsx:35-82`): the ring outside the active pane.
//!
//! Changes from Ardia: Ardia draws four edge views and four clipped corner arcs; Rune draws the same ring as one
//! border with a radius for each corner. The ring has no animation, as in Ardia.

use ria_state::shared::window_layout::PageFrame;
use rune::{Color, El, el};

use super::geometry::Rect;
use super::tokens::{FOCUS_RING_GAP, FOCUS_RING_WIDTH};
use crate::host::{STRIP_HEIGHT, TOOLBAR_HEIGHT};
use crate::ui::theme::use_theme;

/// The corner radii of the ring: top-left, top-right, bottom-right, bottom-left (Rune's order).
pub type Corners = [f32; 4];

/// The ring of a pane: its box in split area points, its line width and its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub rect: Rect,
    pub width: f32,
    pub corners: Corners,
}

/// `windowCorners` (`SplitChrome.tsx:71-80`): the window radius at each corner of `rect` that touches the same
/// corner of the window. `origin` is where the split area sits in a window `window` wide and high.
pub fn window_corners(rect: Rect, origin: [f32; 2], window: [f32; 2], radius: f32) -> Corners {
    if radius <= 0.0 {
        return [0.0; 4];
    }
    let touches = |a: f32, b: f32| (a - b).abs() < 0.5;
    let left = touches(origin[0] + rect.x, 0.0);
    let top = touches(origin[1] + rect.y, 0.0);
    let right = touches(origin[0] + rect.x + rect.width, window[0]);
    let bottom = touches(origin[1] + rect.y + rect.height, window[1]);
    let at = |a: bool, b: bool| if a && b { radius } else { 0.0 };
    [
        at(left, top),
        at(right, top),
        at(right, bottom),
        at(left, bottom),
    ]
}

/// The ring of the active pane `rect` (`SplitChrome.tsx:37-45`). With a card frame the ring takes half the split gap
/// and rounds at the card radius plus its outset; without one it rounds only at the window's own corners.
pub fn ring(
    rect: Rect,
    frame: &PageFrame,
    origin: [f32; 2],
    window: [f32; 2],
    window_radius: f32,
) -> Ring {
    let framed = frame.inset > 0.0;
    let room = if framed {
        frame.split_gap as f32 / 2.0
    } else {
        0.0
    };
    let width = if framed {
        FOCUS_RING_WIDTH.min(room)
    } else {
        FOCUS_RING_WIDTH
    };
    let outset = (FOCUS_RING_WIDTH + FOCUS_RING_GAP).min(room);
    let radius = frame.radius as f32;
    let corners = if framed {
        [if radius > 0.0 { radius + outset } else { 0.0 }; 4]
    } else {
        window_corners(rect, origin, window, window_radius)
    };
    Ring {
        rect: Rect::new(
            rect.x - outset,
            rect.y - outset,
            rect.width + outset * 2.0,
            rect.height + outset * 2.0,
        ),
        width,
        corners,
    }
}

/// The ring of the focused pane `rect`, titled `title`, in a split area `area` wide and high.
pub fn view(rect: Rect, frame: &PageFrame, area: [f32; 2], title: &str) -> El {
    let theme = use_theme();
    let inset = frame.inset as f32;
    let origin = [inset, STRIP_HEIGHT + TOOLBAR_HEIGHT + inset];
    let window = [area[0] + 2.0 * inset, origin[1] + area[1] + inset];
    let r = ring(rect, frame, origin, window, super::WINDOW_RADIUS as f32);
    let color: Color = theme.power_up_color.unwrap_or(theme.accent);
    el().key("split-focus-ring")
        .absolute(r.rect.x, r.rect.y)
        .size(r.rect.width, r.rect.height)
        .corners(r.corners)
        .border(r.width, color)
        .label(format!("Focused pane: {title}"))
        .inert()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_state::shared::window_layout::page_frame_of;

    #[test]
    fn a_framed_ring_sits_in_half_the_gap() {
        let frame = page_frame_of(9.0, 16.0, None);
        let r = ring(
            Rect::new(0.0, 0.0, 500.0, 600.0),
            &frame,
            [9.0, 93.0],
            [1027.0, 702.0],
            16.0,
        );
        assert_eq!(r.width, 2.0);
        assert_eq!(r.rect, Rect::new(-3.0, -3.0, 506.0, 606.0));
        assert_eq!(r.corners, [frame.radius as f32 + 3.0; 4]);
    }

    #[test]
    fn a_frameless_ring_rounds_only_at_window_corners() {
        let frame = page_frame_of(0.0, 16.0, None);
        let r = ring(
            Rect::new(0.0, 0.0, 500.0, 600.0),
            &frame,
            [0.0, 84.0],
            [1000.0, 684.0],
            16.0,
        );
        assert_eq!(r.width, 2.0);
        assert_eq!(r.rect, Rect::new(0.0, 0.0, 500.0, 600.0));
        assert_eq!(r.corners, [0.0, 0.0, 0.0, 16.0]);
    }
}
