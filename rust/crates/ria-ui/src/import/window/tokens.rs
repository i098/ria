// Ported from ardia apps/browser/src/components/import/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The colours, type, layout and motion of the import window.
//!
//! Changes from Ardia:
//! - Colours stay as the `#rrggbb` strings of Ardia; [`hx`] decodes one at draw time.
//! - The footer bar (`pageToolbar.footer`, `pages/tokens.ts:27`), the dashed drop border (`settingsColors`,
//!   `settings/tokens.ts:12,25`) and the selected card look (`selectableCard`, `settings/tokens.ts:127`) are in
//!   [`borrowed`], because their Ardia folders are not ported yet.

use rune::{Color, TextStyle};

use crate::ui::motion::motion::SpringSpec;
use crate::ui::motion::{duration, springs};
use crate::ui::theme::look::{display, prose_line_height};
use crate::ui::theme::tokens::space;

/// A colour of Ardia as `#rrggbb` or `#rrggbbaa`, decoded to a Rune colour.
pub fn hx(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or_else(|| panic!("bad import colour {hex}"))
}

/// `importColors` (tokens.ts:4-7): the window fill of each mode, and the monogram fill of a profile without a picture.
pub mod import_colors {
    /// `windowFill.light`, `windowFill.dark`.
    pub const WINDOW_FILL: [&str; 2] = ["#F4F4F4", "#1E1E1E"];
    pub const MONOGRAM_FALLBACK: &str = "#8E8E93";
}

/// The window fill of the mode.
pub fn window_fill(dark: bool) -> Color {
    hx(import_colors::WINDOW_FILL[usize::from(dark)])
}

/// `importType` (tokens.ts:9-15).
pub mod import_type {
    use super::*;

    pub fn heading() -> TextStyle {
        display::title()
    }
    pub fn done() -> TextStyle {
        display::title()
    }
    pub const EMOJI: f32 = 15.0;
    pub fn body_line() -> f32 {
        prose_line_height::body()
    }
    pub fn small_line() -> f32 {
        prose_line_height::small()
    }
}

/// `importLayout` (tokens.ts:17-32).
pub mod import_layout {
    use super::space;

    pub const DRAG_REGION: f32 = 40.0;
    pub const PAD_X: f32 = space::HUGE;
    pub const PAD_TOP: f32 = 46.0;
    pub const BROWSER_ROW: f32 = 52.0;
    pub const CATEGORY_ROW: f32 = 44.0;
    pub const AVATAR: f32 = 28.0;
    pub const APP_ICON: f32 = 56.0;
    pub const SAFARI_ICON: f32 = 40.0;
    pub const STEP_BADGE: f32 = 20.0;
    pub const DROP_HEIGHT: f32 = 130.0;
    pub const TEXT_MAX: f32 = 420.0;
    pub const LOADING_TOP: f32 = 80.0;
    pub const DONE_TOP: f32 = 40.0;
}

/// `importMotion` (tokens.ts:34-39).
pub mod import_motion {
    use super::*;

    /// `rowAppear`: a row fades in over `duration` ms and rises `rise` points, `stagger` ms after the row above it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct RowAppear {
        pub duration: f32,
        pub stagger: f32,
        pub rise: f32,
    }

    pub const ROW_APPEAR: RowAppear = RowAppear {
        duration: duration::SLOW,
        stagger: 70.0,
        rise: 8.0,
    };
    /// The pause before the done step, in ms.
    pub const DONE_DELAY: f32 = 700.0;
    pub const CHECK: SpringSpec = springs::BOUNCY;
    /// `success`: the mark springs from this scale to full size.
    pub const SUCCESS: (SpringSpec, f32) = (springs::BOUNCY, 0.4);
}

/// The values the import window reads from folders that are not ported yet.
pub mod borrowed {
    use super::space;

    /// `pageToolbar.footer` (`pages/tokens.ts:27`).
    pub const FOOTER_HEIGHT: f32 = 56.0;
    pub const FOOTER_PAD_X: f32 = space::XXL;
    pub const FOOTER_GAP: f32 = space::M;
    /// `settingsColors.light.dashedBorder`, `settingsColors.dark.dashedBorder` (`settings/tokens.ts:12,25`).
    pub const DASHED_BORDER: [(&str, f32); 2] = [("#000000", 0.2), ("#FFFFFF", 0.25)];
    /// `selectableCard` (`settings/tokens.ts:127`): the border of a selected or dashed card, and the alpha of
    /// the accent fill of a selected card (`"26"` hex is 38 of 255).
    pub const SELECTED_BORDER: f32 = 2.0;
    pub const SELECTED_ALPHA: f32 = 38.0 / 255.0;
    /// The dash and gap of a dashed border: CoreAnimation draws `borderStyle: "dashed"` at three times the width.
    pub const DASH: (f32, f32) = (6.0, 6.0);
}
