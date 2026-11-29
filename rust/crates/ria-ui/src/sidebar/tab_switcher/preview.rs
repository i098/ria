// Ported from ardia apps/browser/src/components/sidebar/switcherPreview.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The backdrop of a card of the tab switcher while it has no page picture. It also ports
//! `switcherPreview.test.mjs` as unit tests.
//!
//! Changes from Ardia: the colours are Rune colours, so the fill is a [`Color`] and not the hex text.

use ria_state::shared::color::is_hex_color;
use rune::Color;

use crate::sidebar::kit::tokens::TabSwitcherColors;
use crate::ui::theme::tokens::is_light;

/// The fill of a preview and the colour of the icon on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub fill: Color,
    pub icon: Color,
}

/// `previewBackdrop` (`switcherPreview.ts:5-8`): the theme colour of the page when it is a hex colour, cut to
/// `#rrggbb`, else the blank fill of the panel; the icon reads on that fill.
pub fn preview_backdrop(theme_color: Option<&str>, colors: &TabSwitcherColors) -> Backdrop {
    let fill = theme_color
        .filter(|c| is_hex_color(c))
        .and_then(|c| rune::color::hex(&c.trim()[..7]))
        .unwrap_or(colors.blank_fill);
    let icon = if is_light(fill) {
        colors.on_page
    } else {
        colors.on_dark
    };
    Backdrop { fill, icon }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sidebar::kit::tokens::tab_switcher_colors;
    use crate::ui::theme::tokens::hex;

    fn check(colour: Option<&str>, dark: bool, fill: &str, light_icon: bool) {
        let colors = tab_switcher_colors(dark);
        let backdrop = preview_backdrop(colour, &colors);
        assert_eq!(hex(backdrop.fill), fill, "{colour:?}");
        let icon = if light_icon {
            colors.on_page
        } else {
            colors.on_dark
        };
        assert_eq!(backdrop.icon, icon, "{colour:?}");
    }

    #[test]
    fn a_card_waits_on_its_page_theme_colour_with_an_icon_that_reads_on_it() {
        check(Some("#0D1117"), true, "#0D1117", false);
        check(Some("#F5F6F8"), true, "#F5F6F8", true);
        check(Some(" #181818FF"), false, "#181818", false);
    }

    #[test]
    fn with_no_usable_theme_colour_a_card_waits_on_the_blank_fill() {
        for colour in [None, Some(""), Some("rgb(0, 0, 0)"), Some("red")] {
            check(colour, true, "#3A3A3C", false);
            check(colour, false, "#D1D1D6", true);
        }
    }
}
