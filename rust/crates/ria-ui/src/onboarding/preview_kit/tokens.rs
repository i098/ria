// Ported from ardia apps/browser/src/components/onboarding/previews/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tokens of the preview drawing kit: scene lengths, mock motion, mock shadows, sample tints, mock page ink
//! and the style stage.
//!
//! Changes from Ardia:
//! - Colours stay as the `#rrggbb` strings of Ardia; [`hx`] decodes one at draw time, because Rune decodes sRGB
//!   to linear and that is not a `const fn`. An `rgba()` ink of Ardia is an [`Ink`]: a string and an alpha.
//! - The few values that Ardia reads from the omnibox, New Tab and onboarding tokens are in [`borrowed`].

use rune::Color;

use crate::ui::motion::motion::Ease;
use crate::ui::motion::{curve, duration};
use crate::ui::theme::{ShadowLevel, with_alpha};

/// A colour of Ardia as `#rrggbb` or `#rrggbbaa`, decoded to a Rune colour.
pub fn hx(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or_else(|| panic!("bad preview colour {hex}"))
}

/// A light and a dark value, in that order (`pick` of `look.ts` takes index 1 in dark).
pub type Pair<T> = [T; 2];

/// An `rgba()` ink of Ardia: an opaque colour and an alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink(pub &'static str, pub f32);

impl Ink {
    pub fn color(self) -> Color {
        with_alpha(hx(self.0), self.1)
    }
}

/// `sceneMs` (tokens.ts:4-19): the length of each preview scene, in ms.
pub mod scene_ms {
    pub const TABS: f32 = 1200.0;
    pub const ADDRESS: f32 = 1100.0;
    pub const COMMAND_BAR: f32 = 1200.0;
    pub const NEW_TAB: f32 = 1300.0;
    pub const NEW_TAB_POSITION: f32 = 1100.0;
    pub const TIDY: f32 = 1500.0;
    pub const QUIT: f32 = 1500.0;
    pub const WINDOWS: f32 = 1400.0;
    pub const APPEARANCE: f32 = 1200.0;
    pub const STYLE: f32 = 1300.0;
    pub const SITE_COLOR: f32 = 1300.0;
    pub const BLOCK: f32 = 1300.0;
    pub const LINKS: f32 = 1500.0;
    pub const AUTO_BADGE: f32 = 900.0;
}

/// One motion of the mock window: a length in ms and a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MockMotion {
    pub duration: f32,
    pub easing: Ease,
}

/// `mockMotion` (tokens.ts:21-25).
pub mod mock_motion {
    use super::{MockMotion, curve, duration};

    pub const MOVE: MockMotion = MockMotion {
        duration: duration::LONG,
        easing: curve::ENTER,
    };
    pub const FADE: MockMotion = MockMotion {
        duration: duration::LONG,
        easing: curve::ENTER,
    };
    pub const FOCUS: MockMotion = MockMotion {
        duration: duration::SLOW,
        easing: curve::ENTER,
    };
}

const fn mock_shadow(dark: f32, light: f32, radius: f32, offset: [f32; 2]) -> ShadowLevel {
    ShadowLevel {
        color: Color::BLACK,
        opacity: Some((dark, light)),
        panel_share: None,
        radius,
        offset,
    }
}

/// `mockShadow` (tokens.ts:27-31).
pub mod mock_shadow {
    use super::{ShadowLevel, mock_shadow};

    pub const WINDOW: ShadowLevel = mock_shadow(0.55, 0.22, 22.0, [0.0, 10.0]);
    pub const LENS: ShadowLevel = mock_shadow(0.5, 0.18, 18.0, [0.0, 6.0]);
    pub const BANNER: ShadowLevel = mock_shadow(0.5, 0.14, 16.0, [0.0, 4.0]);
}

/// `mockArt` (tokens.ts:33).
pub const MOCK_ART_BLOB_RADIUS: f32 = 80.0;

/// `mockNtp` (tokens.ts:35).
pub mod mock_ntp {
    pub const BAR_TOP: f32 = 120.0;
    pub const BAR_MAX_WIDTH: f32 = 520.0;
}

/// `tabTints` (tokens.ts:37-47).
pub mod tab_tints {
    pub const NOTES: &str = "#4E8A5B";
    pub const MAIL: &str = "#3A7BEA";
    pub const MAPS: &str = "#E8664A";
    pub const DOCS: &str = "#7C6BD6";
    pub const MUSIC: &str = "#E0457B";
    pub const COOKING: &str = "#E3A21A";
    pub const GITHUB: &str = "#24292F";
    pub const NEW_TAB: &str = "#8E8E93";
    pub const BLANK: &str = "#A1A1A6";
}

/// The colours of one sample article (`articleTints`, tokens.ts:49-66), each a light and dark pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArticleTints {
    pub band: Pair<&'static str>,
    pub sky: Pair<&'static str>,
    pub sun: Pair<&'static str>,
    pub far: Pair<&'static str>,
    pub near: Pair<&'static str>,
    pub sea: Pair<&'static str>,
}

/// `articleTints` (tokens.ts:49-66).
pub mod article_tints {
    use super::ArticleTints;

    pub const NOTES: ArticleTints = ArticleTints {
        band: ["#E6EEE3", "#1E2722"],
        sky: ["#CFE2EC", "#2A3946"],
        sun: ["#F6D58C", "#CDAE63"],
        far: ["#A8C8A2", "#3E5A45"],
        near: ["#7DAA83", "#2F4839"],
        sea: ["#9CC3D4", "#2D4A59"],
    };
    pub const TRIP: ArticleTints = ArticleTints {
        band: ["#E5ECF6", "#1C2330"],
        sky: ["#F4D9C2", "#4A3439"],
        sun: ["#F2A86A", "#C77F4B"],
        far: ["#E7B9A0", "#5B4044"],
        near: ["#C98F7A", "#43303A"],
        sea: ["#B7CFE0", "#2C3E52"],
    };
}

/// The page and ink of the mock page in one mode (`mockPage`, tokens.ts:68-71).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MockPage {
    pub page: &'static str,
    pub ink: &'static str,
    pub ink_dim: Ink,
    pub ink_faint: Ink,
}

/// `mockPage` (tokens.ts:68-71), light then dark.
pub const MOCK_PAGE: Pair<MockPage> = [
    MockPage {
        page: "#FFFFFF",
        ink: "#1D1D1F",
        ink_dim: Ink("#1D1D1F", 0.62),
        ink_faint: Ink("#1D1D1F", 0.42),
    },
    MockPage {
        page: "#161718",
        ink: "#ECECEE",
        ink_dim: Ink("#ECECEE", 0.62),
        ink_faint: Ink("#ECECEE", 0.4),
    },
];

/// `mockInk` (tokens.ts:73-94). Pairs are light then dark.
pub mod mock_ink {
    use super::{Ink, Pair};

    pub const LIGHTS_RIM: Ink = Ink("#000000", 0.14);
    pub const GLYPH_ON_TINT: &str = "#FFFFFF";
    pub const CURSOR_RIM: &str = "#FFFFFF";
    pub const CURSOR: &str = "#111111";
    pub const MOON: &str = "#C7CCE6";
    pub const SUN: &str = "#E3A21A";
    pub const PRESS_FLASH: Ink = Ink("#000000", 0.12);
    pub const WINDOW_EDGE: Pair<&str> = ["#0000002A", "#FFFFFF2E"];
    pub const APP_WINDOW_EDGE: Pair<&str> = ["#0000001F", "#FFFFFF26"];
    pub const FRAME_EDGE: Pair<&str> = ["#00000026", "#FFFFFF33"];
    /// The top and bottom of the desktop, in light and in dark.
    pub const DESKTOP: Pair<[&str; 2]> = [["#D9DCE4", "#C4C9D6"], ["#1C1D22", "#2B2D35"]];
    pub const CHAT: Pair<&str> = ["#FFFFFF", "#1E1E1E"];
    pub const BUBBLE_MINE: &str = "#2F7BF6";
    pub const BUBBLE_MINE_TEXT: &str = "#FFFFFF";
    pub const BUBBLE: Pair<&str> = ["#E9E9EB", "#3A3A3C"];
    pub const AD_FILL: Pair<&str> = ["#F6F1DE", "#2A2719"];
    pub const AD_BORDER: Pair<&str> = ["#E2D6A8", "#5A5130"];
    pub const AD_LABEL: Pair<&str> = ["#9C8A45", "#B9A867"];
}

/// The scenic backdrop of the style stage in one mode (`styleScene`, tokens.ts:96-99).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StyleScene {
    pub sky_top: &'static str,
    pub sky_bottom: &'static str,
    pub sun: &'static str,
    pub far: &'static str,
    pub near: &'static str,
    pub sea: &'static str,
    pub glint: &'static str,
}

/// `styleScene` (tokens.ts:96-99), light then dark.
pub const STYLE_SCENE: Pair<StyleScene> = [
    StyleScene {
        sky_top: "#6EC1F2",
        sky_bottom: "#F7CDB2",
        sun: "#FFB627",
        far: "#5DBF8C",
        near: "#2C9867",
        sea: "#2F95DB",
        glint: "#BDE6FF",
    },
    StyleScene {
        sky_top: "#0F1A2C",
        sky_bottom: "#34506E",
        sun: "#FFB03B",
        far: "#2F8C78",
        near: "#1D5E50",
        sea: "#2468B4",
        glint: "#7FB4F0",
    },
];

/// `styleSceneMs.sunLeg` (tokens.ts:101): one sweep of the sun across the stage, in ms.
pub const SUN_LEG_MS: f32 = 6500.0;

/// `styleStage` (tokens.ts:103-107).
pub mod style_stage {
    pub mod tiles {
        pub const TOP: f32 = 50.0;
        pub const H: f32 = 84.0;
        pub const GAP: f32 = 14.0;
        pub const COUNT: usize = 3;
        pub const RADIUS: f32 = 18.0;
        pub const ICON: f32 = 30.0;
    }
    pub mod field {
        pub const TOP: f32 = 156.0;
        pub const H: f32 = 52.0;
        pub const RADIUS: f32 = 16.0;
    }
    pub mod buttons {
        pub const TOP: f32 = 232.0;
        pub const SIZE: f32 = 50.0;
        pub const GAP: f32 = 12.0;
    }
}

/// The values the kit reads from tokens of other Ardia modules that Ria has not ported yet.
/// shortcut: copied here with their source lines; move each read to the owning module when its issue lands.
pub mod borrowed {
    /// `SUGGESTION` (`omnibox/tokens.ts:76-88`).
    pub mod suggestion {
        pub const HEIGHT: f32 = 36.0;
        pub const PAD_X: f32 = 13.0;
        pub const GAP: f32 = 11.0;
        pub const ICON: f32 = 13.0;
        pub const ICON_BOX: f32 = 16.0;
    }
    /// `BAR.bottom` (`omnibox/tokens.ts:36`): the hero bar of the New Tab page.
    pub mod bar_bottom {
        pub const HERO_LEFT: f32 = 13.0;
        pub const HERO_RIGHT: f32 = 15.0;
        pub const HERO_HEIGHT: f32 = 43.0;
    }
    /// `NTP_BAR.radius` (`ntp/tokens.ts:43`).
    pub const NTP_BAR_RADIUS: f32 = 20.0;
    /// `trafficLights` (`onboarding/tokens.ts:90`): close, minimize and zoom.
    pub const TRAFFIC_LIGHTS: [&str; 3] = ["#FF5F57", "#FEBC2E", "#28C840"];
}
