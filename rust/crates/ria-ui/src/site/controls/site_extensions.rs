// Ported from ardia apps/browser/src/components/site/SiteExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Extensions section of Site Controls: the Manage link and a grid of the window's extensions with the Add
//! tile.
//!
//! Changes from Ardia:
//! - The extensions, their icons and every action come from the extensions toolbar fixture
//!   ([`crate::extensions::toolbar::fixture`]); an action writes a line to its log.
//! - A tile measures its window rect on layout ([`anchors::measured`]), and the press reads it back, in place of
//!   `measureInWindow` at press time.

use std::rc::Rc;

use rune::{El, PopupItem, PopupMenu, Tx, el};

use super::parts::{extension_tile, site_panel, tile_grid};
use crate::extensions::toolbar::anchors;
use crate::extensions::toolbar::button::show_extension_menu;
use crate::extensions::toolbar::fixture::{Extension, fixture, icon_pixels, update};
use crate::sidebar::kit::labels::section_label;
use crate::ui::controls::{Lit, TextButton, TextLook};
use crate::ui::floating::popover::panel as metrics;
use crate::ui::theme::{Theme, opacity};

/// The anchor slot of a grid tile, apart from the toolbar's slots.
fn slot(id: &str) -> String {
    format!("site-controls:{id}")
}

/// `EXTENSION_LIST_ITEMS` (`actions.ts`): the list commands of the Add tile's menu.
fn list_menu() -> PopupMenu {
    PopupMenu::new()
        .item(PopupItem::new("add", "Add Extension\u{2026}").symbol("plus"))
        .item(PopupItem::new("manage", "Manage Extensions\u{2026}").symbol("puzzlepiece.extension"))
        .item(PopupItem::new("pin", "Pin Extensions\u{2026}").symbol("pin"))
}

/// The grid name of an extension (SiteExtensions.tsx:69).
pub fn tile_name(ext: &Extension) -> String {
    let title = if ext.action_title.is_empty() {
        &ext.name
    } else {
        &ext.action_title
    };
    if ext.pinned {
        format!("{title} (pinned)")
    } else {
        title.clone()
    }
}

/// `SiteExtensions` (SiteExtensions.tsx:12-55) for `window`. `close` closes the panel.
pub fn site_extensions<S: 'static>(
    theme: &Theme,
    window: &str,
    columns: usize,
    close: fn(&mut S),
) -> El {
    let f = fixture();
    let tab = f.window(window).map(|w| w.tab.clone()).unwrap_or_default();
    let manage = {
        let window = window.to_string();
        TextButton {
            label: Some("Manage Extensions".into()),
            pad: 0.0,
            size: Some(crate::ui::theme::TypeSize::Caption),
            ..TextButton::new("Manage")
        }
        .look(TextLook::Link)
        .build(theme, &Lit::new(false), move |s: &mut S| {
            close(s);
            update(|f| f.run_list_choice(&window, "manage"));
        })
    };
    let mut cells: Vec<El> = f
        .window_extensions(window)
        .iter()
        .map(|ext| grid_tile::<S>(theme, window, &tab, ext, close))
        .collect();
    let add = {
        let (window, menu_window) = (window.to_string(), window.to_string());
        extension_tile(
            theme,
            "add",
            "Add Extension",
            None,
            "plus",
            move |s: &mut S, _| {
                close(s);
                update(|f| f.run_list_choice(&window, "add"));
            },
            Some(Rc::new(
                move |_: &mut S, p: rune::PointerPress, tx: &mut Tx| {
                    let window = menu_window.clone();
                    tx.popup_menu(list_menu(), (p.x, p.y), move |s: &mut S, picked, _| {
                        if let Some(choice) = picked {
                            close(s);
                            update(|f| f.run_list_choice(&window, choice));
                        }
                    });
                },
            )),
        )
    };
    cells.push(add);
    rune::col()
        .key("site-extensions")
        .w_full()
        .child(section_label(
            theme,
            "Extensions",
            metrics::INSET,
            site_panel::SECTION_TOP,
            site_panel::SECTION_GAP,
            Some(manage),
        ))
        .child(tile_grid(columns, cells))
}

/// `ExtensionGridTile` (SiteExtensions.tsx:58-82).
fn grid_tile<S: 'static>(
    theme: &Theme,
    window: &str,
    tab: &str,
    ext: &Extension,
    close: fn(&mut S),
) -> El {
    let icon = ext.action_icon.clone().or(ext.icon.clone()).map(|key| {
        el().pixels(&icon_pixels(&key))
            .size(18.0, 18.0)
            .opacity(if ext.enabled { 1.0 } else { opacity::DISABLED })
            .inert()
    });
    let press = {
        let (window, tab, ext) = (window.to_string(), tab.to_string(), ext.clone());
        move |s: &mut S, tx: &mut Tx| {
            let at = anchors::anchor(&window, &tab, &slot(&ext.id));
            close(s);
            if !update(|f| f.activate(&window, &ext, at, None)) {
                show_extension_menu::<S>(tx, (at.x, at.y + at.height), &window, &ext);
            }
        }
    };
    let menu = {
        let (window, ext) = (window.to_string(), ext.clone());
        move |_: &mut S, p: rune::PointerPress, tx: &mut Tx| {
            show_extension_menu::<S>(tx, (p.x, p.y), &window, &ext);
        }
    };
    let tile = extension_tile(
        theme,
        &ext.id,
        &tile_name(ext),
        icon,
        "puzzlepiece.extension",
        press,
        Some(Rc::new(menu)),
    );
    anchors::measured::<S>(tile, window, tab, &slot(&ext.id))
}
