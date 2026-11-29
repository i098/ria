// Ported from ardia apps/browser/src/components/toolbar/useSitePalette.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `useSitePalette`: the toolbar palette of a pane, from the theme and the colour of its page.
//!
//! Changes from Ardia: the reader ground (`useReaderState`) and the peek preview (`usePeekToolbarPreview`) are not
//! ported, so the colour is the page's `themeColor`. `toolbar_palette` caches its palettes, which keeps the
//! palette the same object while its colours stay the same, as `samePalette` does.

use std::rc::Rc;

use rune::Color;

use crate::ui::theme::Theme;
use crate::ui::theme::toolbar_colors::{ToolbarPalette, toolbar_palette};

/// The site colour that the toolbar takes: the page colour when the setting extends it and the tab has a url.
pub fn site_colour(extend: bool, has_url: bool, page: Option<Color>) -> Option<Color> {
    page.filter(|_| extend && has_url)
}

/// `useSitePalette` (useSitePalette.ts:9-21).
pub fn site_palette(
    theme: &Rc<Theme>,
    extend: bool,
    has_url: bool,
    page: Option<Color>,
) -> Rc<ToolbarPalette> {
    toolbar_palette(theme, site_colour(extend, has_url, page))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_colour_needs_the_setting_and_a_url() {
        let red = Some(Color::WHITE);
        assert_eq!(site_colour(true, true, red), red);
        assert_eq!(site_colour(false, true, red), None);
        assert_eq!(site_colour(true, false, red), None);
        assert_eq!(site_colour(true, true, None), None);
    }
}
