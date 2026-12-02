// Ported from ardia apps/browser/src/components/plugins/PluginPageBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginPageBar` (PluginPageBar.tsx:25-73): the striped bar a plugin adds over a page, with its host actions
//! around the address of the page.
//!
//! Changes from Ardia:
//! - The stripes are the `dev-stripes-*-ink@2x.png` tile drawn by [`stripe_alpha`] into one wide image, since
//!   Rune has no repeated image. The bar clips it.
//! - The band takes the site colour at once; `useEasedColor` is not built.
//! - The URL menu has Copy Link and Copy Link as Markdown; Paste and Go and Share are not built, because the
//!   fixture has no clipboard reading and no share sheet.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_core::url::clean_url::markdown_link;
use ria_state::plugins::{PageBarButton, PageBarMatch};
use ria_state::shared::url::without_user_info;
use rune::{El, Pixels, PopupItem, PopupMenu, Tx, el, row, text};

use super::fixture::{fixture, update};
use super::page_bar_buttons::{Look, ROW_BUTTON, bar, page_bar_buttons};
use crate::ui::primitives::Divider;
use crate::ui::theme::{TypeSize, font, is_light, toolbar_palette, use_theme, with_mono};

/// `PAGE_BAR_HEIGHT`.
pub const PAGE_BAR_HEIGHT: f32 = bar::HEIGHT;

/// The width of the stripe image: wider than any window, as the bar clips it.
pub const STRIPE_WIDTH: u32 = 2560;
/// The side of the stripe tile in pixels (`@2x` of 28 points).
const TILE: u32 = 56;

/// The alpha of the stripe tile at a pixel: a diagonal band 28 pixels wide with soft edges.
fn stripe_alpha(x: u32, y: u32) -> u8 {
    match (x + TILE - y % TILE) % TILE {
        0 => 159,
        1..=27 => 255,
        28 => 96,
        _ => 0,
    }
}

thread_local! {
    static STRIPES: RefCell<HashMap<bool, Pixels>> = RefCell::new(HashMap::new());
}

/// `STRIPES[ink]`: white stripes for light ink, black for dark, tiled at 2x.
pub fn stripes(light_ink: bool) -> Pixels {
    STRIPES.with(|s| {
        s.borrow_mut()
            .entry(light_ink)
            .or_insert_with(|| {
                let (w, h) = (STRIPE_WIDTH * 2, bar::HEIGHT as u32 * 2);
                let ink = if light_ink { 255 } else { 0 };
                let rgba = (0..h)
                    .flat_map(|y| {
                        (0..w).flat_map(move |x| [ink, ink, ink, stripe_alpha(x % TILE, y)])
                    })
                    .collect();
                let pixels = Pixels::new();
                pixels.set(w, h, rgba);
                pixels
            })
            .clone()
    })
}

/// `showUrlBarMenu` (`omnibox/paste.ts:42-49`): the menu of the address of `tab`.
fn show_url_menu<S: 'static>(tx: &mut Tx, at: (f32, f32), tab: &str) {
    let Some(t) = fixture().tab(tab).cloned() else {
        return;
    };
    let menu = PopupMenu::new()
        .item(PopupItem::new("copy", "Copy Link").symbol("link"))
        .item(PopupItem::new("copyMarkdown", "Copy Link as Markdown").symbol("link"));
    tx.popup_menu(menu, at, move |_: &mut S, picked, tx| {
        let text = match picked {
            Some("copy") => t.url.clone(),
            Some("copyMarkdown") => markdown_link(&t.title, &t.url),
            _ => return,
        };
        update(|f| f.log.push(format!("copy {text}")));
        tx.copy(text);
    });
}

/// `PluginPageBar` (PluginPageBar.tsx:25-70) for the bar `bar` of `tab`.
pub fn plugin_page_bar<S: 'static>(window: &str, tab: &str, bar: &PageBarMatch) -> El {
    let Some(t) = fixture().tab(tab).cloned() else {
        return el();
    };
    let theme = use_theme();
    let palette = toolbar_palette(&theme, t.site_color);
    let light_ink = is_light(palette.text);
    let opacity = if light_ink {
        bar::STRIPE_LIGHT_INK
    } else {
        bar::STRIPE_DARK_INK
    };
    let buttons = &bar.spec.buttons;
    let at = buttons.iter().position(|b| *b == PageBarButton::Address);
    let (leading, trailing) = match at {
        Some(i) => (&buttons[..i], &buttons[i + 1..]),
        None => (&buttons[..0], &buttons[..]),
    };
    let active =
        (t.popover == Some(PageBarButton::SiteControls)).then_some(PageBarButton::SiteControls);
    let url_style = with_mono(font(TypeSize::Small));
    let label = text(without_user_info(&bar.url))
        .font(rune::TextStyle {
            size: bar::URL_SIZE,
            ..url_style
        })
        .color(palette.text)
        .truncate_middle()
        .shrink();
    let menu_tab = tab.to_owned();
    let mut label_area = row()
        .key(format!("plugin-page-bar-url-{window}-{tab}"))
        .grow(1.0)
        .shrink()
        .h(ROW_BUTTON)
        .center_y()
        .pl(bar::URL_GAP)
        .pr(bar::GROUP_GAP)
        .child(label)
        .on_secondary_press(move |_: &mut S, at, tx| {
            show_url_menu::<S>(tx, (at.x, at.y), &menu_tab)
        });
    if at.is_some() {
        let (w, t) = (window.to_owned(), tab.to_owned());
        label_area = label_area
            .role("button")
            .label("Edit Address")
            .no_window_drag()
            .on_press(move |_: &mut S| {
                update(|f| f.run_host_action(PageBarButton::Address, &w, &t))
            });
    }
    let side = |buttons: &[PageBarButton]| {
        page_bar_buttons::<S>(window, tab, buttons, &palette, Look::Row, active, None)
    };
    let content = row()
        .w_full()
        .h_full()
        .center_y()
        .pl(bar::LEADING_EDGE)
        .pr(bar::TRAILING_EDGE)
        .children((!leading.is_empty()).then(|| side(leading)))
        .child(label_area)
        .child(side(trailing));
    let mut out = el()
        .key(format!("plugin-page-bar-{window}-{tab}"))
        .label(format!("{} page bar", bar.plugin))
        .w_full()
        .h(PAGE_BAR_HEIGHT)
        .clip_rounded(0.0);
    if let Some(band) = palette.background {
        out = out.fill(band);
    }
    out.child(
        el().absolute(0.0, 0.0)
            .size(STRIPE_WIDTH as f32, PAGE_BAR_HEIGHT)
            .pixels(&stripes(light_ink))
            .opacity(opacity)
            .inert(),
    )
    .child(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .window_drag(),
    )
    .child(content)
    .child(
        Divider::new()
            .color(palette.divider)
            .build()
            .pin(Some(0.0), None, Some(0.0), Some(0.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tile_repeats_and_has_soft_edges() {
        assert_eq!(stripe_alpha(0, 0), 159);
        assert_eq!(stripe_alpha(27, 0), 255);
        assert_eq!(stripe_alpha(28, 0), 96);
        assert_eq!(stripe_alpha(29, 0), 0);
        assert_eq!(stripe_alpha(0, 28), 96);
        assert_eq!(stripe_alpha(5, 5 + TILE), stripe_alpha(5, 5));
    }
}
