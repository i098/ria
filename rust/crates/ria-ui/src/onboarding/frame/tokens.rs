// Ported from ardia apps/browser/src/components/onboarding/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tokens of the onboarding: the light and dark colour sets, the card, the buttons, the motion lengths and
//! the type styles.
//!
//! Changes from Ardia:
//! - The colour set is a value that [`colors_of`] builds from the theme on each call; Ardia caches it per theme
//!   in a `WeakMap`. Rune decodes `#rrggbb` at run time, so the sets are tables of `(hex, alpha)` pairs.
//! - The type styles are functions, as `perLook` re-reads the look on each access.
//! - This file reads no step module: every onboarding step reads it.

use rune::{Color, TextStyle};

use crate::ui::motion::{duration, period};
use crate::ui::theme::look::{display, display_line_height, font, prose_line_height};
use crate::ui::theme::{RadiusName, ShadowLevel, Theme, TypeSize, ink, radius, space, tracking};

/// One colour of `tokens.ts`: an `#rrggbb` string and its alpha.
type Ink = (&'static str, f32);

fn color((hex, alpha): Ink) -> Color {
    rune::color::hex(hex)
        .unwrap_or_else(|| panic!("bad onboarding colour {hex}"))
        .alpha(alpha)
}

/// The theme-free part of a colour set (`dark` and `light`, tokens.ts:5-66), in field order.
struct Table {
    background: Ink,
    overlay: Ink,
    card: Ink,
    card_border: Ink,
    title: Ink,
    subtitle: Ink,
    body: Ink,
    footnote: Ink,
    steps: Ink,
    row: Ink,
    row_border: Ink,
    row_subtitle: Ink,
    primary: Ink,
    primary_hover: Ink,
    button: Ink,
    button_hover: Ink,
    button_text: Ink,
    outlined_hover: Ink,
    no_thanks_border: Ink,
    no_thanks_text: Ink,
    icon_container: Ink,
    preview: Ink,
    preview_border: Ink,
    progress_track: Ink,
    progress_fill: Ink,
    tour_scrim: Ink,
}

const W: &str = "#FFFFFF";
const B: &str = "#000000";

/// `dark` (tokens.ts:5-34).
const DARK: Table = Table {
    background: (B, 1.0),
    overlay: (B, 0.6),
    card: ("#161616", 1.0),
    card_border: (W, 0.3),
    title: (W, 1.0),
    subtitle: (W, 0.6),
    body: (W, 0.55),
    footnote: (W, 0.5),
    steps: (W, 0.3),
    row: (W, 0.08),
    row_border: (W, 0.16),
    row_subtitle: (W, 0.6),
    primary: (W, 0.85),
    primary_hover: (W, 0.9),
    button: (W, 0.08),
    button_hover: (W, 0.1),
    button_text: (W, 1.0),
    outlined_hover: (W, 0.03),
    no_thanks_border: (W, 0.2),
    no_thanks_text: (W, 0.5),
    icon_container: (W, 0.15),
    preview: (W, 0.04),
    preview_border: (W, 0.1),
    progress_track: (W, 0.12),
    progress_fill: ("#FDD023", 1.0),
    // #00000080
    tour_scrim: (B, 128.0 / 255.0),
};

/// `light` (tokens.ts:45-72).
const LIGHT: Table = Table {
    background: (W, 1.0),
    overlay: (W, 0.6),
    card: (W, 1.0),
    card_border: (B, 0.08),
    title: (B, 1.0),
    subtitle: (B, 0.53),
    body: (B, 0.55),
    footnote: (B, 0.5),
    steps: (B, 0.3),
    row: (B, 0.015),
    row_border: (B, 0.08),
    row_subtitle: (B, 0.6),
    primary: (B, 0.85),
    primary_hover: (B, 0.9),
    button: (B, 0.08),
    button_hover: (B, 0.1),
    button_text: (B, 1.0),
    outlined_hover: (B, 0.03),
    no_thanks_border: (B, 0.1),
    no_thanks_text: (B, 0.5),
    icon_container: (B, 0.03),
    preview: (B, 0.025),
    preview_border: (B, 0.07),
    progress_track: (B, 0.08),
    progress_fill: ("#FDD023", 1.0),
    // #0000004D
    tour_scrim: (B, 77.0 / 255.0),
};

/// `OnboardingColors` (tokens.ts:36-43): the set of the theme's mode plus six roles of the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnboardingColors {
    pub background: Color,
    pub overlay: Color,
    pub card: Color,
    pub card_border: Color,
    pub title: Color,
    pub subtitle: Color,
    pub body: Color,
    pub footnote: Color,
    pub steps: Color,
    pub row: Color,
    pub row_border: Color,
    pub row_subtitle: Color,
    pub primary: Color,
    pub primary_hover: Color,
    pub button: Color,
    pub button_hover: Color,
    pub button_text: Color,
    pub outlined_hover: Color,
    pub no_thanks_border: Color,
    pub no_thanks_text: Color,
    pub icon_container: Color,
    pub preview: Color,
    pub preview_border: Color,
    pub progress_track: Color,
    pub progress_fill: Color,
    pub tour_scrim: Color,
    pub primary_text: Color,
    pub separator: Color,
    pub checkbox: Color,
    pub checkbox_border: Color,
    pub checkbox_on: Color,
    pub checkmark: Color,
}

/// `onboardingColorsOf` (tokens.ts:76-91).
pub fn colors_of(theme: &Theme) -> OnboardingColors {
    let t = if theme.dark { &DARK } else { &LIGHT };
    OnboardingColors {
        background: color(t.background),
        overlay: color(t.overlay),
        card: color(t.card),
        card_border: color(t.card_border),
        title: color(t.title),
        subtitle: color(t.subtitle),
        body: color(t.body),
        footnote: color(t.footnote),
        steps: color(t.steps),
        row: color(t.row),
        row_border: color(t.row_border),
        row_subtitle: color(t.row_subtitle),
        primary: color(t.primary),
        primary_hover: color(t.primary_hover),
        button: color(t.button),
        button_hover: color(t.button_hover),
        button_text: color(t.button_text),
        outlined_hover: color(t.outlined_hover),
        no_thanks_border: color(t.no_thanks_border),
        no_thanks_text: color(t.no_thanks_text),
        icon_container: color(t.icon_container),
        preview: color(t.preview),
        preview_border: color(t.preview_border),
        progress_track: color(t.progress_track),
        progress_fill: color(t.progress_fill),
        tour_scrim: color(t.tour_scrim),
        primary_text: theme.on_primary,
        separator: theme.divider,
        checkbox: theme.ring_radio_fill,
        checkbox_border: theme.ring_radio_border,
        checkbox_on: theme.ring_radio_on,
        checkmark: theme.on_primary,
    }
}

/// `trafficLights` (tokens.ts:93).
pub const TRAFFIC_LIGHTS: [&str; 3] = ["#FF5F57", "#FEBC2E", "#28C840"];

/// `receiptStamp` (tokens.ts:95).
pub const RECEIPT_STAMP: &str = "#2F9E5B";

/// `tourRing` (tokens.ts:97): `#FFFFFFB3`.
pub fn tour_ring() -> Color {
    color((W, 179.0 / 255.0))
}

/// `onboardingCard` (tokens.ts:99): the radius of the card and its floating shadow.
pub mod onboarding_card {
    use super::*;

    pub fn radius() -> f32 {
        super::radius(RadiusName::Hero)
    }

    pub const SHADOW: ShadowLevel = ShadowLevel {
        color: ink::BLACK,
        opacity: Some((0.28, 0.28)),
        panel_share: None,
        radius: 40.0,
        offset: [0.0, 18.0],
    };
}

/// `onboardingButton` (tokens.ts:101).
pub mod onboarding_button {
    use super::space;

    pub const HEIGHT: f32 = 36.0;
    pub const PRIMARY_PAD: f32 = space::XXL;
    pub const SECONDARY_PAD: f32 = space::XL;
    pub const PRESS_SCALE: f32 = 0.98;
    pub const CIRCLE_PRESS_SCALE: f32 = 0.96;
    pub const DISABLED_OPACITY: f32 = 0.4;
}

/// `onboardingMotion` (tokens.ts:103-114), in milliseconds.
pub mod onboarding_motion {
    use super::{duration, period};

    pub const OVERLAY_IN: f32 = duration::SLOW;
    pub const OVERLAY_OUT: f32 = duration::LONG;
    pub const REVEAL: f32 = duration::LONG;
    pub const CHECK_MARK: f32 = duration::BASE;
    pub const MOCK_OVERLAY: f32 = duration::SLOW;
    pub const INTRO_SKIP: f32 = duration::SLOW;
    pub const TOUR_IN: f32 = duration::SLOW;
    pub const TOUR_OUT: f32 = duration::BASE;
    pub const TOUR_PULSE: f32 = period::PULSE;
    pub const SWATCH: f32 = duration::BASE;
}

/// `COMPACT_TITLE_LINE` (tokens.ts:116).
const COMPACT_TITLE_LINE: f32 = 28.0;

/// `onboardingType` (tokens.ts:118-147): each style reads the active look when it is called.
pub mod onboarding_type {
    use super::*;

    fn weighted(style: TextStyle, weight: f32) -> TextStyle {
        TextStyle { weight, ..style }
    }

    pub fn wordmark() -> TextStyle {
        weighted(display::WORDMARK, 200.0)
    }
    pub fn tagline() -> TextStyle {
        weighted(font(TypeSize::Large), 300.0)
    }
    pub fn step_title() -> TextStyle {
        weighted(display::large(), 300.0).lh(display_line_height())
    }
    pub fn step_title_compact() -> TextStyle {
        weighted(display::title(), 300.0).lh(COMPACT_TITLE_LINE)
    }
    pub fn step_subtitle() -> TextStyle {
        font(TypeSize::Body).lh(prose_line_height::body())
    }
    pub fn body_compact() -> TextStyle {
        font(TypeSize::Small)
    }
    pub fn postcard_hello() -> TextStyle {
        weighted(display::title(), 300.0).italic()
    }
    pub fn gallery_caption() -> TextStyle {
        weighted(font(TypeSize::Tiny), 500.0).lh(crate::ui::theme::line_height(TypeSize::Tiny))
    }
    pub fn receipt_small() -> TextStyle {
        font(TypeSize::Badge).tracking(tracking::CAPS)
    }
    pub fn receipt_stamp() -> TextStyle {
        weighted(font(TypeSize::Tiny), 700.0).tracking(tracking::WIDE)
    }
    pub fn coach_count() -> TextStyle {
        weighted(font(TypeSize::Tiny), 600.0).tracking(tracking::CAPS)
    }
    pub fn coach_title() -> TextStyle {
        weighted(font(TypeSize::Title), 600.0)
    }
}

/// `CONTENT_WIDTH` (tokens.ts:146).
pub const CONTENT_WIDTH: f32 = 368.0;

/// `TILE_WIDTH` (tokens.ts:148): four tiles with three gaps across the content.
pub const TILE_WIDTH: f32 = (CONTENT_WIDTH - space::M * 3.0) / 4.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::theme_for;

    #[test]
    fn each_mode_takes_its_set_and_the_theme_roles() {
        let dark = theme_for("plum:dark", None);
        let light = theme_for("plum:light", None);
        let (d, l) = (colors_of(&dark), colors_of(&light));
        assert_eq!(d.card, rune::color::hex("#161616").unwrap());
        assert_eq!(l.card, rune::color::hex("#FFFFFF").unwrap());
        assert!((d.overlay.a - 0.6).abs() < 1e-6 && (l.row.a - 0.015).abs() < 1e-6);
        assert_eq!(d.progress_fill, l.progress_fill);
        assert_eq!(
            (d.primary_text, d.separator),
            (dark.on_primary, dark.divider)
        );
        assert_eq!(TILE_WIDTH, 86.0);
    }
}
