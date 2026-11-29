// Ported from ardia apps/browser/src/components/omnibox/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sizes, type and colours of the command bar: the bar rows, the add chip, the go button, the scope chip, the
//! suggestion rows and the scope pulse.
//!
//! Changes from Ardia:
//! - A getter of Ardia (a value of the active look) is a function here: [`bar_type`], [`scope_chip_radius`],
//!   [`suggestion_radius`] and [`pulse_radius`].
//! - `SITE_BRAND_COLORS` keeps each colour as its `0xRRGGBB` number; [`brand_hex`] turns it into a colour.
//! - `SCOPE_PULSE.rise` and `.settle` are durations in milliseconds; their curves are [`PULSE_RISE_CURVE`] and
//!   [`PULSE_SETTLE_CURVE`].

use rune::{Color, TextStyle};

use super::chrome::BarVariant;
use crate::ui::motion::motion::Ease;
use crate::ui::motion::{curve, duration};
use crate::ui::theme::look::{RadiusName, TypeSize, font, radius};
use crate::ui::theme::tokens::{concentric, from_srgb, space};
use ria_state::shared::platform_chrome::PANEL_FIELD_LIFT;

/// `tokens.ts:5-8`: where the panel text starts, and the parts that place it.
pub const PANEL_TEXT_LEFT: f32 = 48.0;
const PANEL_ICON_LEFT: f32 = 21.0;
const FIELD_TEXT_INSET: f32 = 2.5;
const ICON_SLOT: f32 = 18.0;

/// The type of one text of the bar (`BAR_TYPE`, `tokens.ts:12-19`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarType {
    HeroField,
    FloatingField,
    PanelField,
    GoLabel,
    Scope,
    HeroScope,
}

/// `BAR_TYPE[kind]`: the type scale entry of the active look.
pub fn bar_type(kind: BarType) -> TextStyle {
    font(match kind {
        BarType::HeroField => TypeSize::Large,
        BarType::FloatingField => TypeSize::Title,
        BarType::PanelField => TypeSize::Body,
        BarType::GoLabel | BarType::Scope | BarType::HeroScope => TypeSize::Title,
    })
}

/// `BAR` (`tokens.ts:21-39`).
pub mod bar {
    pub const ICON_SLOT: f32 = super::ICON_SLOT;
    pub const LEADING_ICON: f32 = 15.0;
    /// `PANEL_FIELD_LIFT` of `lib/platformChrome.ts:28`, 0 on the Mac.
    pub const PANEL_FIELD_LIFT: f32 = super::PANEL_FIELD_LIFT as f32;

    pub mod panel {
        use super::super::*;
        pub const HEIGHT: f32 = 55.0;
        pub const HERO_HEIGHT: f32 = 60.0;
        pub const ICON_LEFT: f32 = PANEL_ICON_LEFT;
        pub const HERO_ICON_LEFT: f32 = 18.0;
        pub const RIGHT: f32 = 18.0;
        pub const HERO_GAP: f32 = space::M;
        pub const GAP: f32 = PANEL_TEXT_LEFT - FIELD_TEXT_INSET - PANEL_ICON_LEFT - ICON_SLOT;
    }

    pub mod dropdown {
        pub const HEIGHT: f32 = 44.0;
        pub const LEFT: f32 = 13.0;
        pub const RIGHT: f32 = 9.0;
        pub const GAP: f32 = 9.0;
    }

    pub mod site_controls {
        pub const GLYPH: f32 = 15.0;
    }

    pub mod bottom {
        use super::super::*;
        pub const LEFT: f32 = 14.0;
        pub const HERO_LEFT: f32 = 13.0;
        pub const RIGHT: f32 = 13.0;
        pub const HERO_RIGHT: f32 = 15.0;
        pub const HEIGHT: f32 = 52.0;
        pub const HERO_HEIGHT: f32 = 43.0;
        pub const HERO_BELOW: f32 = space::M;
        pub const MIC: f32 = 14.0;
    }
}

/// `ADD_CHIP` (`tokens.ts:41-51`).
pub mod add_chip {
    pub const HEIGHT: f32 = 32.0;
    pub const RADIUS: f32 = HEIGHT / 2.0;
    pub const BORDER: f32 = 1.0;
    pub const LEFT: f32 = 9.0;
    pub const RIGHT: f32 = 12.0;
    pub const GAP: f32 = 5.0;
    pub const GLYPH: f32 = 10.0;
    pub const GLYPH_BOX: f32 = 14.0;
    /// The most other open tabs that the add chip menu lists.
    pub const OTHER_TABS: usize = 12;
}

/// `GO_BUTTON` (`tokens.ts:53-65`).
pub mod go_button {
    use super::space;
    pub const BEFORE: f32 = space::M;
    pub const MIN_WIDTH: f32 = 99.0;
    pub const HEIGHT: f32 = 32.0;
    pub const PAD_X: f32 = space::XL;
    pub const RADIUS: f32 = HEIGHT / 2.0;
    pub const HOVER_OPACITY: f32 = 0.9;
    pub const PRESSED_OPACITY: f32 = 0.78;
    pub const GAP: f32 = space::S;
    pub const GLYPH: f32 = 11.0;
    pub const GLYPH_BOX: f32 = 14.0;
    /// `glyphAlpha: "99"`: the hex alpha that Ardia appends to the label colour.
    pub const GLYPH_ALPHA: f32 = 0x99 as f32 / 255.0;
}

/// `SCOPE_CHIP` (`tokens.ts:67-76`).
pub mod scope_chip {
    use super::space;
    pub const HEIGHT: f32 = 26.0;
    pub const HERO_HEIGHT: f32 = 28.0;
    pub const LEFT: f32 = 7.0;
    pub const RIGHT: f32 = 9.0;
    pub const GAP: f32 = space::S;
    pub const FAVICON: f32 = 14.0;
    pub const MAX_WIDTH: f32 = 220.0;
}

/// `SCOPE_CHIP.radius`: `radius.tile` of the active look.
pub fn scope_chip_radius() -> f32 {
    radius(RadiusName::Tile)
}

/// `SUGGESTION` (`tokens.ts:78-92`).
pub mod suggestion {
    use super::space;
    pub const LIST_X: f32 = 8.0;
    pub const DROPDOWN_LIST_X: f32 = space::S;
    pub const LIST_BELOW: f32 = space::XXS;
    pub const DROPDOWN_LIST_BELOW: f32 = space::S;
    pub const HEIGHT: f32 = 36.0;
    pub const GAP_Y: f32 = 2.0;
    pub const PAD_X: f32 = 13.0;
    pub const GAP: f32 = 11.0;
    pub const ICON: f32 = 13.0;
    pub const CALC_ICON: f32 = 14.0;
    pub const ICON_BOX: f32 = 16.0;
}

/// `SUGGESTION.radius`: `radius.tile` of the active look.
pub fn suggestion_radius() -> f32 {
    radius(RadiusName::Tile)
}

/// `SELECTED_SUGGESTION_ALPHA` (`tokens.ts:94`): `(dark, light)`.
pub const SELECTED_SUGGESTION_ALPHA: (f32, f32) = (0.56, 0.3);

/// `SCOPE_PULSE` (`tokens.ts:96-107`).
pub mod pulse {
    use super::duration;
    /// `(dark, light)` alphas of the fill and of the ring.
    pub const FILL: (f32, f32) = (0.28, 0.2);
    pub const RING: (f32, f32) = (0.55, 0.45);
    pub const RING_WIDTH: f32 = 1.0;
    pub const REST: f32 = 0.25;
    pub const RISE_MS: f32 = duration::FAST;
    pub const SETTLE_MS: f32 = duration::LONG;
    pub const WAIT_FOR_COLOR_MS: f32 = duration::BASE;
    /// The luminance band of the ink, `[low, high]`, in the dark and in the light theme.
    pub const LUMINANCE_DARK: [f32; 2] = [0.16, 0.6];
    pub const LUMINANCE_LIGHT: [f32; 2] = [0.06, 0.3];
    pub const NEUTRAL_BELOW_SATURATION: f32 = 0.16;
}

/// The curves of the two legs of the pulse in (`SCOPE_PULSE.rise`, `.settle`).
pub const PULSE_RISE_CURVE: Ease = curve::ENTER;
pub const PULSE_SETTLE_CURVE: Ease = curve::MOVE;

/// `SCOPE_PULSE.radius[shape]` (`tokens.ts:10`): `hero` for the panel, `hero` made concentric for the hero bar,
/// `panel` for the sidebar.
pub fn pulse_radius(shape: BarVariant) -> f32 {
    match shape {
        BarVariant::Panel => radius(RadiusName::Hero),
        BarVariant::Hero => concentric(radius(RadiusName::Hero), 0.5),
        BarVariant::Sidebar => radius(RadiusName::Panel),
    }
}

/// `SITE_BRAND_COLORS` (`tokens.ts:109-142`): the brand colour of a host.
pub const SITE_BRAND_COLORS: &[(&str, u32)] = &[
    ("youtube.com", 0xFF0000),
    ("google.com", 0x4285F4),
    ("maps.google.com", 0x34A853),
    ("drive.google.com", 0x1FA463),
    ("mail.google.com", 0xEA4335),
    ("translate.google.com", 0x4285F4),
    ("bing.com", 0x008373),
    ("duckduckgo.com", 0xDE5833),
    ("perplexity.ai", 0x20808D),
    ("chatgpt.com", 0x10A37F),
    ("ecosia.org", 0x36ACB8),
    ("search.brave.com", 0xFB542B),
    ("kagi.com", 0xFFB319),
    ("startpage.com", 0x6573FF),
    ("search.yahoo.com", 0x6001D2),
    ("baidu.com", 0x2932E1),
    ("yandex.com", 0xFC3F1D),
    ("wikipedia.org", 0x000000),
    ("github.com", 0x181717),
    ("amazon.com", 0xFF9900),
    ("reddit.com", 0xFF4500),
    ("x.com", 0x000000),
    ("twitter.com", 0x000000),
    ("stackoverflow.com", 0xF48024),
    ("npmjs.com", 0xCB3837),
    ("imdb.com", 0xF5C518),
    ("open.spotify.com", 0x1DB954),
    ("linkedin.com", 0x0A66C2),
    ("ebay.com", 0xE53238),
    ("pinterest.com", 0xE60023),
    ("news.ycombinator.com", 0xFF6600),
    ("developer.mozilla.org", 0x000000),
    ("figma.com", 0xA259FF),
    ("notion.so", 0x000000),
    ("apps.apple.com", 0x0D96F6),
];

/// An opaque colour from its `0xRRGGBB` number.
pub fn brand_hex(rgb: u32) -> Color {
    let channel = |shift: u32| ((rgb >> shift) & 0xFF) as f32;
    from_srgb([channel(16), channel(8), channel(0)], 1.0)
}
