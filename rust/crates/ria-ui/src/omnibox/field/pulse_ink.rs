// Ported from ardia apps/browser/src/components/omnibox/pulseInk.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The colour of the scope pulse: the brand colour of a known host, else the favicon accent, clamped into a band of
//! luminance that reads on the theme.
//!
//! Changes from Ardia:
//! - The colours come through [`ScopeInk`], a placeholder for `brandColorFor` and `useFaviconAccent`
//!   (`state/favicons/faviconAccent.ts`). [`StaticScopeInk`] answers the built-in brand table and no accent;
//!   `ria_state::favicons` replaces it.
//! - A colour is a Rune [`Color`], so `isHexColor` always holds: an opaque colour is a hex colour.

use rune::Color;

use super::tokens::{SITE_BRAND_COLORS, brand_hex, pulse};
use crate::ui::theme::tokens::{from_srgb, luminance, srgb};

/// Where the pulse finds the colour of a host.
pub trait ScopeInk {
    /// The brand colour of `host` (`brandColorFor`).
    fn brand_color(host: &str) -> Option<Color>;
    /// The accent of the favicon of `host` (`useFaviconAccent`).
    fn accent(host: &str) -> Option<Color>;
}

/// The placeholder ink: the brand table of `tokens.ts` and no favicon accent.
pub struct StaticScopeInk;

impl ScopeInk for StaticScopeInk {
    fn brand_color(host: &str) -> Option<Color> {
        brand_color_for(host)
    }

    fn accent(_host: &str) -> Option<Color> {
        None
    }
}

/// `brandColorFor` (`pulseInk.ts:4-12`): the brand colour of `host` or of a parent domain, `www.` ignored.
pub fn brand_color_for(host: &str) -> Option<Color> {
    let lower = host.trim().to_lowercase();
    let mut h = lower.strip_prefix("www.").unwrap_or(&lower);
    while let Some(dot) = h.find('.') {
        if let Some((_, rgb)) = SITE_BRAND_COLORS.iter().find(|(name, _)| *name == h) {
            return Some(brand_hex(*rgb));
        }
        h = &h[dot + 1..];
    }
    None
}

/// The theme colours that `pulseInk` reads.
#[derive(Clone, Copy, Debug)]
pub struct InkTheme {
    pub dark: bool,
    pub neutral: Color,
    pub fallback: Color,
}

/// `pulseInk` (`pulseInk.ts:14-31`): `color` with its lightness moved until its luminance is inside the band of
/// the theme, by a 16 step search. No colour gives the fallback; a grey colour gives the neutral text colour.
pub fn pulse_ink(color: Option<Color>, theme: InkTheme) -> Color {
    let Some(color) = color.filter(|c| c.a >= 1.0) else {
        return theme.fallback;
    };
    let [r, g, b] = srgb(color).map(|v| v.round() / 255.0);
    let [h, s, l] = rgb_to_hsl(r, g, b);
    if s < pulse::NEUTRAL_BELOW_SATURATION {
        return theme.neutral;
    }
    let [low, high] = if theme.dark {
        pulse::LUMINANCE_DARK
    } else {
        pulse::LUMINANCE_LIGHT
    };
    let at = |lightness: f32| {
        from_srgb(
            hsl_to_rgb(h, s, lightness).map(|v| (v * 255.0).round()),
            1.0,
        )
    };
    let own = luminance(color);
    if (low..=high).contains(&own) {
        return at(l);
    }
    let dim = own < low;
    let target = if dim { low } else { high };
    let (mut from, mut to) = if dim { (l, 1.0) } else { (0.0, l) };
    for _ in 0..16 {
        let mid = (from + to) / 2.0;
        if luminance(at(mid)) < target {
            from = mid;
        } else {
            to = mid;
        }
    }
    at(if dim { to } else { from })
}

// shortcut: `rgb_to_hsl` and `hsl_to_rgb` repeat the private pair in `ui/theme/theme.rs` (issue #218's file); share
// them when that file exports them.
/// `lib/color.ts` `rgbToHsl`, channels of 0 to 1.
fn rgb_to_hsl(r: f32, g: f32, b: f32) -> [f32; 3] {
    let (max, min) = (r.max(g.max(b)), r.min(g.min(b)));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d == 0.0 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, s, l]
}

/// `lib/color.ts` `hslToRgb`, channels of 0 to 1.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s == 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::tokens::hex;

    const THEME: InkTheme = InkTheme {
        dark: true,
        neutral: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        },
        fallback: Color {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        },
    };

    #[test]
    fn a_brand_colour_is_found_for_a_subdomain_and_without_www() {
        assert_eq!(
            brand_color_for("www.YouTube.com").map(hex).as_deref(),
            Some("#FF0000")
        );
        assert_eq!(
            brand_color_for("m.youtube.com").map(hex).as_deref(),
            Some("#FF0000")
        );
        assert_eq!(
            brand_color_for("maps.google.com").map(hex).as_deref(),
            Some("#34A853")
        );
        assert_eq!(brand_color_for("example.com"), None);
        assert_eq!(brand_color_for("com"), None);
    }

    #[test]
    fn no_colour_is_the_fallback_and_grey_is_the_neutral() {
        assert_eq!(pulse_ink(None, THEME), THEME.fallback);
        assert_eq!(
            pulse_ink(brand_color_for("github.com"), THEME),
            THEME.neutral
        );
    }

    #[test]
    fn the_ink_lands_inside_the_luminance_band() {
        for (host, dark) in [
            ("youtube.com", true),
            ("kagi.com", false),
            ("baidu.com", true),
            ("google.com", false),
        ] {
            let theme = InkTheme { dark, ..THEME };
            let ink = pulse_ink(brand_color_for(host), theme);
            let [low, high] = if dark {
                pulse::LUMINANCE_DARK
            } else {
                pulse::LUMINANCE_LIGHT
            };
            let l = luminance(ink);
            assert!(
                l >= low - 0.01 && l <= high + 0.01,
                "{host} dark={dark}: {l}"
            );
        }
    }

    #[test]
    fn a_colour_inside_the_band_keeps_its_value() {
        let green = brand_color_for("maps.google.com");
        assert_eq!(hex(pulse_ink(green, THEME)), "#34A853");
    }
}
