// Ported from ardia apps/browser/src/components/extensions/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sizes of the toolbar extension controls (`tokens.ts`, `ToolbarExtensions.tsx:35-40`).
//!
//! Changes from Ardia: only the tokens of the toolbar controls are here; the popup, side panel and permission tokens
//! belong to the extension surfaces.

use rune::{Color, Spring};

/// The extension button (`ToolbarExtensions.tsx:35`); the toolbar row gives the size it draws at.
pub const BUTTON: f32 = 28.0;
/// The puzzle-piece glyph of an action without an icon, and its box (`ToolbarExtensions.tsx:36-37`).
pub const GLYPH: f32 = 14.0;
pub const GLYPH_BOX: f32 = 18.0;
/// The action icon (`TOOLBAR_TRAILING.extensionIcon`, `lib/toolbarRow.ts:24`).
pub const IMAGE: f32 = 16.0;
/// The space between two controls (`TOOLBAR_TRAILING.itemGap`).
pub const GAP: f32 = 2.0;
/// One control and its gap.
pub const PITCH: f32 = BUTTON + GAP;

/// The badge fill when the action gives none, or gives black (`tokens.ts:20`).
pub const BADGE_FALLBACK_FILL: Color = Color {
    r: 0x5F as f32 / 255.0,
    g: 0x63 as f32 / 255.0,
    b: 0x68 as f32 / 255.0,
    a: 1.0,
}; // #5F6368
/// The badge sits this far from the right and the bottom of the button (`ToolbarExtensions.tsx:260`).
pub const BADGE_RIGHT: f32 = 1.0;
pub const BADGE_BOTTOM: f32 = 3.0;
/// The badge shows at most this many characters (`ToolbarExtensions.tsx:245`).
pub const BADGE_CHARS: usize = 4;

/// The horizontal travel that starts a reorder (`tokens.ts:30`).
pub const TOOLBAR_DRAG_START: f32 = 4.0;

/// `REORDER_OMEGA` of the tab strip (`tabstrip/tokens.ts:80`).
const REORDER_OMEGA: f32 = 90.0;

/// `SLIDE` (`tabstrip/tokens.ts:82`, A-270): the critically damped spring a slot moves on.
pub fn slide() -> Spring {
    Spring::from_response(std::f32::consts::TAU / REORDER_OMEGA, 1.0)
}

/// `extensionsFitting` (`ToolbarExtensions.tsx:55`): how many controls fit in `room` points, at least one.
pub fn extensions_fitting(room: f32) -> usize {
    ((room + GAP) / PITCH).floor().max(1.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitting_counts_whole_controls_and_never_none() {
        assert_eq!(extensions_fitting(0.0), 1);
        assert_eq!(extensions_fitting(PITCH * 3.0 - GAP), 3);
        assert_eq!(extensions_fitting(PITCH * 3.0 - GAP - 0.5), 2);
    }
}
