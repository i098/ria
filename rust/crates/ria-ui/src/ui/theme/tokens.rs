// Ported from ardia apps/browser/src/components/ui/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The design tokens: ink, colour roles, profile colours, space, tracking, shadows, and the sizes of the small
//! kit parts. The type scale, the weights and the radii come from the look and are in [`super::look`].
//!
//! Changes from Ardia:
//! - A colour is a Rune [`Color`] in linear sRGB, decoded at port time. Ardia's `mix`, `over`, `luminance` and
//!   `contrastRatio` (`lib/color.ts`) work on sRGB channels of 0 to 255, so [`mix`], [`over`], [`luminance`] and
//!   [`contrast_ratio`] here convert to that space first and keep Ardia's results.
//! - `display.title`, `display.large` and `display.code` are functions of the look (`withFace`, `withMono`), and
//!   `TOOLTIP.radius` is a function too, because the radius and the font family come from the active look.

use rune::Color;

pub use super::roles::ColorRoles;
use super::roles::{DARK_ROLES, LIGHT_ROLES};

/// `color` with another alpha (tokens.ts:8-11).
pub fn with_alpha(mut color: Color, alpha: f32) -> Color {
    color.a = alpha;
    color
}

/// Ardia `toHex` of the three colour channels, with the alpha as a fourth byte when it is not 1. Uppercase, as
/// Ardia writes it; `Color::hex` of Rune writes lowercase and always eight digits.
pub fn hex(color: Color) -> String {
    let [r, g, b] = srgb(color);
    let c = |v: f32| format!("{:02X}", v.round().clamp(0.0, 255.0) as u8);
    let body = format!("#{}{}{}", c(r), c(g), c(b));
    if color.a == 1.0 {
        body
    } else {
        format!("{body}{}", c(color.a * 255.0))
    }
}

fn decode(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn encode(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// A colour from sRGB channels of 0 to 255, the form of every Ardia colour string.
pub(crate) fn from_srgb(rgb: [f32; 3], a: f32) -> Color {
    Color {
        r: decode(rgb[0] / 255.0),
        g: decode(rgb[1] / 255.0),
        b: decode(rgb[2] / 255.0),
        a,
    }
}

/// The sRGB channels of a colour, 0 to 255, rounded as Ardia's `toHex` rounds them.
pub(crate) fn srgb(color: Color) -> [f32; 3] {
    [color.r, color.g, color.b].map(|c| encode(c) * 255.0)
}

fn channels(color: Color) -> [f32; 4] {
    let [r, g, b] = srgb(color);
    [r, g, b, color.a]
}

/// `t` of the way from `a` to `b` (`lib/color.ts` `mix`), in sRGB channels, rounded to whole channels as Ardia
/// rounds them.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let (from, to) = (channels(a), channels(b));
    let rgb = [0, 1, 2].map(|i| (from[i] + (to[i] - from[i]) * t).round());
    from_srgb(rgb, 1.0)
}

/// `top` with its alpha over `under` (`lib/color.ts` `over`), rounded to whole channels.
pub fn over(top: Color, under: Color) -> Color {
    let (t, u) = (channels(top), channels(under));
    from_srgb(
        [0, 1, 2].map(|i| (t[3] * t[i] + (1.0 - t[3]) * u[i]).round()),
        1.0,
    )
}

/// The WCAG relative luminance of an opaque colour (`lib/color.ts` `luminance`), which uses the sRGB channels as
/// Ardia's hex strings give them. Returns 0 for a colour with alpha, as Ardia returns 0 for a non-hex colour.
pub fn luminance(color: Color) -> f32 {
    let c = |v: f32| {
        let s = v / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = srgb(color).map(|v| v.round());
    0.2126 * c(r) + 0.7152 * c(g) + 0.0722 * c(b)
}

/// `lib/color.ts` `contrastRatio`.
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `lib/color.ts` `isLight`: white text reads better on the colour than black text.
pub fn is_light(color: Color) -> bool {
    let l = luminance(color);
    1.05 / (l + 0.05) < (l + 0.05) / 0.05
}

pub mod ink {
    use rune::Color;

    pub const WHITE: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    }; // #FFFFFF
    pub const BLACK: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    }; // #000000
    pub const CLEAR: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    }; // #00000000
    pub const NEUTRAL_GREY: Color = Color {
        r: 0.2158605,
        g: 0.2158605,
        b: 0.2158605,
        a: 0.6509804,
    }; // #808080A6
}

/// The alpha of each ink when the high-contrast text setting is on (tokens.ts:15).
pub mod high_contrast_ink {
    pub const TAB: f32 = 1.0;
    pub const ICON: f32 = 1.0;
    pub const PLACEHOLDER: f32 = 0.82;
    pub const SECONDARY: f32 = 0.82;
    pub const TERTIARY: f32 = 0.7;
}

pub use super::roles::{DARK_ROLES as DARK, LIGHT_ROLES as LIGHT};

/// The roles of a mode (tokens.ts:217 `colorRoles`).
pub fn color_roles(dark: bool) -> ColorRoles {
    if dark { DARK_ROLES } else { LIGHT_ROLES }
}

/// The close button over page art, where the theme roles do not show (tokens.ts:221).
pub mod close_on_art {
    use rune::Color;

    pub const REST: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.1,
    }; // rgba(255,255,255,0.1)
    pub const HOVER: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.2,
    }; // rgba(255,255,255,0.2)
    pub const PRESSED: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.3,
    }; // rgba(255,255,255,0.3)
    pub const GLYPH: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.54901963,
    }; // #FFFFFF8C
}

/// The selected-tab fill of a custom profile colour (tokens.ts:223).
pub mod arc_selected_fill {
    use rune::Color;

    pub const DARK: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.24,
    }; // rgba(255,255,255,0.24)
    pub const LIGHT: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.8,
    }; // rgba(255,255,255,0.8)
}

/// The toolbar ink over a site colour (tokens.ts:225-229).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SiteToolbarRoles {
    pub text: Color,
    pub secondary: Color,
    pub icon: Color,
    pub icon_disabled: Color,
    pub hover: Color,
    pub pressed: Color,
    pub pill: Color,
    pub divider: Color,
}

/// `siteToolbarRoles` (tokens.ts:231-257): `on_light` over a light site colour, `on_dark` over a dark one.
pub mod site_toolbar_roles {
    use super::SiteToolbarRoles;
    use rune::Color;

    pub const ON_LIGHT: SiteToolbarRoles = SiteToolbarRoles {
        text: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.9019608,
        }, // #000000E6
        secondary: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.5019608,
        }, // #00000080
        icon: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.7764706,
        }, // #000000C6
        icon_disabled: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.2509804,
        }, // #00000040
        hover: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.07,
        }, // rgba(0,0,0,0.07)
        pressed: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.12,
        }, // rgba(0,0,0,0.12)
        pill: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.06,
        }, // rgba(0,0,0,0.06)
        divider: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.1,
        }, // rgba(0,0,0,0.1)
    };

    pub const ON_DARK: SiteToolbarRoles = SiteToolbarRoles {
        text: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }, // #FFFFFF
        secondary: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.6,
        }, // #FFFFFF99
        icon: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.8509804,
        }, // #FFFFFFD9
        icon_disabled: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.3019608,
        }, // #FFFFFF4D
        hover: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.14,
        }, // rgba(255,255,255,0.14)
        pressed: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.22,
        }, // rgba(255,255,255,0.22)
        pill: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.1,
        }, // rgba(255,255,255,0.1)
        divider: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.12,
        }, // rgba(255,255,255,0.12)
    };
}

/// The nine profile colours, in the order the picker draws them (tokens.ts:268-278).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProfileColor {
    Plum,
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Green,
    Neutral,
}

/// The colours of one profile colour (tokens.ts:260-266 `ProfileColorSpec`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfileColorSpec {
    pub name: &'static str,
    pub swatch: Color,
    /// The name of the shader area-light palette (`@ardia/shaders` `AreaLightPalette`); `None` for neutral.
    pub palette: Option<&'static str>,
    pub power_up: Option<Color>,
    pub tint: Option<Color>,
    pub action: Option<Color>,
}

const fn c(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}

/// `PROFILE_COLORS`, by [`ProfileColor`].
pub fn profile_color_spec(color: ProfileColor) -> ProfileColorSpec {
    let (name, swatch, palette, power_up, tint, action) = match color {
        ProfileColor::Plum => (
            "Plum",
            c(0.5271151, 0.19461784, 0.31398872),
            Some("pink"),
            Some(c(0.462077, 0.09084171, 0.14702727)),
            Some(c(0.4452012, 0.104616486, 0.14702727)),
            Some(c(0.7230551, 0.25015828, 0.3277781)),
        ),
        ProfileColor::Blue => (
            "Blue",
            c(0.061246052, 0.28314874, 0.54572445),
            Some("blue"),
            None,
            None,
            None,
        ),
        ProfileColor::Purple => (
            "Purple",
            c(0.18782078, 0.17144111, 0.4286905),
            Some("purple"),
            None,
            None,
            None,
        ),
        ProfileColor::Pink => (
            "Pink",
            c(0.65140563, 0.19806932, 0.25818285),
            Some("pink"),
            None,
            None,
            None,
        ),
        ProfileColor::Red => (
            "Red",
            c(0.5332764, 0.09530747, 0.107023105),
            Some("red"),
            None,
            None,
            None,
        ),
        ProfileColor::Orange => (
            "Orange",
            c(0.6866853, 0.1682694, 0.06662594),
            Some("orange"),
            None,
            None,
            None,
        ),
        ProfileColor::Yellow => (
            "Yellow",
            c(0.76815116, 0.4125426, 0.039546236),
            Some("yellow"),
            None,
            None,
            None,
        ),
        ProfileColor::Green => (
            "Green",
            c(0.048171826, 0.45641103, 0.25015828),
            Some("green"),
            None,
            None,
            None,
        ),
        ProfileColor::Neutral => (
            "Neutral",
            c(0.2704978, 0.2704978, 0.29177064),
            None,
            None,
            None,
            None,
        ),
    };
    ProfileColorSpec {
        name,
        swatch,
        palette,
        power_up,
        tint,
        action,
    }
}

/// The profile colours in the order the picker draws them.
pub const PROFILE_COLORS: [ProfileColor; 9] = [
    ProfileColor::Plum,
    ProfileColor::Blue,
    ProfileColor::Purple,
    ProfileColor::Pink,
    ProfileColor::Red,
    ProfileColor::Orange,
    ProfileColor::Yellow,
    ProfileColor::Green,
    ProfileColor::Neutral,
];

/// The window tint of an incognito window (tokens.ts:285).
pub const INCOGNITO_TINT: Color = c(0.04231141, 0.04231141, 0.045186203); // #3A3A3C

pub mod space {
    pub const NONE: f32 = 0.0;
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const S: f32 = 6.0;
    pub const M: f32 = 8.0;
    pub const ML: f32 = 10.0;
    pub const L: f32 = 12.0;
    pub const XL: f32 = 16.0;
    pub const XXL: f32 = 20.0;
    pub const XXXL: f32 = 24.0;
    pub const HUGE: f32 = 32.0;
}

/// The radius of a part that sits `inset` points inside a part of radius `outer` (tokens.ts:305).
pub fn concentric(outer: f32, inset: f32) -> f32 {
    (outer - inset).max(0.0)
}

/// The radius that makes a shape of `height` a capsule (tokens.ts:307).
pub fn capsule(height: f32) -> f32 {
    height / 2.0
}

/// `tabular-nums`: equal widths for the digits. Ardia sets `fontVariant`; a Rune text takes it as a font feature.
pub const TABULAR_NUMS: &str = "'tnum' 1";

pub mod tracking {
    pub const TIGHT: f32 = -0.4;
    pub const CAPS: f32 = 0.4;
    pub const WIDE: f32 = 1.2;
}

/// The type sizes above the scale (tokens.ts:315-321). `title` and `large` take the look's family, `code` its mono
/// family; `wordmark` has neither.
pub mod display {
    use super::super::look;
    use super::tracking;
    use rune::{TextStyle, tok};

    pub fn title() -> TextStyle {
        look::with_face(tok::TextStyle::new(22.0, 400.0))
    }

    pub fn large() -> TextStyle {
        look::with_face(tok::TextStyle::new(26.0, 400.0).tracking(tracking::TIGHT))
    }

    pub fn code() -> TextStyle {
        look::with_mono(tok::TextStyle::new(26.0, 400.0).tracking(3.0))
    }

    pub const WORDMARK: TextStyle = TextStyle::new(64.0, 400.0).tracking(-1.5);
}

/// One shadow level (tokens.ts:329): `opacity` by mode, or `panel_share` of the theme's panel shadow opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLevel {
    pub color: Color,
    pub opacity: Option<(f32, f32)>,
    pub panel_share: Option<f32>,
    pub radius: f32,
    pub offset: [f32; 2],
}

impl ShadowLevel {
    const fn fixed(radius: f32, offset: [f32; 2], dark: f32, light: f32) -> ShadowLevel {
        ShadowLevel {
            color: Color::BLACK,
            opacity: Some((dark, light)),
            panel_share: None,
            radius,
            offset,
        }
    }

    const fn panel(radius: f32, offset: [f32; 2], share: f32) -> ShadowLevel {
        ShadowLevel {
            color: Color::BLACK,
            opacity: Some((
                DARK_ROLES.panel_shadow_opacity,
                LIGHT_ROLES.panel_shadow_opacity,
            )),
            panel_share: Some(share),
            radius,
            offset,
        }
    }
}

/// The shadow of each floating part (tokens.ts:331-340).
pub mod shadow {
    use super::ShadowLevel;

    pub const TOOLTIP: ShadowLevel = ShadowLevel::fixed(4.0, [0.0, 1.0], 0.15, 0.08);
    pub const POPOVER: ShadowLevel = ShadowLevel::fixed(18.0, [0.0, 8.0], 0.45, 0.16);
    pub const DIALOG: ShadowLevel = ShadowLevel::panel(24.0, [0.0, 10.0], 1.0);
    pub const CARD: ShadowLevel = ShadowLevel::panel(16.0, [0.0, 6.0], 0.8);
    pub const SHEET: ShadowLevel = ShadowLevel::panel(20.0, [0.0, 8.0], 1.0);
    pub const PEEK: ShadowLevel = ShadowLevel::panel(20.0, [0.0, 6.0], 1.0);
}

pub mod hairline {
    pub const PANEL: f32 = 0.5;
    pub const RING: f32 = 0.5;
}

pub mod swatch {
    pub const SIZE: f32 = 20.0;
    pub const INSET: f32 = 2.0;
    pub const RING: f32 = 2.0;
    pub const GAP: f32 = super::space::M;
}

pub mod opacity {
    pub const DISABLED: f32 = 0.45;
}

/// The padding of a tooltip; its radius is `look::radius().control`.
pub mod tooltip {
    pub const PAD_X: f32 = 6.5;
    pub const PAD_Y: f32 = 5.0;
}

pub mod empty_state {
    pub const ICON: f32 = 30.0;
    pub const ICON_BOX: f32 = 40.0;
    pub const LIFT_BOTTOM: f32 = 80.0;
    pub const SUBTITLE_MAX_WIDTH: f32 = 360.0;
}

/// The box and the glyph of an icon button, by size (tokens.ts:361-367).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconButton {
    pub box_: f32,
    pub glyph: f32,
}

pub mod icon_button {
    use super::IconButton;

    pub const XS: IconButton = IconButton {
        box_: 20.0,
        glyph: 9.0,
    };
    pub const S: IconButton = IconButton {
        box_: 22.0,
        glyph: 10.0,
    };
    pub const M: IconButton = IconButton {
        box_: 24.0,
        glyph: 11.0,
    };
    pub const L: IconButton = IconButton {
        box_: 26.0,
        glyph: 12.0,
    };
    pub const TOOLBAR: IconButton = IconButton {
        box_: 30.0,
        glyph: 15.0,
    };
}

pub mod pill_height {
    pub const PROMPT: f32 = 28.0;
    pub const M: f32 = 24.0;
    pub const L: f32 = 30.0;
    pub const XL: f32 = 36.0;
}

pub mod stepper_size {
    pub const WIDTH: f32 = 24.0;
    pub const HEIGHT: f32 = 20.0;
}

pub mod sheet_width {
    pub const XS: f32 = 320.0;
    pub const S: f32 = 420.0;
    pub const M: f32 = 440.0;
    pub const L: f32 = 480.0;
    pub const XL: f32 = 560.0;
}

pub mod toast_layout {
    pub const BOTTOM: f32 = super::space::XXXL;
    pub const MAX_WIDTH: f32 = 420.0;
}

pub mod popover_width {
    pub const S: f32 = 300.0;
    pub const M: f32 = 340.0;
    pub const L: f32 = 360.0;
}

/// The base palettes of the theme file: the roles by mode and the revision of the file (theme.ts `BasePalette`).
/// Ardia's settings store supplies one; until Ria's store does, a theme uses [`BasePalette::OWN`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BasePalette {
    /// Change it whenever the roles change: the theme cache keys a theme by this number, so two palettes with one
    /// revision give the first palette's themes.
    pub revision: u32,
    pub dark: ColorRoles,
    pub light: ColorRoles,
}

impl BasePalette {
    pub const OWN: BasePalette = BasePalette {
        revision: 0,
        dark: DARK_ROLES,
        light: LIGHT_ROLES,
    };
}

impl Default for BasePalette {
    fn default() -> BasePalette {
        BasePalette::OWN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_hex(color: Color, hex_: &str) {
        assert_eq!(hex(color), hex_);
    }

    /// Every role literal in `roles.rs` decodes to the Ardia colour string in the comment at the end of its line.
    /// The test reads the file, so it checks what the generator wrote, not a second table.
    #[test]
    fn every_role_literal_is_its_ardia_string_decoded() {
        let source = include_str!("roles.rs");
        let mut checked = 0;
        for line in source.lines().filter(|l| l.contains("Color {")) {
            let (literal, comment) = line.rsplit_once("// ").unwrap();
            let expected = parse_ardia(comment.trim());
            // A role name can end in `r`, `g`, `b` or `a` (`divider`), so the fields are read after the last brace.
            let (_, body) = literal.rsplit_once("Color { ").unwrap();
            for field in ["r", "g", "b", "a"] {
                let value = body
                    .split(&format!("{field}: "))
                    .nth(1)
                    .unwrap()
                    .split([',', ' '])
                    .next()
                    .unwrap()
                    .parse::<f32>()
                    .unwrap();
                let want = match field {
                    "r" => decode(expected.0 / 255.0),
                    "g" => decode(expected.1 / 255.0),
                    "b" => decode(expected.2 / 255.0),
                    _ => expected.3,
                };
                assert!(
                    (value - want).abs() < 1e-6,
                    "{line:?}: {field} {value} vs {want}"
                );
            }
            checked += 1;
        }
        assert_eq!(
            checked,
            2 * super::super::roles::colors(&DARK_ROLES).len(),
            "both tables, every colour role"
        );
    }

    #[test]
    fn the_color_math_keeps_ardia_results() {
        assert_hex(mix(c_hex("#C07A98"), ink::WHITE, 0.6), "#E6CAD6");
        assert_hex(mix(c_hex("#C07A98"), ink::BLACK, 0.4), "#73495B");
        assert_hex(over(c_hex("#FFFFFFB3"), c_hex("#342123")), "#C2BDBD");
        assert_eq!(luminance(ink::WHITE), 1.0);
        assert_eq!(luminance(ink::BLACK), 0.0);
        assert!((contrast_ratio(ink::WHITE, ink::BLACK) - 21.0).abs() < 1e-4);
        assert!(is_light(c_hex("#F3EEE4")));
        assert!(!is_light(c_hex("#1F1F1F")));
    }

    fn c_hex(s: &str) -> Color {
        let mut c = from_srgb([c_u8(&s[1..3]), c_u8(&s[3..5]), c_u8(&s[5..7])], 1.0);
        if s.len() >= 9 {
            c.a = c_u8(&s[7..9]) / 255.0;
        }
        c
    }

    fn c_u8(s: &str) -> f32 {
        u8::from_str_radix(s, 16).unwrap() as f32
    }

    #[test]
    fn space_scale_shadows_and_small_parts_keep_ardia_values() {
        assert_eq!(
            (
                space::NONE,
                space::XXS,
                space::XS,
                space::S,
                space::M,
                space::ML,
                space::L,
                space::XL,
                space::XXL,
                space::XXXL,
                space::HUGE
            ),
            (0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 24.0, 32.0)
        );
        assert_eq!(concentric(12.0, 3.0), 9.0);
        assert_eq!(concentric(2.0, 5.0), 0.0);
        assert_eq!(capsule(28.0), 14.0);
        assert_eq!(opacity::DISABLED, 0.45);
        assert_eq!(
            (popover_width::S, popover_width::M, popover_width::L),
            (300.0, 340.0, 360.0)
        );
        assert_eq!(
            (
                sheet_width::XS,
                sheet_width::S,
                sheet_width::M,
                sheet_width::L,
                sheet_width::XL
            ),
            (320.0, 420.0, 440.0, 480.0, 560.0)
        );
        assert_eq!(
            (
                pill_height::PROMPT,
                pill_height::M,
                pill_height::L,
                pill_height::XL
            ),
            (28.0, 24.0, 30.0, 36.0)
        );
        assert_eq!((stepper_size::WIDTH, stepper_size::HEIGHT), (24.0, 20.0));
        assert_eq!((tooltip::PAD_X, tooltip::PAD_Y), (6.5, 5.0));
        assert_eq!(
            (
                empty_state::ICON,
                empty_state::ICON_BOX,
                empty_state::LIFT_BOTTOM,
                empty_state::SUBTITLE_MAX_WIDTH
            ),
            (30.0, 40.0, 80.0, 360.0)
        );
        assert_eq!(
            (toast_layout::BOTTOM, toast_layout::MAX_WIDTH),
            (24.0, 420.0)
        );
        assert_eq!(
            (
                hairline::PANEL,
                hairline::RING,
                swatch::SIZE,
                swatch::INSET,
                swatch::RING,
                swatch::GAP
            ),
            (0.5, 0.5, 20.0, 2.0, 2.0, 8.0)
        );
        assert_eq!(
            (
                icon_button::XS.box_,
                icon_button::XS.glyph,
                icon_button::S.glyph,
                icon_button::M.glyph,
                icon_button::L.glyph,
                icon_button::TOOLBAR.box_,
                icon_button::TOOLBAR.glyph
            ),
            (20.0, 9.0, 10.0, 11.0, 12.0, 30.0, 15.0)
        );
        assert_eq!(
            (tracking::TIGHT, tracking::CAPS, tracking::WIDE),
            (-0.4, 0.4, 1.2)
        );
        assert_eq!(display::WORDMARK.size, 64.0);
        assert_eq!(display::WORDMARK.tracking, -1.5);
        assert_eq!(
            (
                display::title().size,
                display::large().size,
                display::large().tracking,
                display::code().size,
                display::code().tracking
            ),
            (22.0, 26.0, -0.4, 26.0, 3.0)
        );
        assert_eq!(display::code().family, super::super::look::MONO_FAMILY);
        assert_eq!(
            (
                shadow::TOOLTIP.radius,
                shadow::TOOLTIP.offset,
                shadow::TOOLTIP.opacity
            ),
            (4.0, [0.0, 1.0], Some((0.15, 0.08)))
        );
        assert_eq!(shadow::CARD.panel_share, Some(0.8));
        assert_eq!(shadow::DIALOG.opacity, Some((0.5, 0.18)));
        assert_eq!(
            (
                close_on_art::GLYPH.a,
                arc_selected_fill::DARK.a,
                arc_selected_fill::LIGHT.a
            ),
            (0x8C as f32 / 255.0, 0.24, 0.8)
        );
        assert_eq!(hex(site_toolbar_roles::ON_LIGHT.text), "#000000E6");
        assert_eq!(hex(site_toolbar_roles::ON_DARK.icon), "#FFFFFFD9");
        assert_eq!(
            (
                high_contrast_ink::TAB,
                high_contrast_ink::ICON,
                high_contrast_ink::PLACEHOLDER,
                high_contrast_ink::SECONDARY,
                high_contrast_ink::TERTIARY
            ),
            (1.0, 1.0, 0.82, 0.82, 0.7)
        );
        assert_eq!(
            PROFILE_COLORS.map(|c| profile_color_spec(c).name),
            [
                "Plum", "Blue", "Purple", "Pink", "Red", "Orange", "Yellow", "Green", "Neutral"
            ]
        );
        assert_eq!(
            PROFILE_COLORS.map(|c| c.key()),
            [
                "plum", "blue", "purple", "pink", "red", "orange", "yellow", "green", "neutral"
            ],
            "the nine presets in the order of the picker"
        );
        assert_eq!(hex(INCOGNITO_TINT), "#3A3A3C");
    }

    /// `lib/color.ts` `parseColor` for a test: an `rgba()` or hex string to sRGB channels of 0 to 255 and alpha.
    fn parse_ardia(s: &str) -> (f32, f32, f32, f32) {
        if let Some(inner) = s.strip_prefix("rgba(").and_then(|s| s.strip_suffix(')')) {
            let mut it = inner.split(',').map(|v| v.trim().parse::<f32>().unwrap());
            let (r, g, b) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
            return (r, g, b, it.next().unwrap_or(1.0));
        }
        let h = s.trim_start_matches('#');
        let ch = |i: usize| c_u8(&h[2 * i..2 * i + 2]);
        (
            ch(0),
            ch(1),
            ch(2),
            if h.len() >= 8 { ch(3) / 255.0 } else { 1.0 },
        )
    }
}
