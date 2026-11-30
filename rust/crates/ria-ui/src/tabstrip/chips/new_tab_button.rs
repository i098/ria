// Ported from ardia apps/browser/src/components/tabstrip/NewTabButton.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `NewTabButton` (`NewTabButton.tsx:28-55`): the plus button and the chevron after the last chip. The plus opens
//! the New Tab bar when that setting is on, else a new tab; with ⌥ it opens a new tab in Split View. The chevron
//! opens the menu of open and recently closed tabs (`openOverflowMenu`). Both take 32-point hit areas and the tab
//! hover and press fills; the chevron is tertiary until the pair is hovered. A-036: the pair follows the last slot
//! with the reorder spring.
//!
//! Changes from Ardia:
//! - `registerSlot` moves the pair by a translate during a reorder; in Rune the pair is the next item of the row,
//!   so it travels with the row's layout on the reorder spring.
//! - The overflow menu is a native popup menu: the open tabs (the active one checked), then the recently closed
//!   tabs with "Clear Recently Closed". Ardia's "Recently Cleaned", synced and deleted sections read stores that
//!   Ria does not have yet.
//! - The New Tab bar is the command bar (`Route::CommandBar`); Split View is `Route::SplitView`.
//! - The context menu of the pair (`openTabStripMenu`) is part of the context menus (issue #251).

use rune::{El, PopupItem, PopupMenu, Tx, row};

use super::placeholder_chips::with_chips;
use super::state::PlaceholderChips;
use super::tokens::{GAP, ITEM_HEIGHT, ITEM_TOP, NEW_TAB_ICON, reorder_spring, tab_radius};
use crate::commands::catalog::Cmd;
use crate::commands::shortcuts::with_shortcut;
use crate::host::Host;
use crate::route::Route;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{ButtonHit, ClickModifiers, IconPalette};
use crate::ui::theme::{RadiusName, Theme, icon_button, radius};

const OVERFLOW_KEY: &str = "tab-strip-overflow";

fn palette(theme: &Theme) -> IconPalette {
    IconPalette {
        icon: theme.text_secondary,
        icon_disabled: theme.icon_disabled,
        hover: theme.tab_hover,
        pressed: theme.tab_pressed,
    }
}

/// The tooltip of the plus (`NewTabButton.tsx:51`).
pub fn new_tab_tooltip() -> String {
    let hint = Cmd::NewTab.spec().keys.first().copied();
    format!(
        "{} — ⌥-click to open in Split View",
        with_shortcut("New Tab", hint)
    )
}

/// The press of the plus (`NewTabButton.tsx:42-45`).
pub fn open_new_tab<S: Host>(s: &mut S, mods: ClickModifiers) {
    if mods.alt {
        with_chips(PlaceholderChips::new_tab);
        s.ui_mut().open(Route::SplitView);
    } else if with_chips(|c| c.new_tab_bar) {
        s.ui_mut().open(Route::CommandBar);
    } else {
        with_chips(PlaceholderChips::new_tab);
    }
}

/// `openOverflowMenu`: the open tabs, then the recently closed ones, newest first.
pub fn overflow_menu(chips: &PlaceholderChips) -> PopupMenu {
    let open = chips.tabs.iter().map(|t| {
        PopupItem::new(format!("tab:{}", t.card.id), t.card.title.clone())
            .checked(chips.active == t.card.id)
    });
    let closed: Vec<PopupItem> = chips
        .closed
        .iter()
        .enumerate()
        .rev()
        .take(15)
        .map(|(i, c)| {
            PopupItem::new(format!("restore:{i}"), c.tab.card.title.clone())
                .symbol("clock.arrow.circlepath")
        })
        .collect();
    let menu = PopupMenu::new()
        .items(open)
        .separator()
        .item(PopupItem::new("closed", "Recently Closed").enabled(false));
    if closed.is_empty() {
        menu.item(PopupItem::new("none", "Empty").enabled(false))
    } else {
        menu.items(closed)
            .separator()
            .item(PopupItem::new("clearClosed", "Clear Recently Closed"))
    }
}

/// Run a pick of the overflow menu.
pub fn pick_overflow(chips: &mut PlaceholderChips, picked: &str) {
    if let Some(id) = picked.strip_prefix("tab:") {
        chips.select(id);
    } else if let Some(i) = picked.strip_prefix("restore:").and_then(|i| i.parse().ok()) {
        chips.restore(i);
    } else if picked == "clearClosed" {
        chips.closed.clear();
    }
}

fn open_overflow<S: 'static>(_: &mut S, tx: &mut Tx) {
    let menu = with_chips(|c| overflow_menu(c));
    tx.popup_menu(menu, OVERFLOW_KEY, |_: &mut S, picked, _| {
        if let Some(picked) = picked {
            with_chips(|c| pick_overflow(c, picked));
        }
    });
}

/// `NewTabButton`; `on_plus` runs the press of the plus.
pub fn new_tab_button<S: Host>(
    theme: &Theme,
    hovered: bool,
    on_plus: impl Fn(&mut S, ClickModifiers) + 'static,
) -> El {
    let (plus_lit, more_lit) =
        with_chips(|c| (c.ui.lit("tab-strip-new-tab"), c.ui.lit(OVERFLOW_KEY)));
    let overflow = icon_button::S;
    let plus = IconButton {
        glyph: Some(NEW_TAB_ICON),
        ..IconButton::new("plus")
    }
    .toolbar()
    .hit(ButtonHit {
        width: ITEM_HEIGHT,
        height: ITEM_HEIGHT,
        plate_x: 0.0,
        plate_y: 0.0,
        box_: Some(ITEM_HEIGHT),
        radius: Some(tab_radius()),
    })
    .palette(palette(theme))
    .tooltip(new_tab_tooltip())
    .build(theme, &plus_lit, on_plus, None)
    .key("tab-strip-new-tab");
    let more = IconButton {
        glyph: Some(overflow.glyph),
        ..IconButton::new("chevron.down")
    }
    .toolbar()
    .hit(ButtonHit {
        width: overflow.box_,
        height: ITEM_HEIGHT,
        plate_x: 0.0,
        plate_y: (ITEM_HEIGHT - overflow.box_) / 2.0,
        box_: Some(overflow.box_),
        radius: Some(radius(RadiusName::Control)),
    })
    .palette(palette(theme))
    .color(if hovered {
        theme.text_secondary
    } else {
        theme.text_tertiary
    })
    .tooltip("Open and recently closed tabs")
    .build(theme, &more_lit, |_: &mut S, _| {}, None)
    // The menu needs the transaction of the press, which `IconButton::build` does not pass on.
    .on_press_tx(open_overflow::<S>)
    .key(OVERFLOW_KEY)
    .ml(GAP);
    row()
        .key("tab-strip-new-tab-pair")
        .mt(ITEM_TOP)
        .child(plus)
        .child(more)
        .on_hover_change(|_: &mut S, inside, _| with_chips(|c| c.ui.new_tab_hover = inside))
        .motion(reorder_spring())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabstrip::chips::placeholder_chips::placeholder_chips;
    use crate::tabstrip::chips::state::ChipStore;

    #[test]
    fn the_overflow_menu_restores_a_closed_tab_and_clears_the_list() {
        let mut chips = placeholder_chips();
        chips.close("muted");
        chips.close("compact");
        // Newest first: the compact chip closed last.
        pick_overflow(&mut chips, "restore:1");
        assert!(chips.ids().contains(&"compact".to_owned()));
        assert_eq!(chips.active, "compact");
        pick_overflow(&mut chips, "clearClosed");
        assert!(chips.closed.is_empty());
    }

    #[test]
    fn the_tooltip_names_the_shortcut_and_the_split_hint() {
        assert_eq!(
            new_tab_tooltip(),
            "New Tab (⌘T) — ⌥-click to open in Split View"
        );
    }
}
