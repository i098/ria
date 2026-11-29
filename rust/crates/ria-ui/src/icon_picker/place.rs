// Ported from ardia apps/browser/src/components/iconPicker/IconPickerPanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Where the picker panel goes in the window (`IconPickerPanel.tsx:135-151`): `nearAnchor`, `clampLeft` and
//! `clampTop`. The callers of other issues (the sidebar picker, the profile picker) place their panels with them.

use super::source::AnchorRect;
use super::tokens::{ANCHOR_GAP, WIDTH, WINDOW_MARGIN};

/// `Room`: the size of the window layer the panel draws in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub width: f32,
    pub height: f32,
}

/// `PickerPlace`: the top left corner of the panel, and whether it opens upward from its anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub top: f32,
    pub left: f32,
    pub upward: bool,
}

/// `nearAnchor` (`IconPickerPanel.tsx:135-145`): below the anchor with a gap, or above it when the panel would
/// pass the bottom margin and fits above; centred on the anchor and kept inside the side margins. With no anchor,
/// the panel goes to the top centre of the window.
pub fn near_anchor(anchor: Option<AnchorRect>, height: f32, room: Room) -> Place {
    let anchor = anchor.unwrap_or(AnchorRect {
        x: room.width / 2.0,
        y: WINDOW_MARGIN,
        width: 0.0,
        height: 0.0,
    });
    let below = anchor.y + anchor.height + ANCHOR_GAP;
    let above = anchor.y - ANCHOR_GAP - height;
    let upward = below + height > room.height - WINDOW_MARGIN && above >= WINDOW_MARGIN;
    let top = if upward {
        above
    } else {
        WINDOW_MARGIN.max(below.min(room.height - WINDOW_MARGIN - height))
    };
    Place {
        top,
        left: clamp_left(anchor.x + anchor.width / 2.0 - WIDTH / 2.0, room),
        upward,
    }
}

/// `clampLeft` (`IconPickerPanel.tsx:147-148`).
pub fn clamp_left(left: f32, room: Room) -> f32 {
    WINDOW_MARGIN.max(left.min(room.width - WINDOW_MARGIN - WIDTH))
}

/// `clampTop` (`IconPickerPanel.tsx:150-151`).
pub fn clamp_top(top: f32, height: f32, room: Room) -> f32 {
    WINDOW_MARGIN.max(top.min(room.height - WINDOW_MARGIN - height))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Room = Room {
        width: 1000.0,
        height: 600.0,
    };

    fn at(x: f32, y: f32) -> Option<AnchorRect> {
        Some(AnchorRect {
            x,
            y,
            width: 20.0,
            height: 20.0,
        })
    }

    #[test]
    fn no_anchor_places_the_panel_at_the_top_centre() {
        let place = near_anchor(None, 300.0, ROOM);
        assert_eq!(place.top, WINDOW_MARGIN + ANCHOR_GAP);
        assert_eq!(place.left, 500.0 - WIDTH / 2.0);
        assert!(!place.upward);
    }

    #[test]
    fn the_panel_flips_above_only_when_it_fits_there() {
        // Room below: under the anchor, centred on it.
        let below = near_anchor(at(100.0, 100.0), 300.0, ROOM);
        assert_eq!((below.top, below.upward), (126.0, false));
        assert_eq!(below.left, 110.0 - WIDTH / 2.0);
        // No room below, room above: it opens upward.
        let above = near_anchor(at(100.0, 500.0), 300.0, ROOM);
        assert_eq!((above.top, above.upward), (194.0, true));
        // No room either way: it stays below, pushed up to the bottom margin.
        let squeezed = near_anchor(at(100.0, 200.0), 500.0, ROOM);
        assert_eq!((squeezed.top, squeezed.upward), (92.0, false));
    }

    #[test]
    fn the_panel_keeps_the_side_margins() {
        assert_eq!(near_anchor(at(0.0, 100.0), 300.0, ROOM).left, WINDOW_MARGIN);
        assert_eq!(
            near_anchor(at(990.0, 100.0), 300.0, ROOM).left,
            1000.0 - WINDOW_MARGIN - WIDTH
        );
        assert_eq!(clamp_top(-50.0, 300.0, ROOM), WINDOW_MARGIN);
        assert_eq!(clamp_top(400.0, 300.0, ROOM), 292.0);
    }
}
