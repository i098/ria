// Ported from ardia apps/browser/src/components/toolbar/DeveloperBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `DeveloperBar`: the striped bar that replaces the toolbar of a pane in developer mode. Site Controls, the full
//! address in monospace (a press opens the command bar, a secondary press the url menu), Copy URL, the developer
//! tools, the extensions overflow and the split sides menu.
//!
//! Changes from Ardia:
//! - The stripes are the tile of the plugin page bar ([`stripes`]), one wide image, since Rune has no repeated image.
//! - The band takes the site colour at once; `useEasedColor` is the spring of the toolbar band (#319).
//! - `showUrlBarMenu` has Copy and Copy as Markdown, as the toolbar of #319: its share and edit items need stores
//!   that are not ported.
//! - The split sides menu opens an empty split pane: the placeholder split source has no side.
//! - The extensions overflow does not note its press: `OverflowButton` has no `onActivate`.

use ria_core::url::clean_url::markdown_link;
use ria_state::shared::url::without_user_info;
use rune::{El, PopupItem, PopupMenu, Tx, el, row, text};

use super::developer_tools::developer_tools_buttons;
use super::icons::{DeveloperIcon, row_button};
use super::state::{DeveloperPress, with_store, with_store_mut};
use crate::commands::shortcuts::with_shortcut;
use crate::extensions::toolbar::overflow::OverflowButton;
use crate::host::Host;
use crate::plugins::chrome::page_bar::{STRIPE_WIDTH, stripes};
use crate::plugins::chrome::page_bar_buttons::{DEVELOPER_BAR_ANCHOR, ROW_BUTTON, bar};
use crate::toolbar::bar::handlers;
use crate::toolbar::bar::state::Pane;
use crate::toolbar::bar::toolbar::pane_palette;
use crate::ui::primitives::Divider;
use crate::ui::theme::{TypeSize, font, is_light, use_theme, with_mono};

/// `SPLIT_SIDES` (state/site/developerMode.ts:57-62): the side, the title and the symbol of each item.
const SPLIT_SIDES: [(&str, &str, &str); 4] = [
    (
        "right",
        "Add Right Split",
        "rectangle.righthalf.inset.filled",
    ),
    ("left", "Add Left Split", "sidebar.left"),
    ("top", "Add Top Split", "rectangle.split.1x2"),
    (
        "bottom",
        "Add Bottom Split",
        "rectangle.bottomhalf.inset.filled",
    ),
];

fn note(press: DeveloperPress) {
    with_store_mut(|s| s.note_press(press));
}

/// `showUrlBarMenu` (state/omnibox/paste.ts:42-50), cut to the copy items.
fn url_menu<S: 'static>(tx: &mut Tx, at: (f32, f32), url: String, title: String) {
    let menu = PopupMenu::new()
        .item(PopupItem::new("copy", "Copy"))
        .item(PopupItem::new("copyMarkdown", "Copy as Markdown"));
    tx.popup_menu(menu, at, move |_: &mut S, picked, tx| match picked {
        Some("copy") => tx.copy(url),
        Some("copyMarkdown") => tx.copy(markdown_link(&title, &url)),
        _ => {}
    });
}

/// `showSplitSidesMenu` (state/site/developerMode.ts:64-72): a separator after the first two sides.
fn split_sides_menu<S: Host>(tx: &mut Tx, anchor: String) {
    let item =
        |(side, title, symbol): (&str, &str, &str)| PopupItem::new(side, title).symbol(symbol);
    let menu = PopupMenu::new()
        .item(item(SPLIT_SIDES[0]))
        .item(item(SPLIT_SIDES[1]))
        .separator()
        .item(item(SPLIT_SIDES[2]))
        .item(item(SPLIT_SIDES[3]));
    tx.popup_menu(menu, anchor, move |s: &mut S, picked, tx| {
        if picked.is_some() {
            s.ui_mut().split.open_pane(tx);
        }
    });
}

/// `DeveloperBar` (DeveloperBar.tsx:29-83) of `pane` in `window`.
pub fn developer_bar<S: Host>(window: &str, pane: &Pane) -> El {
    let theme = use_theme();
    let palette = pane_palette(&theme, pane);
    let tab = pane.tab.as_str();
    let light_ink = is_light(palette.text);
    let opacity = if light_ink {
        bar::STRIPE_LIGHT_INK
    } else {
        bar::STRIPE_DARK_INK
    };
    let divider = || {
        Divider::new()
            .vertical()
            .length(bar::DIVIDER_LENGTH)
            .color(palette.divider)
            .build()
            .mx(bar::GROUP_GAP)
    };

    let site_tab = tab.to_owned();
    let site_controls = row_button::<S>(
        format!("developer-bar-{tab}-info"),
        DeveloperIcon::Info,
        &palette,
        bar::GLYPH,
        pane.site_controls,
        "Site Controls".to_owned(),
        move |s: &mut S, _: &mut Tx| {
            note(DeveloperPress::SiteControls);
            handlers::toggle_site_controls(s, &site_tab);
        },
    );

    let url_style = with_mono(font(TypeSize::Small));
    let label = text(without_user_info(&pane.url))
        .font(rune::TextStyle {
            size: bar::URL_SIZE,
            ..url_style
        })
        .color(palette.text)
        .truncate_middle()
        .shrink();
    let (press_tab, menu_url, menu_title) = (tab.to_owned(), pane.url.clone(), pane.title.clone());
    let address = row()
        .key(format!("developer-bar-url-{tab}"))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h(ROW_BUTTON)
        .center_y()
        .pl(bar::URL_GAP)
        .pr(bar::GROUP_GAP)
        .role("button")
        .label("Edit Address")
        .no_window_drag()
        .child(label)
        .on_press_tx(move |s: &mut S, _: &mut Tx| {
            note(DeveloperPress::Address);
            handlers::open_command_bar(s, &press_tab);
        })
        .on_secondary_press(move |_: &mut S, at, tx| {
            url_menu::<S>(tx, (at.x, at.y), menu_url.clone(), menu_title.clone())
        });

    let copy_url = pane.url.clone();
    let copy = row_button::<S>(
        format!("developer-bar-{tab}-link"),
        DeveloperIcon::Link,
        &palette,
        bar::GLYPH,
        false,
        with_shortcut("Copy URL", with_store(|s| s.copy_hint())),
        move |_: &mut S, tx: &mut Tx| {
            note(DeveloperPress::CopyLink);
            tx.copy(copy_url.clone());
        },
    );
    let extensions = OverflowButton {
        slot: DEVELOPER_BAR_ANCHOR.into(),
        asset: Some(crate::plugins::chrome::page_bar_buttons::icon_pixels(
            ria_state::plugins::PageBarButton::Extensions,
            palette.icon,
        )),
        glyph: Some(bar::EXTENSIONS_GLYPH),
        ..OverflowButton::new(window, tab, Vec::new())
    }
    .build::<S>();
    let split = with_store(|s| s.split_available()).then(|| {
        let key = format!("developer-bar-{tab}-split");
        let anchor = key.clone();
        row_button::<S>(
            key,
            DeveloperIcon::Split,
            &palette,
            bar::GLYPH,
            false,
            "Split View Options".to_owned(),
            move |_: &mut S, tx: &mut Tx| {
                note(DeveloperPress::Split);
                split_sides_menu::<S>(tx, anchor.clone());
            },
        )
    });

    let trailing = row()
        .center_y()
        .child(copy)
        .child(divider())
        .children(
            developer_tools_buttons::<S>(tab, &palette, bar::GLYPH)
                .map(|b| [b, divider()])
                .into_iter()
                .flatten(),
        )
        .child(extensions)
        .children(split);
    let content = row()
        .w_full()
        .h_full()
        .center_y()
        .pl(bar::LEADING_EDGE)
        .pr(bar::TRAILING_EDGE)
        .child(site_controls)
        .child(address)
        .child(trailing);

    let mut out = el()
        .key(format!("developer-bar-{tab}"))
        .label("Developer Bar")
        .w_full()
        .h(bar::HEIGHT)
        .clip_rounded(0.0);
    if let Some(band) = palette.background {
        out = out.fill(band);
    }
    out.child(
        el().absolute(0.0, 0.0)
            .size(STRIPE_WIDTH as f32, bar::HEIGHT)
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
