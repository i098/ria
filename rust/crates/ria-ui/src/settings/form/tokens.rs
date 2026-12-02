// Ported from ardia apps/browser/src/components/settings/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tokens of the Settings window: its colours, type, motion, mini-window geometry, pane tints and the
//! metrics of the choice cards.
//!
//! Changes from Ardia:
//! - A colour is a Rune [`Color`], decoded from Ardia's `#RRGGBB` or `rgba()` text by [`ink`]; a light and a
//!   dark table are two `const` arrays of `(hex, alpha)` read by one function.
//! - `settingsInk` lives in `colors.rs` with `useSettingsColors`, as the issue splits them.
//! - `MiniWindowGeometry.side` is a [`SideWidth`]: points, or a fraction of the window for Ardia's `"26%"`.

use rune::{Color, TextStyle};

use crate::settings::index::PaneTint;
use crate::ui::motion::duration;
use crate::ui::theme::look::{self, TypeSize};
use crate::ui::theme::tokens::space;

/// An Ardia colour as `#RRGGBB` and an alpha: `rgba(r,g,b,a)` is `ink("#rrggbb", a)`.
pub fn ink(hex: &str, alpha: f32) -> Color {
    let color = rune::color::hex(hex).unwrap_or_else(|| panic!("bad settings colour {hex}"));
    color.alpha(alpha)
}

/// `settingsColors` (tokens.ts:4-28): the window and mini-window colours of one mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsColors {
    pub window_fill: Color,
    pub sidebar_divider: Color,
    pub mini_window: Color,
    pub mini_bar: Color,
    pub mini_field: Color,
    pub mini_page: Color,
    pub warning_fill: Color,
    pub dashed_border: Color,
}

type Table<const N: usize> = [(&'static str, f32); N];

const SETTINGS_DARK: Table<8> = [
    ("#1E1E1E", 1.0),
    ("#000000", 0.6),
    ("#2A2A2C", 1.0),
    ("#FFFFFF", 0.22),
    ("#FFFFFF", 0.14),
    ("#FFFFFF", 0.08),
    ("#FF9F0A", 0.12),
    ("#FFFFFF", 0.25),
];
const SETTINGS_LIGHT: Table<8> = [
    ("#F2F2F2", 1.0),
    ("#000000", 0.1),
    ("#E9E9EB", 1.0),
    ("#000000", 0.16),
    ("#000000", 0.08),
    ("#FFFFFF", 1.0),
    ("#FF9500", 0.1),
    ("#000000", 0.2),
];

fn decode<const N: usize>(table: &Table<N>) -> [Color; N] {
    table.map(|(hex, alpha)| ink(hex, alpha))
}

/// `settingsColors[dark ? "dark" : "light"]`.
pub fn settings_colors(dark: bool) -> SettingsColors {
    let [
        window_fill,
        sidebar_divider,
        mini_window,
        mini_bar,
        mini_field,
        mini_page,
        warning_fill,
        dashed_border,
    ] = decode(if dark {
        &SETTINGS_DARK
    } else {
        &SETTINGS_LIGHT
    });
    SettingsColors {
        window_fill,
        sidebar_divider,
        mini_window,
        mini_bar,
        mini_field,
        mini_page,
        warning_fill,
        dashed_border,
    }
}

/// `modePreview` (tokens.ts:30-33): the comparison-mode preview.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModePreview {
    pub window: Color,
    pub line: Color,
    pub page: Color,
}

pub fn mode_preview(dark: bool) -> ModePreview {
    let [window, line, page] = decode(if dark {
        &[("#2B2226", 1.0), ("#FFFFFF", 0.2), ("#1A1618", 1.0)]
    } else {
        &[("#EDE6EA", 1.0), ("#000000", 0.12), ("#FFFFFF", 1.0)]
    });
    ModePreview { window, line, page }
}

/// `themePreview` (tokens.ts:35-38).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePreview {
    pub line: Color,
    pub card: Color,
}

pub fn theme_preview(dark: bool) -> ThemePreview {
    let [line, card] = decode(if dark {
        &[("#FFFFFF", 0.35), ("#121212", 0.72)]
    } else {
        &[("#000000", 0.18), ("#FFFFFF", 0.82)]
    });
    ThemePreview { line, card }
}

/// `stylePreview` (tokens.ts:40-43).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StylePreview {
    pub backdrop: Color,
    pub tile: Color,
    pub tile_stroke: Color,
}

pub fn style_preview(dark: bool) -> StylePreview {
    let [backdrop, tile, tile_stroke] = decode(if dark {
        &[("#4A3A3E", 1.0), ("#FFFFFF", 0.1), ("#FFFFFF", 0.14)]
    } else {
        &[("#E6CED2", 1.0), ("#000000", 0.05), ("#000000", 0.2)]
    });
    StylePreview {
        backdrop,
        tile,
        tile_stroke,
    }
}

/// `settingsType` (tokens.ts:51-55).
pub mod settings_type {
    use super::*;

    pub fn extension_title() -> TextStyle {
        look::font(TypeSize::Large)
    }
    pub fn lead() -> TextStyle {
        look::font(TypeSize::Small)
    }
    pub fn code() -> TextStyle {
        look::display::code()
    }
}

/// `aboutEngines.labelWidth` (tokens.ts:57).
pub const ABOUT_ENGINES_LABEL_WIDTH: f32 = 176.0;

/// `settingsMotion` (tokens.ts:59-64), in milliseconds.
pub mod settings_motion {
    use super::duration;

    pub const SEARCH_FLASH_IN: f32 = duration::FAST;
    pub const SEARCH_FLASH_HOLD: f32 = 900.0;
    pub const SEARCH_FLASH_OUT: f32 = duration::LONG;
    pub const PROFILE_ROW_SETTLE: f32 = duration::BASE;
}

/// The width of a mini window's sidebar: points, or a fraction of the window (`"26%"`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SideWidth {
    Points(f32),
    Fraction(f32),
}

/// `MiniWindowGeometry` (tokens.ts:66-81).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiniWindowGeometry {
    pub scale: f32,
    pub pad: f32,
    pub gap: f32,
    pub side: SideWidth,
    pub side_top: f32,
    pub side_field_top: f32,
    pub bar: f32,
    pub bar_gap: f32,
    pub tab: f32,
    pub tabs_left: f32,
    pub side_field: f32,
    pub toolbar: f32,
    pub toolbar_field: f32,
    /// `nav: { width, height }`.
    pub nav: (f32, f32),
}

/// The three sizes of `miniWindow`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MiniWindowSize {
    S,
    #[default]
    M,
    L,
}

/// `miniWindow[size]` (tokens.ts:83-87).
pub const fn mini_window(size: MiniWindowSize) -> MiniWindowGeometry {
    match size {
        MiniWindowSize::S => MiniWindowGeometry {
            scale: 0.4,
            pad: space::S,
            gap: space::M,
            side: SideWidth::Points(36.0),
            side_top: space::XS,
            side_field_top: space::XS,
            bar: 4.0,
            bar_gap: space::XS,
            tab: 7.0,
            tabs_left: space::L,
            side_field: 8.0,
            toolbar: 13.0,
            toolbar_field: 7.0,
            nav: (14.0, 4.0),
        },
        MiniWindowSize::M => MiniWindowGeometry {
            scale: 0.4,
            pad: space::S,
            gap: space::XS,
            side: SideWidth::Fraction(0.26),
            side_top: space::M,
            side_field_top: space::XS,
            bar: 5.0,
            bar_gap: space::XS,
            tab: 7.0,
            tabs_left: space::L,
            side_field: 8.0,
            toolbar: 13.0,
            toolbar_field: 7.0,
            nav: (14.0, 4.0),
        },
        MiniWindowSize::L => MiniWindowGeometry {
            scale: 0.5,
            pad: space::M,
            gap: space::XS,
            side: SideWidth::Fraction(0.26),
            side_top: space::ML,
            side_field_top: space::XS,
            bar: 7.0,
            bar_gap: space::XS,
            tab: 10.0,
            tabs_left: space::XXXL,
            side_field: 10.0,
            toolbar: 16.0,
            toolbar_field: 9.0,
            nav: (18.0, 5.0),
        },
    }
}

/// `paneTints[tint]` (tokens.ts:89-98).
pub fn pane_tint(tint: PaneTint) -> Color {
    let hex = match tint {
        PaneTint::Gray => "#8E8E93",
        PaneTint::Blue => "#0A84FF",
        PaneTint::Orange => "#FF9500",
        PaneTint::Indigo => "#5856D6",
        PaneTint::Purple => "#AF52DE",
        PaneTint::Pink => "#FF2D55",
        PaneTint::Teal => "#30B0C7",
    };
    ink(hex, 1.0)
}

/// `paneTints.ink`: the symbol on a pane tile.
pub fn pane_tint_ink() -> Color {
    ink("#FFFFFF", 1.0)
}

/// `paneTile` (tokens.ts:100).
pub mod pane_tile {
    pub const SIZE: f32 = 20.0;
    pub const RADIUS: f32 = 5.0;
    pub const SYMBOL: f32 = 11.0;
}

/// `settingsLayout` (tokens.ts:102).
pub mod settings_layout {
    pub const EMPTY_TOP: f32 = 40.0;
    pub const SIDEBAR_WIDTH: f32 = 214.0;
    pub const PANE_MAX_WIDTH: f32 = 600.0;
    pub const PANE_BOTTOM: f32 = 40.0;
}

/// `choicePreview` (tokens.ts:104-123).
pub mod choice_preview {
    use super::space;

    pub const TAB_ROWS: &[f32] = &[1.0, 0.85, 0.95, 0.7];
    pub const SHORT_TAB_ROWS: &[f32] = &[1.0, 0.8, 0.9];
    pub const SWITCHER_CARDS: [bool; 3] = [false, true, false];
    pub const RESULT_LINES: &[f32] = &[0.9, 0.6];
    pub const PAGE_LINES: &[f32] = &[0.9, 0.75, 0.85, 0.6, 0.8];
    pub const SCALE: f32 = 0.5;
    pub const GAP: f32 = space::XS;
    pub const SWITCHER_CARD: f32 = 24.0;
    pub const COMMAND_FIELD: f32 = 10.0;
    pub const LINE: f32 = 4.0;
    pub const LIT_BORDER: f32 = 1.5;
    /// `litAlpha: "33"`: the hex alpha byte 0x33.
    pub const LIT_ALPHA: f32 = 0x33 as f32 / 255.0;
    pub const PAGE_PAD: f32 = space::S;
    pub const BELOW_TOOLBAR: f32 = 22.0;
    pub const SCROLL_MARK: f32 = 10.0;
    pub const STRIP: f32 = 3.0;
    pub const STRIP_TOP: f32 = 3.0;
    pub const STRIP_INSET: f32 = 3.0;
}

/// `pictureChoice` (tokens.ts:125).
pub mod picture_choice {
    pub const M: f32 = 84.0;
    pub const L: f32 = 104.0;
    pub const ICON: f32 = 70.0;
    pub const ICON_WIDTH: f32 = 72.0;
}

/// `selectableCard` (tokens.ts:127).
pub mod selectable_card {
    pub const SELECTED_BORDER: f32 = 2.0;
    /// `selectedAlpha: "26"`: the hex alpha byte 0x26.
    pub const SELECTED_ALPHA: f32 = 0x26 as f32 / 255.0;
}
