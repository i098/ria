// Ported from ardia apps/browser/src/components/onboarding/SiteLogo.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SiteLogo`: the bundled icon of a site, or its favicon.
//!
//! Changes from Ardia:
//! - The favicon fallback reads the placeholder favicon source of the theme until the favicon store lands.

use rune::{El, el};

use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::site_icons::{bundled_site_icon, icon_pixels};
use crate::favicon::source::PlaceholderFavicons;
use crate::ui::theme::{RadiusName, radius, use_theme};

/// A logo larger than this takes the control radius, a smaller one the hair radius (SiteLogo.tsx:10).
const LARGE: f32 = 18.0;

/// The radius of a logo of `size` points.
pub fn logo_radius(size: f32) -> f32 {
    radius(if size > LARGE {
        RadiusName::Control
    } else {
        RadiusName::Hair
    })
}

/// `SiteLogo` (SiteLogo.tsx:6-11).
pub fn site_logo(url: &str, size: f32) -> El {
    let dark = use_theme().dark;
    match bundled_site_icon(url, dark) {
        Some(icon) => el()
            .size(size, size)
            .radius(logo_radius(size))
            .pixels(&icon_pixels(icon)),
        None => {
            let mut props = FaviconProps::new(url);
            props.size = size;
            favicon(&*PlaceholderFavicons::themed(dark), &props)
        }
    }
}
