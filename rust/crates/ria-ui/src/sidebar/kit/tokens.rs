// Ported from ardia apps/browser/src/components/sidebar/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tokens of the sidebar: its colour tables, the sizes and the motion values of its parts, and the group and
//! folder colours that the tables derive (`components/sidebar/tokens.ts`).
//!
//! Changes from Ardia:
//! - A colour is a Rune [`Color`] in linear sRGB. Each value is the Ardia colour string decoded at port time; the
//!   comment at the end of a line is that string.
//! - The folder palette keeps Ardia's maths on hex strings: `mix`, `contrastRatio`, `parseColor` and `toHex`
//!   (`lib/color.ts`) are in `ria-state`, `oklab` and `fromOklab` (`lib/profileLook.ts`) are in `ria-core`. The
//!   result is decoded to [`Color`] values.
//! - Ardia re-exports `SIDEBAR_MAX_WIDTH` and `SIDEBAR_MIN_WIDTH` (tokens.ts:366); they are
//!   `ria_state::shared::window_layout::{SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH}`.
//! - `TABULAR_NUMS` (tokens.ts:214) is `crate::ui::theme::tokens::TABULAR_NUMS`.

// The literals of the tokens are those of Ardia, digit for digit, so that a colour does not drift.
#![allow(clippy::excessive_precision)]

use ria_core::identity::theme::{from_oklab, oklab};
use ria_state::shared::color::{contrast_ratio, mix, parse_color, to_hex};
use ria_state::shared::profile_look::hex_color;
use rune::Color;

use crate::ui::theme::tokens::{from_srgb, hex as theme_hex, ink, with_alpha};

/// The folder style setting (`settings.folderStyle`): the colour of a folder that has no group colour.
pub type FolderStyle = ria_state::settings::SettingsFolderStyle;

const fn alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

/// Decodes `#RRGGBB` or `#RRGGBBAA`, the form of every Ardia colour string, to a [`Color`].
fn decode(hex: &str) -> Color {
    let [r, g, b, a] = parse_color(hex);
    from_srgb([r as f32, g as f32, b as f32], a as f32)
}

const DARK_TOKENS: SidebarTokens = SidebarTokens {
    group_fill: alpha(ink::WHITE, 0.1), // rgba(255,255,255,0.1)
    group_fill_emphasized: alpha(ink::WHITE, 0.12), // rgba(255,255,255,0.12)
    group_header_hover: alpha(ink::WHITE, 0.12), // rgba(255,255,255,0.12)
    group_stroke: alpha(ink::WHITE, 0.1), // rgba(255,255,255,0.1)
    group_title: ink::WHITE,            // #FFFFFF
    multi_selected: alpha(ink::WHITE, 0.1), // rgba(255,255,255,0.1)
    multi_selected_stroke: alpha(ink::WHITE, 0.14), // rgba(255,255,255,0.14)
    drag_border: alpha(ink::WHITE, 0.33), // rgba(255,255,255,0.33)
    drag_silhouette: Color {
        r: 0.004776953254,
        g: 0.004776953254,
        b: 0.006995410193,
        a: 1.0,
    }, // #0F0F14
    drop_mark: alpha(ink::WHITE, 0.93), // rgba(255,255,255,0.93)
    edge_glow: alpha(ink::WHITE, 0.105), // rgba(255,255,255,0.105)
    folder_drop_fill: alpha(ink::WHITE, 0.08), // rgba(255,255,255,0.08)
    split_drop_fill: alpha(ink::WHITE, 0.42), // rgba(255,255,255,0.42)
    badge: alpha(ink::WHITE, 0.9),      // rgba(255,255,255,0.9)
    new_tab_label: alpha(ink::WHITE, 140.0 / 255.0), // #FFFFFF8C
    new_tab_icon: alpha(ink::WHITE, 64.0 / 255.0), // #FFFFFF40
    live_dot_ring: alpha(ink::BLACK, 0.3), // rgba(0,0,0,0.3)
    engine_mark_plate: Color {
        r: 0.02518685907,
        g: 0.02518685907,
        b: 0.02732089162,
        a: 1.0,
    }, // #2C2C2E
    selected_row_pill_fill: Color {
        r: 0.006995410193,
        g: 0.008023193106,
        b: 0.008568125777,
        a: 1.0,
    }, // #141617
    selected_row_pill_stroke: alpha(ink::WHITE, 0.1), // rgba(255,255,255,0.1)
    incognito_badge: alpha(ink::WHITE, 0.08), // rgba(255,255,255,0.08)
    tile_glow: ink::WHITE,              // #FFFFFF
    field_button_plate: alpha(ink::WHITE, 0.08), // rgba(255,255,255,0.08)
    quiet_wash: alpha(ink::WHITE, 0.073), // rgba(255,255,255,0.073)
    quiet_hover: alpha(ink::WHITE, 0.045), // rgba(255,255,255,0.045)
    quiet_pressed: alpha(ink::WHITE, 0.1), // rgba(255,255,255,0.1)
    quiet_tile: alpha(ink::WHITE, 0.04), // rgba(255,255,255,0.04)
    quiet_tile_live: alpha(ink::WHITE, 0.112), // rgba(255,255,255,0.112)
    quiet_active_text: 0.92,
    quiet_text: 0.53,
    quiet_faint_text: 0.24,
};

const LIGHT_TOKENS: SidebarTokens = SidebarTokens {
    group_fill: alpha(ink::BLACK, 0.05), // rgba(0,0,0,0.05)
    group_fill_emphasized: alpha(ink::BLACK, 0.07), // rgba(0,0,0,0.07)
    group_header_hover: alpha(ink::WHITE, 0.4), // rgba(255,255,255,0.4)
    group_stroke: alpha(ink::BLACK, 0.1), // rgba(0,0,0,0.1)
    group_title: alpha(ink::BLACK, 217.0 / 255.0), // #000000D9
    multi_selected: alpha(ink::BLACK, 0.1), // rgba(0,0,0,0.1)
    multi_selected_stroke: alpha(ink::BLACK, 0.08), // rgba(0,0,0,0.08)
    drag_border: alpha(ink::BLACK, 0.28), // rgba(0,0,0,0.28)
    drag_silhouette: ink::WHITE,         // #FFFFFF
    drop_mark: alpha(ink::BLACK, 0.8),   // rgba(0,0,0,0.8)
    edge_glow: alpha(ink::BLACK, 0.1),   // rgba(0,0,0,0.1)
    folder_drop_fill: alpha(ink::BLACK, 0.05), // rgba(0,0,0,0.05)
    split_drop_fill: alpha(ink::BLACK, 0.08), // rgba(0,0,0,0.08)
    badge: alpha(ink::BLACK, 0.75),      // rgba(0,0,0,0.75)
    new_tab_label: alpha(ink::BLACK, 128.0 / 255.0), // #00000080
    new_tab_icon: alpha(ink::BLACK, 66.0 / 255.0), // #00000042
    live_dot_ring: alpha(ink::BLACK, 0.1), // rgba(0,0,0,0.1)
    engine_mark_plate: ink::WHITE,       // #FFFFFF
    selected_row_pill_fill: ink::WHITE,  // #FFFFFF
    selected_row_pill_stroke: alpha(ink::BLACK, 0.1), // rgba(0,0,0,0.1)
    incognito_badge: alpha(ink::BLACK, 0.06), // rgba(0,0,0,0.06)
    tile_glow: ink::BLACK,               // #000000
    field_button_plate: alpha(ink::WHITE, 0.75), // rgba(255,255,255,0.75)
    quiet_wash: alpha(ink::BLACK, 0.063), // rgba(0,0,0,0.063)
    quiet_hover: alpha(ink::BLACK, 0.035), // rgba(0,0,0,0.035)
    quiet_pressed: alpha(ink::BLACK, 0.09), // rgba(0,0,0,0.09)
    quiet_tile: alpha(ink::BLACK, 0.035), // rgba(0,0,0,0.035)
    quiet_tile_live: alpha(ink::BLACK, 0.1), // rgba(0,0,0,0.1)
    quiet_active_text: 0.9,
    quiet_text: 0.45,
    quiet_faint_text: 0.2,
};

/// The sidebar tokens of a mode (tokens.ts:11-77).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarTokens {
    pub group_fill: Color,
    pub group_fill_emphasized: Color,
    pub group_header_hover: Color,
    pub group_stroke: Color,
    pub group_title: Color,
    pub multi_selected: Color,
    pub multi_selected_stroke: Color,
    pub drag_border: Color,
    pub drag_silhouette: Color,
    pub drop_mark: Color,
    pub edge_glow: Color,
    pub folder_drop_fill: Color,
    pub split_drop_fill: Color,
    pub badge: Color,
    pub new_tab_label: Color,
    pub new_tab_icon: Color,
    pub live_dot_ring: Color,
    pub engine_mark_plate: Color,
    pub selected_row_pill_fill: Color,
    pub selected_row_pill_stroke: Color,
    pub incognito_badge: Color,
    pub tile_glow: Color,
    pub field_button_plate: Color,
    pub quiet_wash: Color,
    pub quiet_hover: Color,
    pub quiet_pressed: Color,
    pub quiet_tile: Color,
    pub quiet_tile_live: Color,
    /// The opacity of the title of the selected tab in a quiet row.
    pub quiet_active_text: f32,
    /// The opacity of the title of a quiet row.
    pub quiet_text: f32,
    /// The opacity of the faint text of a quiet row.
    pub quiet_faint_text: f32,
}

/// The high-contrast table of a mode (tokens.ts:81-82): a full-strength group title and badge, a `D1` new tab
/// label and a `B3` new tab icon.
const fn high_contrast(base: SidebarTokens, strong: Color) -> SidebarTokens {
    SidebarTokens {
        group_title: strong,
        new_tab_label: alpha(strong, 209.0 / 255.0),
        new_tab_icon: alpha(strong, 179.0 / 255.0),
        badge: strong,
        ..base
    }
}

/// The tokens of a theme (tokens.ts:84-87): the table of its mode, with the four high-contrast colours when the
/// strong sidebar text setting is on.
pub fn sidebar_tokens(dark: bool, high_contrast_text: bool) -> SidebarTokens {
    match (dark, high_contrast_text) {
        (true, false) => DARK_TOKENS,
        (false, false) => LIGHT_TOKENS,
        (true, true) => high_contrast(DARK_TOKENS, ink::WHITE),
        (false, true) => high_contrast(LIGHT_TOKENS, ink::BLACK),
    }
}

/// The shadows of the floating parts of the sidebar (tokens.ts:94-99).
pub mod sidebar_shadow {
    use crate::ui::theme::tokens::{ShadowLevel, ink, shadow};

    /// The shadow of the drag ghost.
    pub const DRAG_GHOST: ShadowLevel = ShadowLevel {
        color: ink::BLACK,
        opacity: Some((0.45, 0.18)),
        panel_share: None,
        radius: 10.0,
        offset: [0.0, 4.0],
    };
    /// The shadow of a card (`shadow.card`, `ui/tokens.ts:339`).
    pub const CARD: ShadowLevel = shadow::CARD;
    /// The shadow of the search tabs (`shadow.dialog`, `ui/tokens.ts:338`).
    pub const SEARCH_TABS: ShadowLevel = shadow::DIALOG;
    /// The shadow of the tab switcher: `shadow.dialog` with its own opacity, radius and offset. The dialog keeps
    /// its panel share, so `shadow_opacity_of` gives the panel shadow opacity in Ardia and here; the table's 0.45
    /// is not read.
    pub const TAB_SWITCHER: ShadowLevel = ShadowLevel {
        color: ink::BLACK,
        opacity: Some((0.45, 0.45)),
        panel_share: Some(1.0),
        radius: 32.0,
        offset: [0.0, 14.0],
    };
}

/// The id of the scroll view of the tab switcher (tokens.ts:101).
pub const TAB_SWITCHER_SCROLL_ID: &str = "ardia-tab-switcher";

/// The sizes of the tab switcher (tokens.ts:103-125).
pub mod tab_switcher {
    use crate::ui::theme::{RadiusName, TypeSize, font, radius, space};

    /// The width of a card.
    pub const CARD: f32 = 168.0;
    /// The width-to-height ratio of a page shot.
    pub const SHOT_ASPECT: f32 = 1.6;
    pub const GAP: f32 = space::XS;
    pub const PAD: f32 = space::M;
    /// The height of the label row.
    pub const LABEL: f32 = 30.0;
    pub const LABEL_GAP: f32 = space::S;
    pub const LABEL_INSET: f32 = space::XXS;
    pub const CARD_INSET: f32 = space::XS;
    pub const WINDOW_MARGIN: f32 = 80.0;
    pub const PANEL_RADIUS: f32 = 18.0;
    /// The width of the ring of a focused card and of a card at rest.
    pub const RING: [f32; 2] = [2.0, 1.0];
    /// The size of the icon of a preview, of a label and of the globe.
    pub const ICON: [f32; 3] = [30.0, 13.0, 12.0];

    /// `radius.panel`.
    pub fn card_radius() -> f32 {
        radius(RadiusName::Panel)
    }

    /// `radius.tile`.
    pub fn preview_radius() -> f32 {
        radius(RadiusName::Tile)
    }

    /// `font.small.fontSize`.
    pub fn title_size() -> f32 {
        font(TypeSize::Small).size
    }
}

const TAB_SWITCHER_DARK: TabSwitcherColors = TabSwitcherColors {
    fill: Color {
        r: 0.01161224488,
        g: 0.01161224488,
        b: 0.0129830325,
        a: 242.0 / 255.0,
    }, // #1C1C1EF2
    focus_fill: alpha(ink::WHITE, 0.14), // rgba(255,255,255,0.14)
    rest_ring: alpha(ink::WHITE, 0.12),  // rgba(255,255,255,0.12)
    blank_fill: Color {
        r: 0.04231141135,
        g: 0.04231141135,
        b: 0.04518620297,
        a: 1.0,
    }, // #3A3A3C
    on_panel: alpha(ink::WHITE, 179.0 / 255.0), // #FFFFFFB3
    on_page: alpha(ink::BLACK, 166.0 / 255.0), // #000000A6
    on_dark: alpha(ink::WHITE, 179.0 / 255.0), // #FFFFFFB3
    title: ink::WHITE,                   // #FFFFFF
};

const TAB_SWITCHER_LIGHT: TabSwitcherColors = TabSwitcherColors {
    fill: Color {
        r: 0.8879231215,
        g: 0.8879231215,
        b: 0.9301108718,
        a: 242.0 / 255.0,
    }, // #F2F2F7F2
    focus_fill: alpha(ink::BLACK, 0.18), // rgba(0,0,0,0.18)
    rest_ring: alpha(ink::BLACK, 0.1),   // rgba(0,0,0,0.1)
    blank_fill: Color {
        r: 0.6375968456,
        g: 0.6375968456,
        b: 0.6724431515,
        a: 1.0,
    }, // #D1D1D6
    on_panel: alpha(ink::BLACK, 166.0 / 255.0), // #000000A6
    on_page: alpha(ink::BLACK, 166.0 / 255.0), // #000000A6
    on_dark: alpha(ink::WHITE, 179.0 / 255.0), // #FFFFFFB3
    title: alpha(ink::BLACK, 217.0 / 255.0), // #000000D9
};

/// The colours of the tab switcher (tokens.ts:127-147).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabSwitcherColors {
    pub fill: Color,
    pub focus_fill: Color,
    pub rest_ring: Color,
    pub blank_fill: Color,
    pub on_panel: Color,
    pub on_page: Color,
    pub on_dark: Color,
    pub title: Color,
}

/// The colours of the tab switcher in a mode (tokens.ts:149).
pub fn tab_switcher_colors(dark: bool) -> TabSwitcherColors {
    if dark {
        TAB_SWITCHER_DARK
    } else {
        TAB_SWITCHER_LIGHT
    }
}

/// The offset of the shadow of the selected row (tokens.ts:151).
pub const SELECTED_ROW_SHADOW_OFFSET: [f32; 2] = [0.0, 0.5];

/// The glow of a tile (tokens.ts:153).
pub mod tile_glow {
    pub const OPACITY_DARK: f32 = 0.15;
    pub const OPACITY_LIGHT: f32 = 0.12;
    pub const RADIUS: f32 = 1.5;
    pub const OFFSET: [f32; 2] = [0.0, 0.5];
}

/// The durations of the sidebar motion in milliseconds (tokens.ts:155). `LIVE_FOLD` is `duration.long` and `FOLD`
/// is `duration.base` (`ui/motion.ts:47-52`).
pub mod sidebar_motion {
    pub const LIVE_FOLD: f32 = 400.0;
    pub const FOLD: f32 = 150.0;
    pub const LIST_SLIDE: f32 = 140.0;
    pub const LIST_FADE: f32 = 100.0;
    pub const HOVER_CARD_FADE: f32 = 100.0;
}

/// The opacity of the title of a sleeping tab (tokens.ts:157).
pub const SLEEPING_TITLE_OPACITY: f32 = 0.6;

/// The gap that a split drop opens (tokens.ts:159).
pub const SPLIT_DROP_GAP: f32 = 14.0;

/// The spring of a split pane preview as `[response, damping]` (tokens.ts:161).
pub const SPLIT_PREVIEW: [f32; 2] = [0.1, 1.0];

/// The spring of the morph of a ghost tile as `[response, damping]` (tokens.ts:164).
pub const GHOST_TILE_MORPH: [f32; 2] = [0.1, 1.0];

/// The opacity of the pointer on a ghost row (tokens.ts:166).
pub const GHOST_ROW_POINTER: f32 = 0.37;
/// The opacity of a ghost over the profile row (tokens.ts:167).
pub const GHOST_OVER_PROFILES: f32 = 0.3;
/// The opacity of a ghost (tokens.ts:168).
pub const GHOST_OPACITY: f32 = 0.96;

/// The edge glow of a drop edge (tokens.ts:169-175). `FILL` and `FADE` are stops: a position and a value.
pub mod edge_glow {
    pub const WIDTH: f32 = 36.0;
    pub const IN_MS: f32 = 180.0;
    pub const OUT_MS: f32 = 150.0;
    pub const FILL: [[f32; 2]; 4] = [[0.0, 0.0], [0.2, 1.0], [0.8, 1.0], [1.0, 0.0]];
    pub const FADE: [[f32; 2]; 5] = [
        [0.0, 1.0],
        [0.15, 0.75],
        [0.35, 0.42],
        [0.6, 0.15],
        [1.0, 0.0],
    ];
}

/// The metrics of a tab row (tokens.ts:177-189).
pub mod tab_row {
    use crate::ui::theme::sidebar_points;

    pub const CONTENT_LEFT: f32 = 9.0;
    pub const TRAILING: f32 = 6.0;
    pub const TITLE_GAP: f32 = 5.0;
    pub const CLOSE_SLOT: f32 = 22.0;
    pub const RENAME_TEXT_OFFSET: f32 = 1.0;

    /// `sidebarPoints(18)`.
    pub fn title_height() -> f32 {
        sidebar_points(18.0)
    }

    /// `sidebarPoints(17)`.
    pub fn compact_title_height() -> f32 {
        sidebar_points(17.0)
    }
}

/// The sizes of the glyphs of a row (tokens.ts:191-207).
pub mod row_glyph {
    use crate::ui::theme::{sidebar_icon_size, sidebar_points};

    /// `sidebarIconSize(16)`: the box of an icon.
    pub fn box_size() -> f32 {
        sidebar_icon_size(16.0)
    }

    /// `sidebarPoints(12)`.
    pub fn symbol() -> f32 {
        sidebar_points(12.0)
    }

    /// `sidebarPoints(11)`.
    pub fn small() -> f32 {
        sidebar_points(11.0)
    }

    /// `sidebarPoints(13)`.
    pub fn plus() -> f32 {
        sidebar_points(13.0)
    }

    /// `sidebarPoints(18)`.
    pub fn wide() -> f32 {
        sidebar_points(18.0)
    }
}

/// The width of the rim of a tile (tokens.ts:209).
pub const TILE_RIM: f32 = 1.0;

/// The marks of the status of a tile (tokens.ts:210): the picture-in-picture mark, the speaker mark, the box of a
/// mark as `[width, height]`, and its inset from the corner of the tile as `[x, y]`.
pub mod tile_status {
    pub const PIP: f32 = 8.0;
    pub const SPEAKER: f32 = 9.5;
    pub const BOX: [f32; 2] = [14.0, 12.0];
    pub const INSET: [f32; 2] = [5.0, 4.0];
}

/// The away title of a row (tokens.ts:212). `PINNED_MAX_WIDTH` is the largest share of the row that the pinned
/// title takes; Ardia writes `"45%"`.
pub mod away_title {
    pub const SLASH_ALPHA: f32 = 0.45;
    pub const SLASH_GAP: f32 = 4.0;
    pub const PINNED_MAX_WIDTH: f32 = 0.45;
}

/// The type sizes of the sidebar (tokens.ts:216-223).
pub mod sidebar_type {
    use crate::ui::theme::{TypeSize, sidebar_font};

    /// `sidebarFont.body.fontSize`.
    pub fn title() -> f32 {
        sidebar_font(TypeSize::Body).size
    }

    /// `sidebarFont.small.fontSize`.
    pub fn compact() -> f32 {
        sidebar_font(TypeSize::Small).size
    }
}

/// A tab group colour (`state/browser/types.ts` `GroupColor`): one of the nine tints of [`GROUP_TINTS`], or
/// `None` for a group that has no colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupColor {
    Grey,
    Blue,
    Red,
    Yellow,
    Green,
    Pink,
    Purple,
    Cyan,
    Orange,
    /// The group has no colour.
    None,
}

/// The tint of each group colour, in the order of [`GroupColor`] without `None` (`state/groups/tokens.ts:6-16`).
const GROUP_TINTS: [Color; 9] = [
    Color {
        r: 0.2704977989,
        g: 0.2704977989,
        b: 0.291770637,
        a: 1.0,
    }, // #8E8E93 grey
    Color {
        r: 0.07227185369,
        g: 0.2663556039,
        b: 0.9215818644,
        a: 1.0,
    }, // #4C8DF6 blue
    Color {
        r: 0.7835378051,
        g: 0.08650045842,
        b: 0.07036009431,
        a: 1.0,
    }, // #E5534B red
    Color {
        r: 0.7681511641,
        g: 0.4507857859,
        b: 0.05286064744,
        a: 1.0,
    }, // #E3B341 yellow
    Color {
        r: 0.04970656708,
        g: 0.4341536462,
        b: 0.1499597877,
        a: 1.0,
    }, // #3FB06C green
    Color {
        r: 0.708375752,
        g: 0.1195384264,
        b: 0.3613067865,
        a: 1.0,
    }, // #DB61A2 pink
    Color {
        r: 0.327778101,
        g: 0.1499597877,
        b: 0.8713670969,
        a: 1.0,
    }, // #9B6CF0 purple
    Color {
        r: 0.03560131416,
        g: 0.4793201685,
        b: 0.5647115111,
        a: 1.0,
    }, // #35B8C6 cyan
    Color {
        r: 0.8549926281,
        g: 0.2307400554,
        b: 0.03433980793,
        a: 1.0,
    }, // #EE8434 orange
];

/// The tint of a group colour (tokens.ts:225-227): `None` for `None` and for a group without a colour.
pub fn group_tint(color: Option<GroupColor>) -> Option<Color> {
    match color? {
        GroupColor::None => None,
        tint => Some(GROUP_TINTS[tint as usize]),
    }
}

/// Whether a group draws its box when nothing is dragged over it (tokens.ts:229).
pub fn group_box_at_rest(color: Option<GroupColor>) -> bool {
    group_tint(color).is_some()
}

/// The fill and the stroke of the box of a group (tokens.ts:360-364).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupSurface {
    pub fill: Color,
    pub stroke: Color,
}

/// The surface of the box of a group: its tint at 0.16 and 0.30 for a coloured group, the token fill and stroke
/// for a group without a colour, and no box for `None`.
pub fn group_surface(color: Option<GroupColor>, tokens: &SidebarTokens) -> GroupSurface {
    if color == Some(GroupColor::None) {
        return GroupSurface {
            fill: Color::TRANSPARENT,
            stroke: Color::TRANSPARENT,
        };
    }
    match group_tint(color) {
        Some(tint) => GroupSurface {
            fill: with_alpha(tint, 0.16),
            stroke: with_alpha(tint, 0.3),
        },
        None => GroupSurface {
            fill: tokens.group_fill,
            stroke: tokens.group_stroke,
        },
    }
}

/// The outline of the folder of the neutral style, dark and light (tokens.ts:233).
const FOLDER_NEUTRAL: [&str; 2] = ["#FFFFFF", "#6E6E73"];

/// The lowest contrast of the outline of a folder on each backdrop (tokens.ts:235).
pub const FOLDER_OUTLINE_CONTRAST: f64 = 3.3;

/// The ink table of a side of a folder (tokens.ts:237-240). [`FOLDER_INK`]'s first entry is the light side.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FolderInk {
    outline_start: f64,
    outline_end: f64,
    outline_chroma: f64,
    pastel_chroma: f64,
    pastel_chroma_max: f64,
    face: f64,
    face_chroma: f64,
    face_chroma_max: f64,
    inside_top: f64,
    inside_bottom: f64,
}

const FOLDER_INK: [FolderInk; 2] = [
    FolderInk {
        outline_start: 0.62,
        outline_end: 0.2,
        outline_chroma: 1.0,
        pastel_chroma: 2.0,
        pastel_chroma_max: 0.1,
        face: 0.94,
        face_chroma: 0.6,
        face_chroma_max: 0.05,
        inside_top: 0.3,
        inside_bottom: 0.55,
    },
    FolderInk {
        outline_start: 0.8,
        outline_end: 0.98,
        outline_chroma: 0.75,
        pastel_chroma: 0.0,
        pastel_chroma_max: 0.0,
        face: 0.32,
        face_chroma: 0.5,
        face_chroma_max: 0.05,
        inside_top: 0.45,
        inside_bottom: 0.2,
    },
];

/// The lightness step of the search for an outline (tokens.ts:242).
const OUTLINE_STEP: f64 = 0.01;

/// A colour in LCH: lightness, chroma and hue in radians (tokens.ts:244).
struct Lch {
    l: f64,
    c: f64,
    h: f64,
}

/// `lch` (tokens.ts:246-249).
fn lch(color: &str) -> Lch {
    let [l, a, b] = oklab(&hex_color(color));
    Lch {
        l,
        c: a.hypot(b),
        h: b.atan2(a),
    }
}

/// `inGamut` (tokens.ts:251).
fn in_gamut(rgb: [f64; 3]) -> bool {
    rgb.iter().all(|v| *v >= -1e-4 && *v <= 1.0 + 1e-4)
}

/// `lchHex` (tokens.ts:253-264): the hex colour of an LCH colour at the largest chroma that is in the gamut.
fn lch_hex(Lch { l, c, h }: Lch) -> String {
    let at = |chroma: f64| from_oklab([l, chroma * h.cos(), chroma * h.sin()]);
    let (mut low, mut high) = (0.0, c);
    if in_gamut(at(c)) {
        low = c;
    } else {
        for _ in 0..16 {
            let mid = (low + high) / 2.0;
            if in_gamut(at(mid)) {
                low = mid
            } else {
                high = mid
            }
        }
    }
    to_hex(&at(low).map(|v| v.clamp(0.0, 1.0) * 255.0))
}

/// `worstContrast` (tokens.ts:266): the lowest contrast of a colour on the backdrops, or infinity when there is
/// none.
fn worst_contrast(color: &str, backdrops: &[String]) -> f64 {
    backdrops
        .iter()
        .map(|backdrop| contrast_ratio(color, backdrop))
        .fold(f64::INFINITY, f64::min)
}

/// An outline of a folder (tokens.ts:270): the side whose ink table it follows, the stroke, and its worst
/// contrast. `dark` is `false` for the light side.
struct FolderOutline {
    dark: bool,
    stroke: String,
    contrast: f64,
}

/// `outlineChroma` (tokens.ts:272-275).
fn outline_chroma(tint: &Lch, dark: bool) -> f64 {
    let ink = &FOLDER_INK[dark as usize];
    (tint.c * ink.outline_chroma).max((tint.c * ink.pastel_chroma).min(ink.pastel_chroma_max))
}

/// `outlineStart` (tokens.ts:277-278).
fn outline_start(tint: &Lch, dark: bool) -> f64 {
    if dark {
        tint.l.max(FOLDER_INK[1].outline_start)
    } else {
        tint.l.min(FOLDER_INK[0].outline_start)
    }
}

/// `folderOutline` (tokens.ts:280-295): the outline of a tint on one side. The lightness steps until the outline
/// meets the contrast or reaches the end of the side.
fn folder_outline(tint_hex: &str, dark: bool, backdrops: &[String]) -> FolderOutline {
    let ink = &FOLDER_INK[dark as usize];
    let tint = lch(tint_hex);
    let c = outline_chroma(&tint, dark);
    let start = outline_start(&tint, dark);
    let mut l = start;
    let mut stroke = if start == tint.l {
        to_hex(&parse_color(tint_hex)[..3])
    } else {
        lch_hex(Lch { l, c, h: tint.h })
    };
    let mut contrast = worst_contrast(&stroke, backdrops);
    while contrast < FOLDER_OUTLINE_CONTRAST
        && (if dark {
            l < ink.outline_end
        } else {
            l > ink.outline_end
        })
    {
        l += if dark { OUTLINE_STEP } else { -OUTLINE_STEP };
        stroke = lch_hex(Lch { l, c, h: tint.h });
        contrast = worst_contrast(&stroke, backdrops);
    }
    FolderOutline {
        dark,
        stroke,
        contrast,
    }
}

/// The lightness between the light face and the dark face (tokens.ts:297).
const FOLDER_FACE_SPLIT: f64 = (FOLDER_INK[0].outline_start + FOLDER_INK[1].outline_start) / 2.0;

/// `faceSideFor` (tokens.ts:299): `false` for the light side.
fn face_side_for(l: f64) -> bool {
    l >= FOLDER_FACE_SPLIT
}

/// `greys` (tokens.ts:301-309): each grey and its lightness.
fn greys() -> Vec<(String, f64)> {
    (0..256)
        .map(|v| {
            let hex = to_hex(&[v as f64, v as f64, v as f64]);
            let l = lch(&hex).l;
            (hex, l)
        })
        .collect()
}

/// `nearestLegibleOutline` (tokens.ts:311-329): the outline nearest in lightness to the start that meets the
/// contrast, or `None`.
fn nearest_legible_outline(
    tint_hex: &str,
    dark: bool,
    backdrops: &[String],
) -> Option<FolderOutline> {
    let tint = lch(tint_hex);
    let start = outline_start(&tint, dark);
    let c = outline_chroma(&tint, dark);
    let mut k = 1.0;
    while k * OUTLINE_STEP <= 1.0 {
        for l in [start - k * OUTLINE_STEP, start + k * OUTLINE_STEP] {
            if l < 0.0 || l > 1.0 {
                continue;
            }
            let stroke = lch_hex(Lch { l, c, h: tint.h });
            let contrast = worst_contrast(&stroke, backdrops);
            if contrast >= FOLDER_OUTLINE_CONTRAST {
                return Some(FolderOutline {
                    dark: face_side_for(l),
                    stroke,
                    contrast,
                });
            }
        }
        k += 1.0;
    }
    let mut by_distance = greys();
    by_distance.sort_by(|a, b| (a.1 - start).abs().total_cmp(&(b.1 - start).abs()));
    by_distance
        .into_iter()
        .map(|(hex, l)| FolderOutline {
            dark: face_side_for(l),
            contrast: worst_contrast(&hex, backdrops),
            stroke: hex,
        })
        .find(|outline| outline.contrast >= FOLDER_OUTLINE_CONTRAST)
}

/// `legibleFolderOutline` (tokens.ts:331-340).
fn legible_folder_outline(tint_hex: &str, dark: bool, backdrops: &[String]) -> FolderOutline {
    let preferred = folder_outline(tint_hex, dark, backdrops);
    if preferred.contrast >= FOLDER_OUTLINE_CONTRAST {
        return preferred;
    }
    let opposite = folder_outline(tint_hex, !dark, backdrops);
    if opposite.contrast >= FOLDER_OUTLINE_CONTRAST {
        return opposite;
    }
    if let Some(nearest) = nearest_legible_outline(tint_hex, dark, backdrops) {
        return nearest;
    }
    if opposite.contrast > preferred.contrast {
        opposite
    } else {
        preferred
    }
}

/// `neutralFolderPalette` (tokens.ts:342-347): the stroke, the face, the inside at the top and at the bottom.
fn neutral_folder_palette(dark: bool) -> [String; 4] {
    let tint = FOLDER_NEUTRAL[dark as usize];
    if dark {
        [
            mix("#FFFFFF", tint, 0.64),
            mix("#211E29", tint, 0.12),
            mix("#211E29", tint, 0.4),
            mix("#15121E", tint, 0.24),
        ]
    } else {
        [
            tint.to_owned(),
            mix("#FFFFFF", tint, 0.06),
            mix("#FFFFFF", tint, 0.34),
            mix("#FFFFFF", tint, 0.64),
        ]
    }
}

/// The colours of a folder icon (tokens.ts:349-358): the stroke, the face, and the inside of the face at the top
/// and at the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FolderPalette {
    pub stroke: Color,
    pub face: Color,
    pub inside_top: Color,
    pub inside_bottom: Color,
}

impl FolderPalette {
    fn from_hex([stroke, face, inside_top, inside_bottom]: [String; 4]) -> FolderPalette {
        FolderPalette {
            stroke: decode(&stroke),
            face: decode(&face),
            inside_top: decode(&inside_top),
            inside_bottom: decode(&inside_bottom),
        }
    }
}

/// The palette of a folder (tokens.ts:349-358). A folder takes the tint of its group, or the tint of the profile
/// when it has no group colour. With the `neutral` style and no group colour, it takes the fixed neutral palette.
/// `backdrops` are the colours that the folder draws on; the stroke meets [`FOLDER_OUTLINE_CONTRAST`] on each.
pub fn folder_palette(
    color: Option<GroupColor>,
    dark: bool,
    profile_tint: Color,
    style: FolderStyle,
    backdrops: &[Color],
) -> FolderPalette {
    let group_hex = group_tint(color).map(theme_hex);
    if group_hex.is_none() && style == FolderStyle::Neutral {
        return FolderPalette::from_hex(neutral_folder_palette(dark));
    }
    let tint_hex = group_hex.unwrap_or_else(|| theme_hex(profile_tint));
    let backdrops: Vec<String> = backdrops
        .iter()
        .map(|backdrop| theme_hex(*backdrop))
        .collect();
    let tint = lch(&tint_hex);
    let outline = legible_folder_outline(&tint_hex, dark, &backdrops);
    let ink = &FOLDER_INK[outline.dark as usize];
    let face = lch_hex(Lch {
        l: ink.face,
        c: (tint.c * ink.face_chroma).min(ink.face_chroma_max),
        h: tint.h,
    });
    FolderPalette::from_hex([
        outline.stroke.clone(),
        face.clone(),
        mix(&face, &outline.stroke, ink.inside_top),
        mix(&face, &outline.stroke, ink.inside_bottom),
    ])
}
