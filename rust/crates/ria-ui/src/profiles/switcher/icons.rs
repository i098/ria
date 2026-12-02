// Ported from ardia apps/browser/src/components/profiles/ProfileIcons.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The marks of the profile switcher and the round profile badge (`ProfileIcons.tsx:12-125`).
//!
//! Changes from Ardia:
//! - An emoji badge always takes the device-pixel nudge of Ardia's non-snapping branch (`ProfileIcons.tsx:87-90`);
//!   the ink-centred holder for platforms that snap baselines is not built.
//! - Symbols that the kit `GLYPHS` table lacks draw its placeholder square.

use rune::{Color, El, el, text};

use super::tokens::{profile_badge, profile_colors, profile_switcher};
use crate::glyph::cap_centered_letter::cap_centered_letter;
use crate::ui::primitives::{dot, symbol};
use crate::ui::theme::{
    ProfileLook, TypeSize, WeightName, font, hairline, ink, profile_accent, weight,
};

/// `PROFILE_SYMBOLS` (`ProfileIcons.tsx:12-58`): the symbols a profile icon offers, with their titles.
pub const PROFILE_SYMBOLS: [(&str, &str); 45] = [
    ("house.fill", "Home"),
    ("briefcase.fill", "Work"),
    ("graduationcap.fill", "School"),
    ("chevron.left.forwardslash.chevron.right", "Code"),
    ("paintpalette.fill", "Art"),
    ("hammer.fill", "Projects"),
    ("book.closed.fill", "Reading"),
    ("music.note", "Music"),
    ("camera.fill", "Photos"),
    ("gamecontroller.fill", "Games"),
    ("cart.fill", "Shopping"),
    ("banknote.fill", "Finance"),
    ("airplane", "Travel"),
    ("figure.run", "Fitness"),
    ("cup.and.saucer.fill", "Café"),
    ("leaf.fill", "Nature"),
    ("pawprint.fill", "Pets"),
    ("heart.fill", "Personal"),
    ("star.fill", "Favorites"),
    ("moon.stars.fill", "Evenings"),
    ("person.fill", "Me"),
    ("person.2.fill", "Family"),
    ("building.2.fill", "Office"),
    ("terminal.fill", "Terminal"),
    ("server.rack", "Servers"),
    ("flask.fill", "Lab"),
    ("lightbulb.fill", "Ideas"),
    ("sparkles", "Side Projects"),
    ("newspaper.fill", "News"),
    ("film.fill", "Movies"),
    ("headphones", "Podcasts"),
    ("sportscourt.fill", "Sports"),
    ("bicycle", "Cycling"),
    ("fork.knife", "Food"),
    ("gift.fill", "Gifts"),
    ("stethoscope", "Health"),
    ("chart.line.uptrend.xyaxis", "Stocks"),
    ("envelope.fill", "Mail"),
    ("bubble.left.and.bubble.right.fill", "Chat"),
    ("calendar", "Calendar"),
    ("mountain.2.fill", "Outdoors"),
    ("beach.umbrella.fill", "Holiday"),
    ("lock.fill", "Private"),
    ("flame.fill", "Hot"),
    ("bolt.fill", "Energy"),
];

const SYMBOL_PREFIX: &str = "symbol:";

/// `iconSymbol` (`lib/customIcon.ts:5`): the symbol name of a saved `symbol:` icon.
pub fn icon_symbol(icon: Option<&str>) -> Option<&str> {
    icon?.strip_prefix(SYMBOL_PREFIX)
}

/// `switcherCellWidth` (`ProfileIcons.tsx:60`).
pub fn switcher_cell_width(icon: Option<&str>) -> f32 {
    if icon.is_some() {
        profile_switcher::ICON_CELL
    } else {
        profile_switcher::DOT_CELL
    }
}

/// `switcherIcons` (`ProfileIcons.tsx:62-65`): the saved icons when every cell fits in `room`, else all dots.
pub fn switcher_icons(icons: &[Option<String>], room: f32) -> Vec<Option<String>> {
    let width: f32 = icons
        .iter()
        .map(|i| switcher_cell_width(i.as_deref()))
        .sum();
    if width <= room {
        icons.to_vec()
    } else {
        vec![None; icons.len()]
    }
}

/// `SwitcherMark` (`ProfileIcons.tsx:67-78`): a symbol, an emoji or a dot in `color`.
pub fn switcher_mark(icon: Option<&str>, color: Color, scale: f32) -> El {
    let cell = profile_switcher::ICON_CELL * scale;
    let size = profile_switcher::ICON * scale;
    if let Some(name) = icon_symbol(icon) {
        return el().size(cell, cell).center().child(symbol(
            name,
            size,
            WeightName::Semibold,
            color,
        ));
    }
    if let Some(emoji) = icon {
        let mut style = font(TypeSize::Body);
        style.size = size;
        style.line_height = cell;
        return el()
            .w(cell)
            .h(cell)
            .center()
            .child(text(emoji).font(style).color(color).truncate());
    }
    dot(profile_switcher::DOT * scale, color, None, None)
}

const BADGE_EDGE_MIN: f32 = 22.0;

/// `badgeEdge` (`ProfileIcons.tsx:84`): the ring of a badge large enough to need one.
fn badge_edge(size: f32) -> f32 {
    if size >= BADGE_EDGE_MIN {
        hairline::RING
    } else {
        0.0
    }
}

/// What a badge draws of a profile (`Pick<Profile, "name" | "color" | "icon">`).
#[derive(Clone, Debug, PartialEq)]
pub struct BadgeProfile {
    pub name: String,
    pub look: ProfileLook,
    pub icon: Option<String>,
}

/// `ProfileBadge` (`ProfileIcons.tsx:97-113`): a disc of the profile accent with a white symbol, an emoji or the
/// first letter of the name ("?" for a blank name).
pub fn profile_badge(profile: &BadgeProfile, size: f32) -> El {
    let edge = badge_edge(size);
    let swatch = profile_accent(Some(&profile.look));
    let ring = (edge > 0.0).then_some((profile_colors::BADGE_EDGE, hairline::RING));
    let child = if let Some(name) = icon_symbol(profile.icon.as_deref()) {
        el().size(size, size).center().child(symbol(
            name,
            size * 0.5,
            WeightName::Semibold,
            ink::WHITE,
        ))
    } else if let Some(emoji) = profile.icon.as_deref() {
        badge_emoji(emoji, size)
    } else {
        cap_centered_letter(
            size as f64,
            (size * profile_badge::INITIAL_SCALE) as f64,
            weight(WeightName::Semibold),
            ink::WHITE,
            (size * profile_badge::INITIAL_TRACKING) as f64,
            edge as f64,
            &badge_letter(&profile.name),
        )
    };
    dot(size, swatch, ring, Some(child))
}

/// The capital first letter of a name, or "?" for a blank one (`ProfileIcons.tsx:108`).
pub fn badge_letter(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_else(|| "?".to_owned(), |c| c.to_uppercase().collect())
}

/// `BadgeEmoji` (`ProfileIcons.tsx:115-125`).
fn badge_emoji(emoji: &str, size: f32) -> El {
    let font_size = profile_badge::emoji_fit(size)
        .map_or(size * profile_badge::EMOJI_SCALE, |(font_size, _)| {
            font_size
        });
    let nudge = (size * profile_badge::NUDGE * 2.0).round() / 2.0;
    let mut style = font(TypeSize::Body);
    style.size = font_size;
    style.weight = weight(WeightName::Semibold);
    style.line_height = size;
    el().w(size)
        .h(size)
        .center()
        .offset(nudge, nudge)
        .child(text(emoji).font(style).color(ink::WHITE).truncate())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_fall_back_to_dots_when_the_icons_do_not_fit() {
        let icons = vec![Some("symbol:star".to_owned()), None, Some("🌿".to_owned())];
        // 26 + 12 + 26 = 64.
        assert_eq!(switcher_icons(&icons, 64.0), icons);
        assert_eq!(switcher_icons(&icons, 63.0), vec![None, None, None]);
    }

    #[test]
    fn a_badge_letter_is_the_first_capital_or_a_question_mark() {
        assert_eq!(badge_letter("  work"), "W");
        assert_eq!(badge_letter("éclair"), "É");
        assert_eq!(badge_letter("   "), "?");
        assert_eq!(icon_symbol(Some("symbol:star")), Some("star"));
        assert_eq!(icon_symbol(Some("🌿")), None);
    }
}
