// Ported from ardia apps/browser/src/components/favicon/Favicon.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! A site's favicon, its initial-letter fallback and the New Tab mark
//! (`apps/browser/src/components/favicon/Favicon.tsx`).
//!
//! Changes from Ardia:
//! - Ardia reads `useTheme()`, `radius`, `weight` and `tintedImage` from the UI kit. The kit issues (#218, #221) are
//!   not on `main` yet, so [`Look`] holds the values this file reads, from `tokens.ts` and `look.ts`, until the kit
//!   replaces it.
//! - React Native reports a load failure through `onError`. Rune's `Pixels` has no error signal, so a resolved icon
//!   whose frame is empty counts as failed; the failure is reported once per `(profile, uri)`, as Ardia's `broken`
//!   state does (`Favicon.tsx:33,40-43`).
//! - Rune draws an image with its own colours. A template icon is tinted by drawing a copy of its pixels in the tint
//!   colour (the alpha stays), cached per `(uri, tint)`.
//! - The globe and the New Tab mark are vector [`Icon`]s: Ardia draws a native SF Symbol and reads the mark from
//!   `assets/new-tab-mark.png`, which this port does not copy (issue #222).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use rune::image::Pixels;
use rune::{Color, El, Icon, col, el, icon};

use super::source::{FaviconSource, IconTheme};
use crate::glyph::cap_centered_letter::cap_centered_letter;

/// The theme values `Favicon.tsx` reads (`tokens.ts:24-30,69,125-131,170`; `look.ts:121-132` radii; `weight.semibold`).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub dark: bool,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub favicon_tile: Color,
    pub mark: Color,
}

/// `radius.hair` and `radius.control` (`look.ts:121-132`).
const RADIUS_HAIR: f32 = 2.0;
const RADIUS_CONTROL: f32 = 4.0;
/// `weight.semibold` (`look.ts:114-119`).
const WEIGHT_SEMIBOLD: f32 = 600.0;

fn color(hex: &str) -> Color {
    rune::color::hex(hex).expect("static colour")
}

impl Look {
    /// `darkRoles` / `lightRoles` for the roles this file reads.
    pub fn of(dark: bool) -> Look {
        if dark {
            Look {
                dark,
                text_primary: color("#FFFFFF"),
                text_secondary: color("#FFFFFF80"),
                favicon_tile: color("#F7F5FF33"),
                mark: color("#FFFFFF"),
            }
        } else {
            Look {
                dark,
                text_primary: color("#000000"),
                text_secondary: color("#00000080"),
                favicon_tile: color("#00000021"),
                mark: color("#000000"),
            }
        }
    }
}

/// The props of `Favicon` (`Favicon.tsx:10-26`).
#[derive(Clone, Debug)]
pub struct FaviconProps {
    pub url: String,
    pub favicon: Option<String>,
    pub size: f32,
    pub profile_id: Option<String>,
    pub direct: bool,
    pub opacity: f32,
    pub fallback_color: Option<Color>,
}

impl FaviconProps {
    pub fn new(url: impl Into<String>) -> Self {
        FaviconProps {
            url: url.into(),
            favicon: None,
            size: 16.0,
            profile_id: None,
            direct: false,
            opacity: 1.0,
            fallback_color: None,
        }
    }
}

thread_local! {
    /// `(profile id, uri)` pairs already reported to the store.
    static REPORTED: RefCell<HashSet<(String, String)>> = RefCell::new(HashSet::new());
    /// Tinted copies of template icons, by `(uri, tint colour)`.
    static TINTED: RefCell<HashMap<(String, [u32; 4]), Pixels>> = RefCell::new(HashMap::new());
}

/// `tintedImage` for a template icon: a copy of `source` with every pixel in `tint`, keeping its alpha.
fn tinted(uri: &str, source: &Pixels, tint: Color) -> Pixels {
    let key = (
        uri.to_owned(),
        [tint.r, tint.g, tint.b, tint.a].map(f32::to_bits),
    );
    TINTED.with(|cache| {
        cache
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                let (w, h) = source.size();
                let rgb = rune::color::srgb_encode;
                let [r, g, b] = [tint.r, tint.g, tint.b].map(|c| (rgb(c) * 255.0).round() as u8);
                let rgba: Vec<u8> = source
                    .rgba()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| [r, g, b, (f32::from(p[3]) * tint.a).round() as u8])
                    .collect();
                let out = Pixels::new();
                out.set(w, h, rgba);
                out
            })
            .clone()
    })
}

/// `hostInitial` (`Favicon.tsx:84-88`): the first letter of the display host, upper-case, or `None` for a URL that is
/// not http, https or ftp, has no host, or has a bare IP address or IPv6 literal.
pub fn host_initial(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let scheme = ["http:", "https:", "ftp:"]
        .iter()
        .any(|s| lower.starts_with(s));
    let host = if scheme {
        ria_core::omnibox::omnibox::host_of(url)
    } else {
        String::new()
    };
    if host.is_empty()
        || host.starts_with('[')
        || host.chars().all(|c| c.is_ascii_digit() || c == '.')
    {
        return None;
    }
    let shown = ria_core::url::idn::display_host(&host);
    shown.chars().next().map(|c| c.to_uppercase().collect())
}

/// `bundledSiteIcon(url, dark)`: the bundled icon for a page URL, looked up by host and first path segment.
fn bundled_by_url(src: &dyn FaviconSource, url: &str, dark: bool) -> Option<Pixels> {
    let (host, segment) = super::site_icons::page(url)?;
    src.bundled(&format!("{host}/{segment}"), dark)
        .or_else(|| src.bundled(&host, dark))
}

/// The globe Ardia draws as the SF Symbol `globe` (`Favicon.tsx:61`).
static GLOBE: Icon = Icon {
    name: "ria-globe",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="6.25" stroke="currentColor"/><ellipse cx="8" cy="8" rx="2.75" ry="6.25" stroke="currentColor"/><path d="M1.75 8H14.25M2.6 5H13.4M2.6 11H13.4" stroke="currentColor"/>"#,
};

/// The New Tab mark (`assets/new-tab-mark.png`): a rounded square with a plus.
static NEW_TAB_MARK: Icon = Icon {
    name: "ria-new-tab-mark",
    view: 16.0,
    body: r#"<rect x="2.5" y="2.5" width="11" height="11" rx="3" stroke="currentColor"/><path d="M8 5.5V10.5M5.5 8H10.5" stroke="currentColor" stroke-linecap="round"/>"#,
};

/// `NewTabIcon` (`Favicon.tsx:92-97`): the mark in the `mark` role at 0.28 opacity (dark) or 0.3 (light), times `opacity`.
pub fn new_tab_icon(look: &Look, size: f32, opacity: f32) -> El {
    icon(&NEW_TAB_MARK, size)
        .color(look.mark)
        .opacity((if look.dark { 0.28 } else { 0.3 }) * opacity)
}

/// `FaviconFallback` (`Favicon.tsx:55-82`): the bundled icon, else an initial-letter tile, else a globe.
pub fn favicon_fallback(
    src: &dyn FaviconSource,
    look: &Look,
    url: &str,
    size: f32,
    opacity: f32,
    color: Option<Color>,
) -> El {
    let glyph = color.unwrap_or(look.text_secondary);
    let radius = if size > 18.0 {
        RADIUS_CONTROL
    } else {
        RADIUS_HAIR
    };
    if let Some(bundled) = bundled_by_url(src, url, look.dark) {
        return el()
            .size(size, size)
            .radius(radius)
            .opacity(opacity)
            .pixels(&bundled);
    }
    let Some(initial) = host_initial(url) else {
        return el()
            .size(size, size)
            .center()
            .opacity(opacity)
            .child(icon(&GLOBE, size - 2.0).color(glyph));
    };
    let tile = (size * 14.0 / 16.0).round();
    let letter = cap_centered_letter(
        f64::from(tile),
        (f64::from(tile) * 0.64).round(),
        WEIGHT_SEMIBOLD,
        glyph,
        0.0,
        0.0,
        &initial,
    );
    el().size(size, size).center().opacity(opacity).child(
        el().size(tile, tile)
            .radius(tile * 0.32)
            .continuous_corners()
            .fill(look.favicon_tile)
            .center()
            .child(letter),
    )
}

/// `useFavicon` and the `direct` override (`Favicon.tsx:29-30`).
fn resolve_props(
    src: &dyn FaviconSource,
    props: &FaviconProps,
) -> Option<super::source::ResolvedFavicon> {
    if let (Some(uri), true) = (&props.favicon, props.direct) {
        let pixels = src
            .resolve(&props.url, None, None)
            .map(|r| r.pixels)
            .unwrap_or_default();
        return Some(super::source::ResolvedFavicon {
            uri: uri.clone(),
            profile_id: String::new(),
            pixels,
        });
    }
    let declared = if props.direct {
        None
    } else {
        props.favicon.as_deref()
    };
    src.resolve(&props.url, declared, props.profile_id.as_deref())
}

/// `Favicon` (`Favicon.tsx:10-46`).
pub fn favicon(src: &dyn FaviconSource, props: &FaviconProps) -> El {
    let look = Look::of(src.dark());
    let resolved = resolve_props(src, props);
    let shape: Option<IconTheme> = if look.dark || props.direct {
        None
    } else {
        src.theme_of(
            &props.url,
            props.favicon.as_deref(),
            props.profile_id.as_deref(),
        )
    };
    let white = shape.is_some_and(|s| s.template && s.stroke);
    let Some(resolved) = resolved else {
        return if props.url.is_empty() {
            new_tab_icon(&look, props.size, props.opacity)
        } else {
            favicon_fallback(
                src,
                &look,
                &props.url,
                props.size,
                props.opacity,
                props.fallback_color,
            )
        };
    };
    if resolved.pixels.size() == (0, 0) {
        let key = (resolved.profile_id.clone(), resolved.uri.clone());
        if !resolved.profile_id.is_empty() && REPORTED.with(|r| r.borrow_mut().insert(key)) {
            src.failed(&resolved.profile_id, &resolved.uri);
        }
        return favicon_fallback(
            src,
            &look,
            &props.url,
            props.size,
            props.opacity,
            props.fallback_color,
        );
    }
    let pixels = if white {
        tinted(&resolved.uri, &resolved.pixels, look.text_primary)
    } else {
        resolved.pixels.clone()
    };
    let radius = if props.size > 18.0 {
        RADIUS_CONTROL
    } else {
        RADIUS_HAIR
    };
    el().size(props.size, props.size)
        .radius(radius)
        .opacity(props.opacity)
        .pixels(&pixels)
}

/// `SiteFavicon` (`Favicon.tsx:48-53`): the bundled icon if the host has one, else the host's `favicon.ico`.
pub fn site_favicon(src: &dyn FaviconSource, host: &str, profile_id: &str, size: f32) -> El {
    let url = format!("https://{host}");
    let mut props = FaviconProps::new(url.clone());
    props.size = size;
    if bundled_by_url(src, &url, src.dark()).is_none() {
        props.favicon = Some(format!("{url}/favicon.ico"));
        props.profile_id = Some(profile_id.to_owned());
    }
    favicon(src, &props)
}

/// A column to stack favicons in the gallery.
pub fn stack() -> El {
    col().gap(8.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_initial_follows_ardia() {
        assert_eq!(
            host_initial("https://www.example.com/a").as_deref(),
            Some("E")
        );
        assert_eq!(host_initial("ftp://files.example/").as_deref(), Some("F"));
        assert_eq!(
            host_initial("https://192.168.0.1/").as_deref(),
            None,
            "bare IP"
        );
        assert_eq!(
            host_initial("https://[::1]:8080/").as_deref(),
            None,
            "IPv6 literal"
        );
        assert_eq!(
            host_initial("chrome://settings").as_deref(),
            None,
            "only web schemes"
        );
        assert_eq!(host_initial("").as_deref(), None);
        assert_eq!(host_initial("https://émile.example/").as_deref(), Some("É"));
    }

    #[test]
    fn tint_keeps_alpha_and_replaces_colour() {
        let source = Pixels::new();
        source.set(1, 2, vec![10, 20, 30, 255, 40, 50, 60, 0]);
        let out = tinted("t", &source, Color::WHITE);
        assert_eq!(out.rgba(), vec![255, 255, 255, 255, 255, 255, 255, 0]);
    }
}
