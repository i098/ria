// Ported from ardia apps/browser/src/components/unread/UnreadBadge.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The unread count in a row and the unread badge on a tile (`components/unread/UnreadBadge.tsx`).
//!
//! Changes from Ardia:
//! - `useShownUnread` keeps the last drawn value on screen while a spring fades it out. Rune does this itself: an
//!   element that leaves the tree plays its exit transition first, so a view that returns `None` hides the badge.
//! - `onDrawn` is not ported: Rune hands a view no callback for "is on screen", and a row can read the same unread
//!   value it passed in. It returns when a screen needs it.

use ria_state::shared::color::{is_hex_color, is_light};
use ria_state::shared::unread::Unread;
use rune::tok::TextStyle;
use rune::{Align, El, Transition, el, text};

use super::source::UnreadSource;
use super::tokens::{
    DOT, HIDDEN_SCALE, INLINE_GAP, Place, TILE_DOT_INSET, TILE_INSET, UnreadColors,
    WEIGHT_SEMIBOLD, capsule, motion, pill, unread_colors,
};

/// `useInkColors` (`UnreadBadge.tsx:25-28`): colours for light ink when `ink` is a light hex colour, else for the theme.
fn ink_colors(dark: bool, ink: Option<&str>) -> UnreadColors {
    unread_colors(ink.filter(|c| is_hex_color(c)).map_or(dark, is_light))
}

/// The enter and exit of a badge (`useShownUnread`, `UnreadBadge.tsx:11-23`): scale from `hiddenScale` and fade.
fn shown() -> Transition {
    Transition::scale(HIDDEN_SCALE)
        .allow_small_scale()
        .springs(motion())
}

fn dot(colors: &UnreadColors) -> El {
    el().size(DOT, DOT).radius(DOT / 2.0).fill(colors.row_dot)
}

/// `UnreadPill` (`UnreadBadge.tsx:30-49`).
fn unread_pill(label: &str, place: Place, colors: &UnreadColors) -> El {
    let p = pill(place);
    // `...tabularNums` is `fontVariant: ["tabular-nums"]`.
    let style = TextStyle::new(p.font_size, WEIGHT_SEMIBOLD)
        .lh(p.line)
        .features("'tnum' 1");
    el().h(p.height)
        .min_w(p.height)
        .radius(capsule(p.height))
        .px(p.pad_x)
        .center()
        .fill(if place == Place::Tile {
            colors.tile_fill
        } else {
            colors.row_fill
        })
        .child(
            text(label.to_owned())
                .font(style)
                .align(Align::Center)
                .single_line()
                .color(colors.row_ink),
        )
}

/// `UnreadCount` (`UnreadBadge.tsx:51-65`): a dot or a count after a row's title, or nothing.
pub fn unread_count(dark: bool, unread: Option<&Unread>, ink: Option<&str>) -> Option<El> {
    let unread = unread?;
    let colors = ink_colors(dark, ink);
    let body = match unread {
        Unread::Dot => dot(&colors),
        Unread::Count { label } => unread_pill(label, Place::Row, &colors),
    };
    Some(el().ml(INLINE_GAP).transition(shown()).child(body))
}

/// `TileUnread` (`UnreadBadge.tsx:67-82`): a dot or a count in the top right of a tile, or nothing.
pub fn tile_unread(src: &dyn UnreadSource, tab_id: &str) -> Option<El> {
    let unread = src.unread(tab_id)?;
    let colors = ink_colors(src.dark(), None);
    let (inset, body) = match &unread {
        Unread::Dot => (TILE_DOT_INSET, dot(&colors)),
        Unread::Count { label } => (TILE_INSET, unread_pill(label, Place::Tile, &colors)),
    };
    Some(
        el().pin(None, Some(inset), Some(inset), None)
            .transition(shown())
            .child(body),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_ink_picks_the_colour_set_and_no_value_draws_nothing() {
        let dark = unread_colors(true).row_fill;
        let light = unread_colors(false).row_fill;
        assert_eq!(ink_colors(true, None).row_fill, dark);
        // `unreadColors(isLight(ink))`: light ink sits on a dark row, so it gets the set made for dark.
        assert_eq!(ink_colors(false, Some("#FFFFFF")).row_fill, dark);
        assert_eq!(ink_colors(true, Some("#000000")).row_fill, light);
        assert_eq!(
            ink_colors(true, Some("red")).row_fill,
            dark,
            "a non-hex ink falls back to the theme"
        );
        assert!(unread_count(true, None, None).is_none());
    }
}
