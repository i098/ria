// Ported from ardia apps/browser/src/components/favicon/Favicon.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The glyph, favicon and unread section of the kit gallery (`RIA_OPEN=kit-gallery`). Ardia has no such screen: it
//! shows every state of these three parts on a dark and a light panel, so a state can be checked by eye.

use rune::tok::TextStyle;
use rune::{Color, El, col, el, row, text};

use super::favicon::{FaviconProps, Look, favicon, new_tab_icon};
use super::source::{DEMO, PlaceholderFavicons};
use crate::glyph::cap_centered_letter::cap_centered_letter;
use crate::unread::source::{PlaceholderUnread, UnreadSource};
use crate::unread::unread_badge::{tile_unread, unread_count};

fn hex(value: &str) -> Color {
    rune::color::hex(value).expect("static colour")
}

fn label(look: &Look, content: &str) -> El {
    text(content.to_owned())
        .font(TextStyle::new(11.0, 400.0))
        .color(look.text_secondary)
}

fn titled(look: &Look, title: &str, samples: Vec<El>) -> El {
    col()
        .gap(6.0)
        .child(label(look, title))
        .child(row().gap(14.0).items_center().children(samples))
}

/// The favicon states at one size: real image, template with stroke, fallback letter, globe, new tab mark, bundled
/// icon, and an image that fails to load.
fn favicon_samples(src: &PlaceholderFavicons, size: f32) -> Vec<El> {
    let with = |url: &str| {
        let mut p = FaviconProps::new(url);
        p.size = size;
        p.profile_id = Some("gallery".to_owned());
        favicon(src, &p)
    };
    vec![
        with(DEMO[0].0),
        with(DEMO[1].0),
        with(DEMO[2].0),
        with("https://nothing.example/"),
        with("https://192.168.0.1/"),
        with(""),
        with("https://github.com/"),
        with(DEMO[3].0),
    ]
}

fn panel(dark: bool) -> El {
    let look = Look::of(dark);
    let favicons = PlaceholderFavicons::themed(dark);
    let unread = PlaceholderUnread::themed(dark);
    let ink = look.text_primary;

    let letters: Vec<El> = [14.0_f64, 20.0, 32.0]
        .iter()
        .map(|&box_| {
            let tile = el()
                .size(box_ as f32, box_ as f32)
                .radius(box_ as f32 * 0.32)
                .fill(look.favicon_tile);
            tile.child(cap_centered_letter(
                box_,
                (box_ * 0.64).round(),
                600.0,
                ink,
                0.0,
                0.0,
                "A",
            ))
        })
        .collect();

    let rows: Vec<El> = ["0", "1", "2"]
        .iter()
        .map(|id| {
            let title = text("Inbox".to_owned())
                .font(TextStyle::new(13.0, 400.0))
                .color(look.text_primary);
            row()
                .items_center()
                .w(150.0)
                .child(title)
                .children(unread_count(dark, unread.unread(id).as_ref(), None))
        })
        .collect();
    let tiles: Vec<El> = ["0", "1", "2"]
        .iter()
        .map(|id| {
            let tile = el()
                .size(40.0, 40.0)
                .radius(8.0)
                .fill(look.favicon_tile)
                .center();
            let tile = tile.child(new_tab_icon(&look, 16.0, 1.0));
            tile.children(tile_unread(&*unread, id))
        })
        .collect();

    col()
        .gap(16.0)
        .padding(16.0)
        .radius(10.0)
        .fill(if dark { hex("#1E1E22") } else { hex("#F4F4F6") })
        .child(label(&look, if dark { "Dark" } else { "Light" }))
        .child(titled(&look, "Glyph letters, boxes 14, 20 and 32", letters))
        .child(titled(
            &look,
            "Favicons at 16: image, template, stroke, letter, IP globe, new tab, bundled, broken",
            favicon_samples(&favicons, 16.0),
        ))
        .child(titled(
            &look,
            "Favicons at 24",
            favicon_samples(&favicons, 24.0),
        ))
        .child(titled(&look, "Unread in a row: count, dot, 99+", rows))
        .child(titled(&look, "Unread on a tile: count, dot, 99+", tiles))
}

/// The glyph, favicon and unread section: a dark and a light panel.
pub fn gallery() -> El {
    col().gap(16.0).child(panel(true)).child(panel(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_without_panicking_in_both_themes() {
        let _ = gallery();
    }
}
