// Ported from ardia apps/browser/src/components/tabstrip/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The metrics, timings and springs of the top tab strip (`tokens.ts`).
//!
//! Changes from Ardia: `tabRadius`, `pinnedFaceRadius` and `folderRadius` read the active look, so they are
//! functions here too. `STRIP_COLORS` is a function of the mode. `SLIDE` is a Rune spring of the same response
//! and damping; Rune lands a spring at once under Reduce Motion, so the reorder and the lift take one step there.

use rune::{Color, Spring};

use crate::ui::motion::duration;
use crate::ui::motion::motion::SpringSpec;
use crate::ui::theme::{RadiusName, concentric, icon_button, radius, space, with_alpha};

pub const TOP_STRIP_HEIGHT: f32 = 42.0;
pub const MID: f32 = 21.0;
pub const ITEM_HEIGHT: f32 = 32.0;
pub const ITEM_TOP: f32 = MID - ITEM_HEIGHT / 2.0;
pub const TAB_TOP: f32 = 3.0;
pub fn tab_radius() -> f32 {
    radius(RadiusName::Chrome)
}
pub const FLARE: f32 = 15.0;
pub const RIM_HEIGHT: f32 = 27.5;
pub const RIM_WIDTH: f32 = 0.5;
pub const PEEK_PAD: f32 = space::M;
pub const PEEK_HEIGHT: f32 = ITEM_HEIGHT + PEEK_PAD * 2.0;
pub const PEEK_BORDER: f32 = 0.5;
pub const PEEK_LEFT: f32 = 6.0;
pub const PEEK_TOP: f32 = 4.0;
pub const PEEK_HOVER_HEIGHT: f32 = 6.0;
pub const PINNED_CELL: f32 = 34.0;
pub const PINNED_SPACING: f32 = 2.0;
pub const PINNED_FACE_INSET: f32 = 2.0;
pub fn pinned_face_radius() -> f32 {
    concentric(radius(RadiusName::Chrome), PINNED_FACE_INSET)
}
pub const PINNED_RING_STROKE: f32 = 2.0;
pub const DOCK_GAP: f32 = 4.5;
pub const COMPACT_CHIP: f32 = 32.0;
pub const TITLED_CHIP: f32 = 96.0;
pub const TITLE_MIN_CHIP: f32 = 80.0;
pub const TITLE_FADE_MIN: f32 = 8.0;
pub const TITLE_FADE_MAX: f32 = 24.0;
pub const CLOSE_MIN_CHIP: f32 = 84.0;
pub const MAX_CHIP: f32 = 173.0;
pub const SELECTED_MIN_CHIP: f32 = MAX_CHIP;
pub const SELECTED_TIGHT_CHIP: f32 = 128.0;
pub const SELECTED_STEPS: [f32; 3] = [SELECTED_MIN_CHIP, 150.0, SELECTED_TIGHT_CHIP];
pub const GAP: f32 = 4.0;
/// `CHIP_PAD`: the left and right padding of a chip.
pub const CHIP_PAD: [f32; 2] = [9.5, 6.0];
pub const FAVICON: f32 = 16.0;
pub const AUDIO_BADGE: f32 = 12.0;
pub const CHIP_LABEL_GAP: f32 = 5.0;
pub const CHIP_HAIRLINE: f32 = 0.5;
/// `GROUP_CHIP_PAD`: the left and right padding of a group chip.
pub const GROUP_CHIP_PAD: [f32; 2] = [8.5, 7.0];
pub const GROUP_TITLE_GAP: f32 = 12.5;
pub const GROUP_TITLE_MAX: f32 = 120.0;
pub const GROUP_TITLE_TIGHT: f32 = 80.0;
pub const GROUP_OVERFLOW_GAP: f32 = 6.0;
pub const GROUP_OVERFLOW_CHAR: f32 = 0.78;
pub const GROUP_DIVIDER_LENGTH: f32 = 15.0;
pub const GROUP_TRAY_ALPHA: f32 = 0.18;
pub const FOLDER_HEIGHT: f32 = 24.0;
pub fn folder_radius() -> f32 {
    radius(RadiusName::Tile)
}
/// `FOLDER_PAD`: the left and right padding of a folder chip.
pub const FOLDER_PAD: [f32; 2] = [space::M, space::S];
pub const FOLDER_TITLE_GAP: f32 = space::M;
pub const FOLDER_TITLE_MAX: f32 = 80.0;
pub const DROP_RING_WIDTH: f32 = 1.5;
pub const NEW_TAB_ICON: f32 = 13.0;
/// `OVERFLOW_BUTTON` (`iconButton.s`): the box of the overflow button.
pub const OVERFLOW_BUTTON_BOX: f32 = icon_button::S.box_;
pub const NEW_TAB_ROOM: f32 = ITEM_HEIGHT + GAP + OVERFLOW_BUTTON_BOX;
pub const LIFT_SLOP: f32 = 12.0;
/// `STRIP_SCROLL_ID`: the key of the strip's scroll view.
pub const STRIP_SCROLL_ID: &str = "ardia-top-strip";
pub const AUTO_SCROLL_ZONE: f32 = 48.0;
pub const AUTO_SCROLL_MAX: f32 = 14.0;
pub const EDGE_FADE: f32 = 88.0;
pub const EDGE_FADE_FLOOR: f32 = 0.25;
pub const EDGE_FADE_ONSET: f32 = 24.0;
pub const LIGHTS_GAP: f32 = 8.0;
pub const PROFILE_ROOM: f32 = 140.0;
pub const DOWNLOADS_BOX: f32 = 34.0;
pub const CONTROLS_GAP: f32 = 2.0;
pub const STRIP_CARD_WIDTH: f32 = 264.0;
pub const STRIP_CARD_GAP: f32 = 4.0;
pub const STRIP_CARD_MARGIN: f32 = 8.0;

pub const LIFT_MS: f32 = duration::BASE;
pub const DROP_GLOW_MS: f32 = duration::BASE;
pub const INCOMING_GAP_MS: f32 = duration::FAST;
pub const FADE_IN_MS: f32 = duration::FAST;
pub const TUCK_FADE_MS: f32 = 120.0;

const REORDER_OMEGA: f32 = 90.0;

/// `SLIDE`: the critically damped spring of the reorder shift and the drag settle.
pub fn slide() -> Spring {
    SpringSpec {
        response: std::f32::consts::TAU / REORDER_OMEGA,
        damping: 1.0,
    }
    .rune()
}

pub const STRIP_FOLDER_SIDE: f32 = 13.0;

/// `STRIP_COLORS` of one mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripColors {
    pub floating_tab_border: Color,
    pub selected_rim: [Color; 2],
    pub group_divider: Color,
}

/// `STRIP_COLORS[dark ? "dark" : "light"]`.
pub fn strip_colors(dark: bool) -> StripColors {
    let c = |s: &str| rune::color::hex(s).unwrap_or(Color::TRANSPARENT);
    if dark {
        StripColors {
            floating_tab_border: with_alpha(Color::WHITE, 0.15),
            selected_rim: [c("#FFFFFF3B"), c("#FFFFFF00")],
            group_divider: with_alpha(Color::WHITE, 0.16),
        }
    } else {
        StripColors {
            floating_tab_border: with_alpha(Color::BLACK, 0.08),
            selected_rim: [c("#FFFFFFFA"), c("#FFFFFF00")],
            group_divider: with_alpha(Color::BLACK, 0.12),
        }
    }
}
