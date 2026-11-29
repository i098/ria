// Ported from ardia apps/browser/src/components/onboarding/tour/anchors.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `locateAnchor` (anchors.ts:20-43): the rectangle of the control a tour stop points at, in the coordinates of the
//! tour layer.
//!
//! Changes from Ardia:
//! - The rectangles are placeholder data (captain order 2026-11-28: UI first, stores later). Ria's chrome does not
//!   register its command bar, page, tab rows or sidebar button yet, so [`locate_anchor`] lays them out as Ardia's
//!   sidebar window does, on the side that [`TourSession::side`] names. shortcut: sample rectangles, read the owning
//!   chrome modules (`tourAnchorRef`, `measureRow`, `toolbarGeometry`) when they land.
//! - `tourWindowFacts` is [`TourSession`]: a feature that it hides (a closed sidebar, a top tab layout, a split) has
//!   no rectangle, as `locateAnchor` returns `null` for it.
//! - The locator is synchronous: Rune measures no native view, so there is no promise.

use ria_state::browser::SidebarSide;
use ria_state::onboarding::TourStopAnchor;

use super::TourSession;

/// `Rect` of `window/geometry.ts`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The sample sidebar: its width, the inset of its rows and the top of its first tab row.
const SIDEBAR_WIDTH: f32 = 240.0;
const SIDEBAR_INSET: f32 = 10.0;
const FIRST_TAB_TOP: f32 = 128.0;
const TAB_ROW: f32 = 32.0;
/// The sample command bar under the window buttons.
const COMMAND_BAR_TOP: f32 = 44.0;
const COMMAND_BAR_HEIGHT: f32 = 36.0;
/// The sample sidebar button beside the window buttons (`currentToolbarRow().button`).
const BUTTON_LEFT: f32 = 84.0;
const BUTTON_TOP: f32 = 8.0;
const BUTTON: f32 = 28.0;
/// The inset of the page card in the window.
const PAGE_INSET: f32 = 8.0;

/// `locateAnchor` (anchors.ts:20-43) for a tour layer of `size`: `None` when the feature is hidden or the control
/// has no area (`measure`, anchors.ts:15-18).
pub fn locate_anchor(session: &TourSession, size: [f32; 2], id: TourStopAnchor) -> Option<Rect> {
    if session.hidden.contains(&id) {
        return None;
    }
    let [w, h] = size;
    let sidebar_x = match session.side {
        SidebarSide::Left => 0.0,
        SidebarSide::Right => w - SIDEBAR_WIDTH,
    };
    let row = |y: f32, height: f32| Rect {
        x: sidebar_x + SIDEBAR_INSET,
        y,
        width: SIDEBAR_WIDTH - SIDEBAR_INSET * 2.0,
        height,
    };
    let rect = match id {
        TourStopAnchor::CommandBar => row(COMMAND_BAR_TOP, COMMAND_BAR_HEIGHT),
        TourStopAnchor::Tabs => row(FIRST_TAB_TOP, TAB_ROW),
        TourStopAnchor::SidebarButton => Rect {
            x: sidebar_x + BUTTON_LEFT,
            y: BUTTON_TOP,
            width: BUTTON,
            height: BUTTON,
        },
        TourStopAnchor::Page => Rect {
            x: match session.side {
                SidebarSide::Left => SIDEBAR_WIDTH,
                SidebarSide::Right => 0.0,
            } + PAGE_INSET,
            y: PAGE_INSET,
            width: w - SIDEBAR_WIDTH - PAGE_INSET * 2.0,
            height: h - PAGE_INSET * 2.0,
        },
    };
    (rect.width > 0.0 && rect.height > 0.0).then_some(rect)
}
