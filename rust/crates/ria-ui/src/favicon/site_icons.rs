// Ported from ardia apps/browser/src/components/favicon/siteIcons.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The site icons Ria bundles (`apps/browser/src/components/favicon/siteIcons.ts`).
//!
//! Changes from Ardia:
//! - Ardia ships 20 PNG brand marks in `apps/browser/assets/site-icons/`. The port reads those files and does not
//!   copy them (issue #222), so Ria bundles no binary yet. [`bundled_pixels`] draws a flat brand-colour tile per host
//!   in memory in its place, and a real asset replaces it when the build lane takes one.

use std::sync::LazyLock;

use rune::image::Pixels;

/// One bundled icon: a single image, or a light and a dark variant (`siteIcons.ts:3`).
#[derive(Clone, Copy)]
pub struct BundledIcon {
    /// `None` for the one image, `Some(dark)` for the variant to pick.
    pub variant: Option<bool>,
    /// The flat colour of the placeholder tile.
    pub rgb: [u8; 3],
}

const fn icon(rgb: [u8; 3]) -> BundledIcon {
    BundledIcon { variant: None, rgb }
}

const GITHUB_LIGHT: BundledIcon = BundledIcon {
    variant: Some(false),
    rgb: [0x24, 0x29, 0x2E],
};
const GITHUB_DARK: BundledIcon = BundledIcon {
    variant: Some(true),
    rgb: [0xF0, 0xF6, 0xFC],
};
const NOTION: BundledIcon = icon([0x00, 0x00, 0x00]);
const OUTLOOK: BundledIcon = icon([0x0F, 0x6C, 0xD6]);

/// `ICONS` (`siteIcons.ts:9-33`), keyed by host, or by host and first path segment.
static ICONS: LazyLock<std::collections::HashMap<&'static str, Vec<BundledIcon>>> =
    LazyLock::new(|| {
        std::collections::HashMap::from([
            ("mail.google.com", vec![icon([0xEA, 0x43, 0x35])]),
            ("calendar.google.com", vec![icon([0x41, 0x8C, 0xF5])]),
            ("docs.google.com/", vec![icon([0xFB, 0xBC, 0x04])]),
            ("docs.google.com/document", vec![icon([0xFB, 0xBC, 0x04])]),
            ("drive.google.com", vec![icon([0x34, 0xA8, 0x53])]),
            ("app.slack.com", vec![icon([0x4A, 0x15, 0x4B])]),
            ("notion.so", vec![NOTION]),
            ("notion.com", vec![NOTION]),
            ("figma.com", vec![icon([0xF2, 0x4E, 0x1E])]),
            ("github.com", vec![GITHUB_LIGHT, GITHUB_DARK]),
            ("linear.app", vec![icon([0x5E, 0x6A, 0xD2])]),
            ("outlook.office.com", vec![OUTLOOK]),
            ("outlook.office365.com", vec![OUTLOOK]),
            ("outlook.live.com", vec![OUTLOOK]),
            ("youtube.com", vec![icon([0xFF, 0x00, 0x00])]),
            ("open.spotify.com", vec![icon([0x1D, 0xB9, 0x54])]),
            ("google.com", vec![icon([0x42, 0x85, 0xF4])]),
            ("bing.com", vec![icon([0x00, 0x83, 0xE0])]),
            ("duckduckgo.com", vec![icon([0xDE, 0x58, 0x33])]),
            ("ecosia.org", vec![icon([0x00, 0x7A, 0x4D])]),
            ("search.brave.com", vec![icon([0xFB, 0x54, 0x2B])]),
            ("kagi.com", vec![icon([0x18, 0x83, 0xD8])]),
            ("startpage.com", vec![icon([0x67, 0x5E, 0xD8])]),
        ])
    });

/// `PAGE` (`siteIcons.ts:35`, `^https?://(www\.)?([^/?#:@]+)(:\d+)?(/([^/?#]*))?`, case-insensitive) by hand, which
/// needs no regex dependency. Returns the lower-case host and the first path segment, or `None` when it does not match.
pub(super) fn page(url: &str) -> Option<(String, String)> {
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let host_end = |s: &str| s.find(['/', '?', '#', ':', '@']).unwrap_or(s.len());
    let without_www = rest.strip_prefix("www.").filter(|r| host_end(r) > 0);
    let rest = without_www.unwrap_or(rest);
    let end = host_end(rest);
    if end == 0 {
        return None;
    }
    let (host, mut tail) = rest.split_at(end);
    if let Some(port) = tail.strip_prefix(':') {
        let digits = port.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            tail = &port[digits..];
        }
    }
    let segment = tail
        .strip_prefix('/')
        .map_or("", |s| &s[..s.find(['/', '?', '#']).unwrap_or(s.len())]);
    Some((host.to_owned(), segment.to_owned()))
}

/// Port of `bundledSiteIcon(url, dark)` (`siteIcons.ts:37-44`): the bundled icon for `url`'s host and first path
/// segment, in its `dark` or light variant. `None` when Ria bundles no icon for the site.
pub fn bundled_site_icon(url: &str, dark: bool) -> Option<BundledIcon> {
    let (host, segment) = page(url)?;
    let icons = ICONS
        .get(format!("{host}/{segment}").as_str())
        .or_else(|| ICONS.get(host.as_str()))?;
    icons
        .iter()
        .find(|i| i.variant.is_none_or(|d| d == dark))
        .copied()
}

/// The pixels of `icon`: a 16 by 16 flat tile in its brand colour.
///
/// shortcut: flat brand-colour tile, no image asset (issue #222 reads the Ardia PNGs read-only); replace with the
/// bundled PNGs when the build lane allows binary assets.
pub fn icon_pixels(icon: BundledIcon) -> Pixels {
    let px = Pixels::new();
    px.set(
        16,
        16,
        icon.rgb
            .iter()
            .copied()
            .chain([255])
            .collect::<Vec<u8>>()
            .repeat(256),
    );
    px
}

/// The icon for an `ICONS` key (`host` or `host/segment`), as a drawable image.
pub fn bundled_pixels(host_path: &str, dark: bool) -> Option<Pixels> {
    let icons = ICONS.get(host_path)?;
    icons
        .iter()
        .find(|i| i.variant.is_none_or(|d| d == dark))
        .copied()
        .map(icon_pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(url: &str, dark: bool) -> Option<BundledIcon> {
        bundled_site_icon(url, dark)
    }

    #[test]
    fn matches_host_and_first_segment() {
        assert!(has("https://mail.google.com/mail/u/0/", false).is_some());
        assert_eq!(
            has("https://docs.google.com/document/d/1/edit", false).map(|i| i.rgb),
            has("https://docs.google.com/", false).map(|i| i.rgb)
        );
        assert!(
            has("https://docs.google.com/spreadsheets/d/1", false).is_none(),
            "only the document segment is listed"
        );
        assert!(
            has("https://www.GitHub.com/i098/ria?tab=1", false).is_some(),
            "www and case are dropped"
        );
        assert!(has("http://outlook.live.com/mail", true).is_some());
        assert!(
            has("ftp://github.com/", false).is_none(),
            "only http and https match"
        );
        assert!(
            has("https://github.io/x", false).is_none(),
            "a host must match whole"
        );
    }

    #[test]
    fn github_has_a_light_and_a_dark_variant_and_the_rest_one() {
        assert_eq!(
            bundled_site_icon("https://github.com", false).map(|i| i.variant),
            Some(Some(false))
        );
        assert_eq!(
            bundled_site_icon("https://github.com", true).map(|i| i.variant),
            Some(Some(true))
        );
        assert_ne!(
            has("https://github.com", false).map(|i| i.rgb),
            has("https://github.com", true).map(|i| i.rgb)
        );
        assert_eq!(has("https://kagi.com", true).map(|i| i.variant), Some(None));
    }

    #[test]
    fn lists_the_twenty_ardia_hosts() {
        let hosts = [
            "mail.google.com",
            "calendar.google.com",
            "docs.google.com",
            "drive.google.com",
            "app.slack.com",
            "notion.so",
            "notion.com",
            "figma.com",
            "github.com",
            "linear.app",
            "outlook.office.com",
            "outlook.office365.com",
            "outlook.live.com",
            "youtube.com",
            "open.spotify.com",
            "google.com",
            "bing.com",
            "duckduckgo.com",
            "ecosia.org",
            "search.brave.com",
            "kagi.com",
            "startpage.com",
        ];
        for host in hosts {
            assert!(has(&format!("https://{host}/"), false).is_some(), "{host}");
        }
        assert_eq!(
            ICONS.len(),
            23,
            "22 hosts, and docs.google.com listed twice"
        );
    }

    #[test]
    fn placeholder_tile_is_opaque_and_16_square() {
        let px = icon_pixels(icon([1, 2, 3]));
        assert_eq!(px.size(), (16, 16));
        let rgba = px.rgba();
        assert_eq!(&rgba[..8], &[1, 2, 3, 255, 1, 2, 3, 255]);
    }
}
