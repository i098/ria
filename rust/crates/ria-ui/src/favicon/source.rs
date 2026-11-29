// Ported from ardia apps/browser/src/state/favicons/faviconHooks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placeholder for the favicon store (`state/favicons`): what a favicon resolves to, how it is tinted, and
//! which failures reach the store. Ria draws its UI before the store slices land, so this stands in until then.
//!
//! Changes from Ardia: `useFavicon` returns a `uri` that React Native's `<Image>` loads. Rune draws a [`Pixels`]
//! handle, so [`ResolvedFavicon`] carries the handle the store's cache holds for that uri.

use std::cell::RefCell;
use std::rc::Rc;

use rune::image::Pixels;

/// A resolved favicon (`useFavicon` returns `{ uri, profileId }`, `faviconHooks.ts`).
#[derive(Clone, Debug)]
pub struct ResolvedFavicon {
    pub uri: String,
    pub profile_id: String,
    /// The decoded image for `uri`. An empty frame (size 0 by 0) means the load failed.
    pub pixels: Pixels,
}

/// `useFaviconTheme` returns a shape with a `kind` of `"template"` and a `stroke` flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconTheme {
    pub template: bool,
    pub stroke: bool,
}

/// What a favicon reads from the store. `state/favicons` replaces [`PlaceholderFavicons`] later; a screen keeps its
/// call sites.
pub trait FaviconSource {
    /// `useFavicon(url, declared, profileId)` (`faviconHooks.ts`): the cached icon for `url`, or `None`.
    fn resolve(
        &self,
        url: &str,
        declared: Option<&str>,
        profile_id: Option<&str>,
    ) -> Option<ResolvedFavicon>;
    /// `useFaviconTheme(url, declared, profileId)`: the template shape of the icon for `url`, or `None` for a colour icon.
    fn theme_of(
        &self,
        url: &str,
        declared: Option<&str>,
        profile_id: Option<&str>,
    ) -> Option<IconTheme>;
    /// `faviconFailed(profileId, uri)`: a load error for a cached icon.
    fn failed(&self, profile_id: &str, uri: &str);
    /// `siteIcons.ts`: the icon Ria bundles for `host_path` (a host, or a host and its first path segment), in its
    /// light or dark variant.
    fn bundled(&self, host_path: &str, dark: bool) -> Option<Pixels>;
    /// `useAppearanceDark()`.
    fn dark(&self) -> bool;
}

/// The uri that the placeholder resolves to an image that never loads, to show the failure state.
pub const BROKEN: &str = "demo:broken";

/// The demo set: `(url, uri, template, stroke)`. The placeholder resolves only these. Later the store answers for
/// every URL.
pub const DEMO: [(&str, &str, bool, bool); 4] = [
    ("https://example.com/", "demo:color", false, false),
    ("https://example.org/", "demo:template", true, false),
    ("https://icons.example/stroke", "demo:stroke", true, true),
    ("https://broken.example/", BROKEN, false, false),
];

/// A 16 by 16 demo icon: an opaque ring for a template icon, a two-colour tile otherwise.
fn demo_pixels(uri: &str) -> Pixels {
    let px = Pixels::new();
    if uri == BROKEN {
        return px;
    }
    let template = uri != "demo:color";
    let mut rgba = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let d = (x - 8).abs().max((y - 8).abs());
            let on = if template { d == 6 || d == 5 } else { true };
            let c = if template {
                [255, 255, 255]
            } else if d < 4 {
                [0xFF, 0xB0, 0x20]
            } else {
                [0x20, 0x90, 0xFF]
            };
            rgba.extend_from_slice(&[c[0], c[1], c[2], if on { 255 } else { 0 }]);
        }
    }
    px.set(16, 16, rgba);
    px
}

/// Records failures; resolves the demo set.
pub struct PlaceholderFavicons {
    dark: bool,
    failed: RefCell<Vec<(String, String)>>,
}

impl PlaceholderFavicons {
    /// The dark placeholder (`useAppearanceDark` answers `true`).
    pub fn new() -> Rc<Self> {
        Self::themed(true)
    }

    /// A placeholder for the dark or the light theme, for a gallery that shows both.
    pub fn themed(dark: bool) -> Rc<Self> {
        Rc::new(PlaceholderFavicons {
            dark,
            failed: RefCell::new(Vec::new()),
        })
    }

    /// The `(profile id, uri)` pairs reported through [`FaviconSource::failed`].
    pub fn failures(&self) -> Vec<(String, String)> {
        self.failed.borrow().clone()
    }
}

impl FaviconSource for PlaceholderFavicons {
    fn resolve(
        &self,
        url: &str,
        _declared: Option<&str>,
        profile_id: Option<&str>,
    ) -> Option<ResolvedFavicon> {
        let (_, uri, ..) = DEMO.iter().find(|(u, ..)| *u == url)?;
        Some(ResolvedFavicon {
            uri: (*uri).to_owned(),
            profile_id: profile_id.unwrap_or("demo").to_owned(),
            pixels: demo_pixels(uri),
        })
    }

    fn theme_of(
        &self,
        url: &str,
        _declared: Option<&str>,
        _profile_id: Option<&str>,
    ) -> Option<IconTheme> {
        DEMO.iter()
            .find(|(u, ..)| *u == url)
            .map(|&(_, _, template, stroke)| IconTheme { template, stroke })
    }

    fn failed(&self, profile_id: &str, uri: &str) {
        self.failed
            .borrow_mut()
            .push((profile_id.to_owned(), uri.to_owned()));
    }

    fn bundled(&self, host_path: &str, dark: bool) -> Option<Pixels> {
        super::site_icons::bundled_pixels(host_path, dark)
    }

    fn dark(&self) -> bool {
        self.dark
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_only_the_demo_set_and_remembers_failures() {
        let s = PlaceholderFavicons::new();
        assert!(s.resolve("https://nothing.example/", None, None).is_none());
        let r = s.resolve(DEMO[0].0, None, Some("p")).expect("demo url");
        assert_eq!(
            (r.uri.as_str(), r.profile_id.as_str(), r.pixels.size()),
            ("demo:color", "p", (16, 16))
        );
        assert_eq!(
            s.resolve(BROKEN_URL, None, None)
                .expect("broken url")
                .pixels
                .size(),
            (0, 0)
        );
        assert_eq!(
            s.theme_of(DEMO[2].0, None, None),
            Some(IconTheme {
                template: true,
                stroke: true
            })
        );
        assert_eq!(
            s.theme_of(DEMO[0].0, None, None),
            Some(IconTheme {
                template: false,
                stroke: false
            })
        );
        assert_eq!(s.theme_of("https://nothing.example/", None, None), None);
        s.failed("p", "demo:x");
        assert_eq!(s.failures(), vec![("p".to_owned(), "demo:x".to_owned())]);
    }

    const BROKEN_URL: &str = DEMO[3].0;
}
