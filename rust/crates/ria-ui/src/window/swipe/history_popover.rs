// Ported from ardia apps/browser/src/components/window/HistoryPopover.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `HistoryPopover` (`HistoryPopover.tsx:11-76`): the history list under the back or the forward button. A row
//! goes to its page; a middle press opens it in the background, and a modifier picks the open mode. "Show Full
//! History" opens the history page.
//!
//! Changes from Ardia:
//! - The favicons come from the placeholder favicon source until the history store lands.
//! - Ardia closes the menu when the pane unmounts; Ria closes it when the popover leaves the screen.

use ria_state::bookmarks::OpenMode;
use ria_state::tabs::{HistoryItem, HistoryItemOffset};
use rune::{El, Tx, col};

use crate::bookmarks::bar::source::open_mode_for;
use crate::favicon::{FaviconProps, Look, PlaceholderFavicons, favicon, new_tab_icon};
use crate::host::Host;
use crate::route::Route;
use crate::ui::floating::popover::panel;
use crate::ui::floating::{MenuRow, POPOVER_MARGIN, Popover, PopoverWidth, menu_separator};
use crate::ui::theme::use_theme;
use crate::window::overlays::anchors::{PageAnchor, history_menu_left};

use super::state::{with_store, with_store_mut};
use super::{Direction, button_center};

const FAVICON_X: f32 = panel::INSET + (panel::ICON_SLOT - 16.0) / 2.0;

/// `HISTORY_MENU_WIDTH`.
pub const HISTORY_MENU_WIDTH: f32 = crate::ui::theme::popover_width::S;

/// `underButton`: the left of the popover that puts its first favicon under the centre of the button.
pub fn under_button(button_center: f32) -> f32 {
    POPOVER_MARGIN.max(button_center - FAVICON_X - 2.0)
}

fn close_menu() {
    with_store_mut(|s| s.close_history_menu());
}

/// `open`: the current tab or a split goes to the item; another mode opens its URL, and only a background open
/// keeps the menu.
fn open<S: Host>(item: &HistoryItem, mode: OpenMode) {
    if matches!(mode, OpenMode::Current | OpenMode::Split) || item.url.is_empty() {
        close_menu();
        with_store_mut(|s| s.go_to_history_item(item));
        return;
    }
    if mode != OpenMode::Background {
        close_menu();
    }
    with_store_mut(|s| s.open_url(&item.url, mode));
}

/// `Row`: the favicon, or the new tab icon for the new tab page, the title and the URL as the tooltip.
fn history_row<S: Host>(item: &HistoryItem, dark: bool) -> El {
    let leading = match item.offset {
        HistoryItemOffset::String(_) => new_tab_icon(&Look::of(dark), 16.0, 1.0),
        HistoryItemOffset::Number(_) => {
            let mut props = FaviconProps::new(item.url.clone());
            props.size = 16.0;
            favicon(&*PlaceholderFavicons::themed(dark), &props)
        }
    };
    let mut row = MenuRow::new(item.title.clone()).leading(leading);
    if !item.url.is_empty() {
        row = row.tooltip(item.url.clone());
    }
    let pressed = item.clone();
    let middle = item.clone();
    row.action(move |el| {
        el.on_press_tx(move |_: &mut S, tx: &mut Tx| {
            open::<S>(&pressed, open_mode_for(tx.mods(), false))
        })
        .on_middle_press(move |_: &mut S, tx: &mut Tx| {
            open::<S>(&middle, open_mode_for(tx.mods(), true))
        })
    })
    .build()
    .key(format!("history-row-{}", item.key))
}

/// `HistoryPopover` over a pane `pane_width` wide: `None` while no history menu is open.
pub fn history_popover<S: Host>(pane_width: f32) -> Option<El> {
    let menu = with_store(|s| s.history_menu())?;
    let dark = use_theme().dark;
    let anchor = PageAnchor {
        toolbar: Some(0.0),
        sidebar_right: false,
    };
    let center = button_center(menu.direction);
    let left = history_menu_left(anchor, under_button(center), pane_width, HISTORY_MENU_WIDTH);
    let footer = MenuRow::new("Show Full History")
        .icon("clock")
        .on_press(|s: &mut S| {
            close_menu();
            s.ui_mut().open(Route::HistoryPage);
        })
        .build()
        .key("history-full");
    let popover = Popover::<S>::new(PopoverWidth::S, POPOVER_MARGIN)
        .left(left)
        .on_dismiss(|_: &mut S, _: &mut Tx| close_menu())
        .build(
            match menu.direction {
                Direction::Back => "history-popover-back",
                Direction::Forward => "history-popover-forward",
            },
            || {
                col()
                    .py(panel::LIST_PADDING)
                    .children(menu.items.iter().map(|item| history_row::<S>(item, dark)))
                    .child(menu_separator())
                    .child(footer)
            },
        );
    Some(popover.on_visible(|_: &mut S, shown, _: &mut Tx| {
        if !shown {
            close_menu();
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popover_puts_its_first_favicon_under_the_button() {
        assert_eq!(under_button(100.0), 100.0 - FAVICON_X - 2.0);
        assert_eq!(under_button(0.0), POPOVER_MARGIN);
    }
}
