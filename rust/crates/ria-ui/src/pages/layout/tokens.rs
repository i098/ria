// Ported from ardia apps/browser/src/components/pages/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sizes and colours that the History, Bookmarks and Downloads pages share.
//!
//! Changes from Ardia:
//! - [`pages_colors`] computes the two fills on each call. Ardia caches them in a `WeakMap` per theme object; the
//!   cost is two alpha writes, so Ria keeps no cache.
//! - A spacing name (`"xxxl"`) is its value in points (`space::XXXL`), as the theme port stores it.

use rune::TextStyle;

use crate::ui::motion::duration;
use crate::ui::theme::{Theme, TypeSize, capsule, font, space, with_alpha};

/// The selected row fill and the drop target fill of the pages (`tokens.ts:5`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PagesColors {
    pub row_selected: rune::Color,
    pub drop_target: rune::Color,
}

/// `tokens.ts:7`: the alpha of the selected row fill over the form accent, in each mode.
const ROW_SELECTED_ALPHA_DARK: f32 = 0x59 as f32 / 255.0;
const ROW_SELECTED_ALPHA_LIGHT: f32 = 0x33 as f32 / 255.0;
/// `tokens.ts:8`: the alpha of the drop target fill over the form accent.
const DROP_TARGET_ALPHA: f32 = 0x40 as f32 / 255.0;

/// `pagesColors` (`tokens.ts:11-18`).
pub fn pages_colors(theme: &Theme) -> PagesColors {
    let alpha = if theme.dark {
        ROW_SELECTED_ALPHA_DARK
    } else {
        ROW_SELECTED_ALPHA_LIGHT
    };
    PagesColors {
        row_selected: with_alpha(theme.form_accent, alpha),
        drop_target: with_alpha(theme.form_accent, DROP_TARGET_ALPHA),
    }
}

/// `pageType` (`tokens.ts:20`): read through the look on each call, as Ardia's getters do.
pub mod page_type {
    use super::*;

    pub fn file_name() -> TextStyle {
        font(TypeSize::Body)
    }

    pub fn day_header() -> TextStyle {
        font(TypeSize::Small)
    }
}

/// `pageHeader` (`tokens.ts:22`).
pub mod page_header {
    /// The width of the title on the left and of the actions on the right.
    pub const SIDE_WIDTH: f32 = 200.0;
    /// The widest the centre search field grows.
    pub const SEARCH_MAX_WIDTH: f32 = 480.0;
}

/// The three toolbar sizes of the pages (`tokens.ts:24-28`): the keys of `pageToolbar`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PageToolbarSize {
    Window,
    Page,
    Footer,
}

/// One toolbar geometry: its height, its side padding and the gap between its children, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageToolbarSpec {
    pub height: f32,
    pub pad_x: f32,
    pub gap: f32,
}

impl PageToolbarSize {
    /// `pageToolbar[size]` (`tokens.ts:24-28`).
    pub const fn spec(self) -> PageToolbarSpec {
        match self {
            PageToolbarSize::Window => PageToolbarSpec {
                height: 52.0,
                pad_x: space::L,
                gap: space::XXS,
            },
            PageToolbarSize::Page => PageToolbarSpec {
                height: 64.0,
                pad_x: space::XXXL,
                gap: space::XL,
            },
            PageToolbarSize::Footer => PageToolbarSpec {
                height: 56.0,
                pad_x: space::XXL,
                gap: space::M,
            },
        }
    }
}

/// `pageList` (`tokens.ts:30`).
pub mod page_list {
    pub const END_PAD: f32 = 40.0;
}

/// `downloadCard` (`tokens.ts:32`).
pub mod download_card {
    use super::space;

    pub const ICON_SIZE: f32 = 36.0;
    pub const TEXT_GAP: f32 = space::XS;
    pub const PROGRESS_HEIGHT: f32 = 3.0;
    pub const PROGRESS_TOP: f32 = 3.0;
    pub const PROGRESS_MIN: f32 = 0.03;
}

/// `historyRow` (`tokens.ts:34`).
pub mod history_row {
    use super::{duration, space};

    pub const HEIGHT: f32 = 38.0;
    pub const HEADER: f32 = 44.0;
    pub const HEADER_INSET: f32 = space::HUGE;
    pub const TIME_WIDTH: f32 = 64.0;
    pub const HOST_MAX_WIDTH: f32 = 220.0;
    pub const CHECKBOX: f32 = 14.0;
    pub const MENU_BOX: f32 = 26.0;
    pub const SCROLL_SETTLE_MS: f32 = duration::BASE;
}

/// `bookmarkList` (`tokens.ts:36`).
pub mod bookmark_list {
    pub const ROW: f32 = 36.0;
    pub const TREE_WIDTH: f32 = 230.0;
    pub const TREE_ROW: f32 = 28.0;
    pub const HEADER_HEIGHT: f32 = 40.0;
    pub const DROP_LINE: f32 = 2.0;
    pub const FOLDER_ICON: f32 = 14.0;
    pub const FOLDER_ICON_BOX: f32 = 16.0;
    pub const DRAG_OPACITY: f32 = 0.85;

    /// `capsule(2)`: the radius of the drop line.
    pub fn drop_line_radius() -> f32 {
        super::capsule(DROP_LINE)
    }
}

/// `undoToast` (`tokens.ts:38`).
pub mod undo_toast {
    pub const VISIBLE_MS: u64 = 8000;
}

/// `clearDataDialog` (`tokens.ts:40`).
pub mod clear_data_dialog {
    pub const RANGE_MIN_WIDTH: f32 = 150.0;
}
