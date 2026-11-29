// Ported from ardia packages/shell/ios/ContextMenuArea.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The context menu as Rune draws it: the area that opens a menu on a secondary press (`ContextMenuArea`), and
//! the open cascade with its rows, swatches, checkmarks, key hints and submenus (`MenusModule.swift:116-156`).
//!
//! Changes from Ardia:
//! - `NSMenu` draws, places and drives the menu; here Rune draws it over the window, [`super::geometry`] places
//!   it and [`super::keyboard`] maps the keys.
//! - Rune sends a secondary press only to the nearest element that takes it, so an area takes the presses of the
//!   rows inside it that open no menu of their own; with [`captured`] it takes them from rows that do.
//! - Control-click is a secondary press in Rune; the middle button is left to `on_middle_press`.

use rune::{El, KeyEvent, PointerPress, ScrollSpec, Tx, col, el, row, text};

use super::geometry::{PAD, ROW, menu_size, place_child, place_root, row_tops};
use super::keyboard::nav_of;
use super::source::{
    MenuAction, MenuItem, MenuKind, OpenMenu, level_items, read, shown, submenu, write,
};
use crate::host::{Host, TabAction};
use crate::ui::floating::{MenuRow, menu_separator, popover_surface};
use crate::ui::primitives::{Swatch, symbol};
use crate::ui::theme::look::{TypeSize, text_style};
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::{Theme, WeightName};

/// The key of the open menu's layer; it takes the keys while the menu shows.
pub const MENU_KEY: &str = "context-menu";

/// `ContextMenuArea`: a secondary press or Control-click on `body` opens the menu of `kind` at the pointer.
pub fn context_area<S: Host>(body: El, kind: MenuKind) -> El {
    body.on_secondary_press(move |_: &mut S, p: PointerPress, _: &mut Tx| {
        write(|m| {
            m.apply(MenuAction::Open {
                kind: kind.clone(),
                at: [p.x, p.y],
            })
        });
    })
}

/// `ContextMenuArea(capturesDescendants:)`: the kind a child area opens. A parent that captures its descendants
/// passes its own kind, and the child's press opens the parent's menu.
pub fn captured(own: MenuKind, parent: Option<&MenuKind>) -> MenuKind {
    parent.cloned().unwrap_or(own)
}

/// Run a menu action and route a choice that closes the menu to the window.
fn apply<S: Host>(state: &mut S, action: MenuAction) {
    if let Some((kind, id)) = write(|m| m.apply(action)) {
        route(state, &kind, &id);
    }
}

/// The choices the window itself runs: page navigation, and the rows that open a tab.
fn route<S: Host>(state: &mut S, kind: &MenuKind, id: &str) {
    match (kind, id) {
        (MenuKind::Page(_), "back") => state.tab(TabAction::Back),
        (MenuKind::Page(_), "forward") => state.tab(TabAction::Forward),
        (MenuKind::Page(_), "reload") => state.tab(TabAction::Reload),
        (MenuKind::Page(hit), "tab") => {
            if let Some(link) = &hit.link {
                state.tab(TabAction::NewTab);
                state.tab(TabAction::Go(link.clone()));
            }
        }
        (MenuKind::Sidebar, "newTab") => state.tab(TabAction::NewTab),
        _ => {}
    }
}

/// The open cascade over the room at `room` (`[x, y, width, height]` in window points), or `None` when no menu is
/// open. A press outside the menus, or Escape at the root, closes it without a choice.
pub fn popup<S: Host>(room: [f32; 4]) -> Option<El> {
    let open = read(|m| m.open.clone())?;
    let at = [open.at[0] - room[0], open.at[1] - room[1]];
    let room = [room[2], room[3]];
    let theme = use_theme();
    let mut panels = Vec::new();
    let mut parent: Option<[f32; 4]> = None;
    for level in 0..=open.path.len() {
        let items = level_items(&open.items, &open.path[..level]);
        let size = menu_size(&items, open.alt);
        let rect = match parent {
            None => place_root(at, size, room),
            Some(p) => {
                let above = level_items(&open.items, &open.path[..level - 1]);
                let top = row_tops(&above, open.alt)
                    .into_iter()
                    .find(|(i, _)| *i == open.path[level - 1])
                    .map_or(PAD, |(_, t)| t);
                place_child(p, top, size, room)
            }
        };
        panels.push(panel::<S>(&theme, &open, level, &items, rect));
        parent = Some(rect);
    }
    let scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_background_press(|s: &mut S| apply(s, MenuAction::Cancel))
        .on_secondary_press(|s: &mut S, _: PointerPress, _: &mut Tx| apply(s, MenuAction::Cancel));
    Some(
        el().key(MENU_KEY)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .focusable(true)
            .autofocus()
            .on_key(|s: &mut S, e: &KeyEvent, _: &mut Tx| {
                write(|m| m.apply(MenuAction::Modifiers { alt: e.mods.alt }));
                let Some(nav) = nav_of(e) else { return false };
                apply(s, MenuAction::Key(nav));
                true
            })
            .child(scrim)
            .children(panels),
    )
}

/// One menu of the cascade at `rect`: its shown rows, scrolling when the room cuts it.
fn panel<S: Host>(
    theme: &Theme,
    open: &OpenMenu,
    level: usize,
    items: &[MenuItem],
    rect: [f32; 4],
) -> El {
    // `NSMenu` keeps titles in one column: when any row has an image, a row without one gets an empty slot.
    let slot = items
        .iter()
        .any(|i| i.checked || i.swatch.is_some() || i.symbol.is_some());
    let rows = shown(items, open.alt).into_iter().map(|i| {
        let item = &items[i];
        if item.separator {
            return menu_separator();
        }
        let lit = open.highlight.get(level).copied().flatten() == Some(i)
            || open.path.get(level) == Some(&i);
        menu_row::<S>(theme, item, level, i, lit, slot)
    });
    // The surface fits its content, so the rows are sized to the placed rectangle.
    let body = col()
        .w(rect[2])
        .h(rect[3])
        .py(PAD)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .children(rows);
    el().key(format!("{MENU_KEY}-{level}"))
        .absolute(rect[0], rect[1])
        .w(rect[2])
        .h(rect[3])
        .child(popover_surface(false, || body))
}

/// A row: checkmark or swatch or icon, title, key hint or submenu chevron. The keyboard highlight fills it; the
/// pointer draws the row's own hover fill, so the two stay apart.
fn menu_row<S: Host>(
    theme: &Theme,
    item: &MenuItem,
    level: usize,
    index: usize,
    lit: bool,
    slot: bool,
) -> El {
    let mut row_el = MenuRow::new(item.title.clone())
        .min_height(ROW)
        .disabled(!item.enabled)
        .selected(lit);
    if item.checked {
        row_el = row_el.leading(symbol(
            "checkmark",
            12.0,
            WeightName::Semibold,
            theme.text_primary,
        ));
    } else if let Some((light, dark)) = item.swatch {
        row_el = row_el.leading(
            Swatch::new(false, theme.accent)
                .fill(if theme.dark { dark } else { light })
                .size(12.0)
                .build(),
        );
    } else if let Some(name) = &item.symbol {
        row_el = row_el.icon(name.clone());
    } else if slot {
        row_el = row_el.leading(el());
    }
    let hint = if submenu(item).is_some() {
        Some(symbol(
            "chevron.right",
            10.0,
            WeightName::Semibold,
            theme.text_secondary,
        ))
    } else {
        item.key.clone().map(|k| {
            text(k)
                .font(text_style(TypeSize::Small))
                .color(theme.text_secondary)
        })
    };
    if let Some(hint) = hint {
        row_el = row_el.accessory(row().child(hint));
    }
    row_el
        .action(move |body| {
            body.on_hover_change(move |s: &mut S, inside: bool, tx: &mut Tx| {
                if inside {
                    write(|m| m.apply(MenuAction::Modifiers { alt: tx.mods().alt }));
                    apply(s, MenuAction::Hover { level, index });
                }
            })
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                apply(
                    s,
                    MenuAction::Pick {
                        level,
                        index,
                        alt: tx.mods().alt,
                    },
                );
            })
        })
        .build()
}
