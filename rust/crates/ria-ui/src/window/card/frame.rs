// Ported from ardia apps/browser/src/components/window/cardFrame.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The card frame: the page frame of an inset (corners, radius, split gap and peek) and the gap to a docked sidebar.
//!
//! Changes from Ardia:
//! - The window radius is the shortcut constant of the split view ([`WINDOW_RADIUS`]), and the drawn radius follows
//!   it (`drawnWindowCornerRadius` is `None`), until a platform slice reads `Windows.windowCornerRadius`.
//! - `useCardFrame` is the caller's `card_frame_of(store.page_frame_inset(), store.interface_scale())`.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::shared::window_layout::{PageFrame, page_frame_of};

use crate::split_view::WINDOW_RADIUS;
use crate::ui::theme::{PerLook, layout};

/// `CardFrame` (`cardFrame.ts:7`): the page frame and the gap between the card and a docked sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardFrame {
    pub page: PageFrame,
    pub dock_gap: f64,
}

/// `sidebarCardGap` (`dockMotion.ts:36`).
pub fn sidebar_card_gap(inset: f64) -> f64 {
    (inset - f64::from(layout::SIDEBAR_INSET)).max(0.0)
}

type Frames = RefCell<HashMap<String, CardFrame>>;

fn frames() -> Frames {
    RefCell::new(HashMap::new())
}

thread_local! {
    /// `framesOfLook` (`cardFrame.ts:9`): a look change drops every frame.
    static FRAMES_OF_LOOK: PerLook<Frames> = PerLook::new(frames);
}

/// `cardFrameOf` (`cardFrame.ts:11-17`): the frame of `inset` at interface scale `scale`, cached by `inset@scale`.
pub fn card_frame_of(inset: f64, scale: f64) -> CardFrame {
    let key = format!("{inset}@{scale}");
    FRAMES_OF_LOOK.with(|per_look| {
        let frames = per_look.get();
        *frames.borrow_mut().entry(key).or_insert_with(|| CardFrame {
            page: page_frame_of(inset, WINDOW_RADIUS, None),
            dock_gap: sidebar_card_gap(inset),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_follows_the_inset_and_the_dock_gap_starts_past_the_sidebar_inset() {
        let framed = card_frame_of(12.0, 1.0);
        assert_eq!(framed.page, page_frame_of(12.0, WINDOW_RADIUS, None));
        assert_eq!(framed.dock_gap, 3.0);
        assert_eq!(card_frame_of(9.0, 1.0).dock_gap, 0.0);
        // No inset: square corners and the smallest split gap.
        let flat = card_frame_of(0.0, 1.25);
        assert_eq!(flat.page.radius, 0.0);
        assert_eq!(flat.page.split_gap, 2.0);
        assert_eq!(
            card_frame_of(12.0, 1.0),
            framed,
            "a cached frame is the same frame"
        );
    }
}
