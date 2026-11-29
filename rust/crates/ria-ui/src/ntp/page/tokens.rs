// Ported from ardia apps/browser/src/components/ntp/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tokens of the New Tab page and its cards: the dark and light card colours, the bar, the card, the
//! Personalize panel, the type roles, the postage stamp and the postcard palette. The cards issue reads this file.
//!
//! Changes from Ardia:
//! - Colours are `#rrggbbaa` strings that [`color`] decodes; `rgba(r,g,b,a)` values are written as hex.
//! - `NTP_BAR.border` is `StyleSheet.hairlineWidth`, which is [`hairline::PANEL`] in Ria.
//! - The type roles are functions, as `perLook` re-reads the look on each access.

use rune::{Color, TextStyle};

use crate::ui::motion::motion::SpringSpec;
use crate::ui::motion::{duration, springs};
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, display, font, hairline, radius, tracking, weight,
};

/// Decodes one colour of this file.
pub fn color(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or_else(|| panic!("bad New Tab colour {hex}"))
}

/// `NtpColors` (`tokens.ts:6-32`): `#rrggbbaa` strings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NtpColors {
    pub card_fill: &'static str,
    pub card_border: &'static str,
    pub card_shadow_opacity: f32,
    pub title: &'static str,
    pub body: &'static str,
    pub arrow: &'static str,
    pub badge: &'static str,
    pub badge_glyph: &'static str,
    pub postcard_tooltip: &'static str,
    pub release_notes_scrim: &'static str,
}

const DARK: NtpColors = NtpColors {
    card_fill: "#FFFFFF17",
    card_border: "#FFFFFF0A",
    card_shadow_opacity: 0.3,
    title: "#FFFFFFCC",
    body: "#FFFFFF99",
    arrow: "#FFFFFF99",
    badge: "#FFFFFF14",
    badge_glyph: "#FFFFFFCC",
    postcard_tooltip: "#FFFFFF2E",
    release_notes_scrim: "#0A0A0A59",
};

const LIGHT: NtpColors = NtpColors {
    card_fill: "#FFFFFF80",
    card_border: "#00000014",
    card_shadow_opacity: 0.1,
    title: "#000000CC",
    body: "#00000087",
    arrow: "#00000087",
    badge: "#0000000A",
    badge_glyph: "#000000B3",
    postcard_tooltip: "#000000CC",
    release_notes_scrim: "#FFFFFF59",
};

/// `useNtpColors` (`tokens.ts:34-36`).
pub fn ntp_colors(dark: bool) -> NtpColors {
    if dark { DARK } else { LIGHT }
}

/// `NtpShadow` (`tokens.ts:38`): React Native shadow props; `radius` is `shadowRadius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NtpShadow {
    pub color: Color,
    pub opacity: f32,
    pub radius: f32,
    pub offset: [f32; 2],
}

impl NtpShadow {
    /// The Rune shadow of these props: CSS blur is twice `shadowRadius`.
    pub fn rune(self) -> rune::Shadow {
        rune::Shadow {
            x: self.offset[0],
            y: self.offset[1],
            blur: 2.0 * self.radius,
            color: self.color.alpha(self.color.a * self.opacity),
            ..rune::Shadow::default()
        }
    }
}

/// `NTP_CARD` (`tokens.ts:40`).
pub mod ntp_card {
    pub const BORDER: f32 = 1.0;
}

/// `NTP_BAR` (`tokens.ts:42-50`).
pub mod ntp_bar {
    use super::{Color, NtpShadow, hairline};

    pub const RADIUS: f32 = 20.0;
    pub const BORDER: f32 = hairline::PANEL;
    pub const CONTENT_INSET: f32 = 0.5;
    pub const SHADOWS: [NtpShadow; 2] = [
        NtpShadow {
            color: Color::BLACK,
            opacity: 0.08,
            radius: 2.0,
            offset: [0.0, 0.5],
        },
        NtpShadow {
            color: Color::BLACK,
            opacity: 0.04,
            radius: 1.0,
            offset: [0.0, 2.0],
        },
    ];
}

/// `PERSONALIZE_PANEL` (`tokens.ts:52`).
pub mod personalize_panel {
    use super::{RadiusName, SpringSpec, springs};

    pub fn radius() -> f32 {
        super::radius(RadiusName::Sheet)
    }

    pub const SPRING: SpringSpec = springs::SMOOTH;
}

/// `ntpType` (`tokens.ts:54-72`).
pub mod ntp_type {
    use super::*;

    pub fn incognito_title() -> TextStyle {
        TextStyle {
            weight: weight(WeightName::Bold),
            ..display::large()
        }
    }

    pub fn release_date() -> TextStyle {
        TextStyle {
            weight: weight(WeightName::Semibold),
            tracking: tracking::WIDE,
            ..font(TypeSize::Caption)
        }
    }

    pub fn release_title() -> TextStyle {
        TextStyle {
            weight: 300.0,
            ..display::large()
        }
    }

    pub fn release_item_body() -> TextStyle {
        TextStyle {
            line_height: prose_line_height::small(),
            ..font(TypeSize::Small)
        }
    }

    pub fn artwork_version() -> TextStyle {
        TextStyle {
            weight: weight(WeightName::Bold),
            tracking: tracking::WIDE,
            ..font(TypeSize::Caption)
        }
    }

    /// `artworkTitle` sets only weight, style and tracking; the card gives the size.
    pub fn artwork_title(base: TextStyle) -> TextStyle {
        TextStyle {
            weight: 300.0,
            italic: true,
            tracking: tracking::TIGHT,
            ..base
        }
    }
}

/// `postageStamp` (`tokens.ts:74`).
pub mod postage_stamp {
    pub const DRAWN_RING: f32 = 80.0;
    pub const DRAWN_STROKE: f32 = 1.6;
    pub const FRAME_STROKE: f32 = 1.5;
}

/// `postcard` (`tokens.ts:76-98`): colours are `#rrggbbaa` strings, times are milliseconds.
pub mod postcard {
    use super::{Color, NtpShadow, SpringSpec, duration, springs};

    pub const PAPER: &str = "#FCFCFA";
    pub const INK: &str = "#1D1B1A";
    pub const INK_TERTIARY: &str = "#1D1B1A80";
    pub const INK_SECONDARY: &str = "#1D1B1AB3";
    pub const INK_BODY: &str = "#1D1B1A99";
    pub const INK_RULE: &str = "#1D1B1A14";
    pub const INK_STAMP_BORDER: &str = "#1D1B1A33";
    pub const INK_STAMP_RING: &str = "#1D1B1A59";
    pub const PAPER_BORDER: &str = "#00000014";
    pub const STAMP_FILL: &str = "#FFFFFF";
    pub const TOOLTIP_TEXT: &str = "#FFFFFFD9";
    pub const ARTWORK_VERSION: &str = "#FFFFFFCC";
    pub const ARTWORK_TITLE: &str = "#FFFFFF";
    pub const ARTWORK_LIGHT: &str = "#FFFFFF";
    pub const ARTWORK_DARK: &str = "#10121A";
    pub const CARD_SHADOW: NtpShadow = NtpShadow {
        color: Color::BLACK,
        opacity: 0.3,
        radius: 20.0,
        offset: [0.0, -6.0],
    };
    pub const PAGE_SHADOW: NtpShadow = NtpShadow {
        color: Color::BLACK,
        opacity: 0.3,
        radius: 40.0,
        offset: [0.0, 18.0],
    };
    pub const PAGE_SPRING: SpringSpec = springs::SMOOTH;
    pub const DROP_SPRING: SpringSpec = springs::SMOOTH;
    pub const TOOLTIP_IN: f32 = duration::FAST;
    pub const PAGE_CLOSE: f32 = duration::SLOW;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_decodes() {
        for set in [ntp_colors(true), ntp_colors(false)] {
            for hex in [
                set.card_fill,
                set.card_border,
                set.title,
                set.body,
                set.arrow,
                set.badge,
                set.badge_glyph,
                set.postcard_tooltip,
                set.release_notes_scrim,
            ] {
                color(hex);
            }
        }
    }
}
