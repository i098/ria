// Ported from ardia apps/browser/src/components/onboarding/previews/MockPages.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The mock pages of the previews: an article with its colour band, scenic hero, heading, byline and body, and the
//! New Tab page with its search field and tiles.
//!
//! Changes from Ardia:
//! - Rune places out-of-flow parts in points, so [`page`] takes the width of its card to resolve the percentages
//!   of the hero and the 84% text column.

use rune::{El, col, el, row};

use super::content::{Article, TABS};
use super::geometry::{Geo, HAIRLINE};
use super::kit::{favicon, glyph, label, size_of};
use super::look::{Look, pick};
use super::tokens::{borrowed, hx, mock_ntp};
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, display, radius, space};

/// The height of the site band of an article (MockPages.tsx:31).
const BAND_H: f32 = 58.0;
/// The height of the hero of an article (MockPages.tsx:43).
const HERO_H: f32 = 168.0;
/// The share of the card the text column takes, and its widest (MockPages.tsx:42).
const COLUMN_SHARE: f32 = 0.84;
const COLUMN_MAX: f32 = 600.0;
/// The site links in the band (MockPages.tsx:36).
const LINKS: [&str; 3] = ["Journal", "Maps", "About"];
/// The number and size of the New Tab tiles (MockPages.tsx:84-86).
const TILES: usize = 6;
const TILE: f32 = 46.0;
const TILE_ICON: f32 = 22.0;

/// A disc `size` design points across, its top left at `x`, `y`.
fn disc(g: Geo, x: f32, y: f32, w: f32, h: f32, r: f32, color: rune::Color) -> El {
    el().absolute(x * g.s, y * g.s)
        .size(w * g.s, h * g.s)
        .radius(r * g.s)
        .fill(color)
}

/// `Hero` (MockPages.tsx:12-23): sky, sun, far and near hills and sea, `width` × `height` design points.
pub fn hero(g: Geo, look: &Look, a: &Article, width: f32, height: f32) -> El {
    let h = &a.hero;
    let sun = height * 0.26;
    let hill_h = height * 1.4;
    let hill_r = height * 0.9;
    el().w(width * g.s)
        .h(height * g.s)
        .radius(radius(RadiusName::Panel) * g.s)
        .clip_rounded(radius(RadiusName::Panel) * g.s)
        .fill(hx(pick(look, h.sky)))
        .child(disc(
            g,
            width * 0.82 - sun,
            height * 0.16,
            sun,
            sun,
            height * 0.13,
            hx(pick(look, h.sun)),
        ))
        .child(disc(
            g,
            -width * 0.2,
            height * 0.42,
            width * 0.9,
            hill_h,
            hill_r,
            hx(pick(look, h.far)),
        ))
        .child(disc(
            g,
            width * 0.35,
            height * 0.52,
            width * 0.95,
            hill_h,
            hill_r,
            hx(pick(look, h.near)),
        ))
        .child(
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(height * 0.2 * g.s)
                .fill(hx(pick(look, h.sea))),
        )
}

/// `Page` (MockPages.tsx:25-56): article `a` filling a card `width` design points wide from `top`, with
/// `children` under the body. Ardia's defaults are `a = NOTES` and `top = 0`.
pub fn page(g: Geo, look: &Look, a: &Article, top: f32, width: f32, children: Vec<El>) -> El {
    let column = (width * COLUMN_SHARE).min(COLUMN_MAX);
    let band = row()
        .h(BAND_H * g.s)
        .fill(hx(pick(look, a.band)))
        .items_center()
        .justify_between()
        .px(space::HUGE * g.s)
        .child(
            label(g, size_of(TypeSize::Large), look.ink, a.site)
                .weight_value(700.0)
                .family("Georgia")
                .build(),
        )
        .child(
            row().gap(space::XL * g.s).children(
                LINKS
                    .iter()
                    .map(|n| label(g, size_of(TypeSize::Caption), look.ink_dim, *n).build()),
            ),
        );
    let heading = col()
        .gap(space::XS * g.s)
        .child(
            label(g, display::title().size, look.ink, a.title)
                .weight_value(700.0)
                .family("Georgia")
                .lines(2)
                .build(),
        )
        .child(label(g, size_of(TypeSize::Caption), look.ink_faint, a.byline).build());
    let body = label(g, size_of(TypeSize::Small), look.ink_dim, a.body)
        .lines(4)
        .line_height(prose_line_height::body())
        .build();
    let text = col()
        .self_center()
        .w(column * g.s)
        .pt(space::XXXL * g.s)
        .gap(space::L * g.s)
        .child(hero(g, look, a, column, HERO_H))
        .child(heading)
        .child(body)
        .children(children);
    col()
        .pin(Some(0.0), Some(top * g.s), Some(0.0), Some(0.0))
        .fill(look.page)
        .inert()
        .child(band)
        .child(text)
}

/// `NewTabPage` (MockPages.tsx:58-94): the search field and the first six tiles on the card colour, in a card
/// `width` design points wide, from `top`.
pub fn new_tab_page(g: Geo, look: &Look, top: f32, width: f32) -> El {
    let t = &look.t;
    let bar_w = mock_ntp::BAR_MAX_WIDTH.min(width - 60.0);
    let bar = row()
        .mt(mock_ntp::BAR_TOP * g.s)
        .w(bar_w * g.s)
        .h(borrowed::bar_bottom::HERO_HEIGHT * g.s)
        .radius(borrowed::NTP_BAR_RADIUS * g.s)
        .fill(t.ntp_bar_solid)
        .border(HAIRLINE, t.ntp_bar_border)
        .items_center()
        .pl(borrowed::bar_bottom::HERO_LEFT * g.s)
        .pr(borrowed::bar_bottom::HERO_RIGHT * g.s)
        .gap(space::M * g.s)
        .child(glyph(
            g,
            "magnifyingglass",
            14.0,
            t.text_secondary,
            WeightName::Medium,
            Some(18.0),
        ))
        .child(
            label(
                g,
                size_of(TypeSize::Title),
                t.placeholder,
                "Search or enter address",
            )
            .build(),
        );
    let tiles =
        row()
            .gap(space::XL * g.s)
            .mt(space::HUGE * g.s)
            .children(TABS[..TILES].iter().map(|tab| {
                el().size(TILE * g.s, TILE * g.s)
                    .radius(radius(RadiusName::Panel) * g.s)
                    .fill(t.pinned_resting)
                    .items_center()
                    .justify_center()
                    .child(favicon(g, tab, TILE_ICON))
            }));
    col()
        .pin(Some(0.0), Some(top * g.s), Some(0.0), Some(0.0))
        .items_center()
        .fill(look.card)
        .inert()
        .child(bar)
        .child(tiles)
}
