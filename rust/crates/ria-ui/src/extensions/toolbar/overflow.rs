// Ported from ardia apps/browser/src/components/extensions/ToolbarExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The puzzle-piece overflow button and its menu (`OverflowButton`, `ToolbarExtensions.tsx:283-322`;
//! `extensionOverflowItems`, `actions.ts:248-271`).
//!
//! Changes from Ardia:
//! - The `onActivate` callback is not built: no Rune caller hides anything when the menu activates an extension.
//! - Rune menus show no symbol on a submenu, so "Move to Front" has none.

use rune::{El, Pixels, PopupItem, PopupMenu, Tx, el};

use super::anchors::{self, ANY_SLOT, measured};
use super::button::{lit, palette, show_extension_menu};
use super::fixture::{Extension, fixture, update};
use super::tokens::GLYPH;
use crate::ui::controls::IconLook;
use crate::ui::controls::button::IconButton;
use crate::ui::theme::use_theme;

/// The overflow button of a toolbar or of a page bar.
pub struct OverflowButton {
    pub window: String,
    pub tab: String,
    /// The pinned extensions that did not fit, offered under "Move to Front".
    pub hidden: Vec<Extension>,
    /// The anchor slot; the toolbar's is [`ANY_SLOT`].
    pub slot: String,
    /// The page bar's own image in place of the puzzle piece, and its glyph size.
    pub asset: Option<Pixels>,
    pub glyph: Option<f32>,
    /// `mayActivate`: whether a pick of an extension may activate it now.
    pub may_activate: Option<fn() -> bool>,
}

impl OverflowButton {
    pub fn new(window: &str, tab: &str, hidden: Vec<Extension>) -> Self {
        OverflowButton {
            window: window.into(),
            tab: tab.into(),
            hidden,
            slot: ANY_SLOT.into(),
            asset: None,
            glyph: None,
            may_activate: None,
        }
    }

    pub fn build<S: 'static>(self) -> El {
        let theme = use_theme();
        let key = format!(
            "toolbar-overflow-{}-{}-{}",
            self.window, self.tab, self.slot
        );
        let mut button = IconButton::new("puzzlepiece.extension")
            .look(IconLook::Extension)
            .palette(palette(&theme, false))
            .tooltip("Extensions")
            .toolbar();
        button.glyph = self.glyph;
        if let Some(asset) = &self.asset {
            let side = self.glyph.unwrap_or(GLYPH);
            button = button.child(el().pixels(asset).size(side, side).inert());
        }
        let (window, tab, slot) = (self.window.clone(), self.tab.clone(), self.slot.clone());
        let (hidden, may_activate, menu_key) = (self.hidden, self.may_activate, key.clone());
        let pressed = move |_: &mut S, tx: &mut Tx| {
            let anchor = anchors::anchor(&window, &tab, &slot);
            let enabled = fixture().window_extensions(&window);
            let window = window.clone();
            tx.popup_menu(
                overflow_menu(&enabled, &hidden),
                menu_key.as_str(),
                move |_: &mut S, picked, tx| {
                    let Some(picked) = picked else { return };
                    if let Some(id) = picked.strip_prefix("front:") {
                        update(|f| f.move_extension(&window, id, 0, "menu"));
                    } else if let Some(id) = picked.strip_prefix("ext:") {
                        if may_activate.is_some_and(|may| !may()) {
                            return;
                        }
                        let Some(ext) = enabled.iter().find(|x| x.id == id) else {
                            return;
                        };
                        if !update(|f| f.activate(&window, ext, anchor, None)) {
                            show_extension_menu::<S>(tx, anchor_point(anchor), &window, ext);
                        }
                    } else {
                        update(|f| f.run_list_choice(&window, picked));
                    }
                },
            );
        };
        let button = button
            .build(&theme, &lit(&key), |_: &mut S, _| {}, None)
            .on_press_tx(pressed);
        measured::<S>(
            el().key(key).child(button),
            &self.window,
            &self.tab,
            &self.slot,
        )
    }
}

/// The bottom left of an anchor, where a menu drops down from it.
fn anchor_point(a: anchors::Anchor) -> (f32, f32) {
    (a.x, a.y + a.height)
}

/// `extensionOverflowItems` (`actions.ts:258-265`): every enabled extension, then "Move to Front" for the hidden
/// ones, then the list commands (`EXTENSION_LIST_ITEMS`).
pub fn overflow_menu(enabled: &[Extension], hidden: &[Extension]) -> PopupMenu {
    let mut menu = PopupMenu::new().items(enabled.iter().map(|x| {
        let item = PopupItem::new(format!("ext:{}", x.id), x.name.clone());
        if x.pinned {
            item.symbol("pin.fill")
        } else {
            item
        }
    }));
    if !enabled.is_empty() {
        menu = menu.separator();
    }
    if !hidden.is_empty() {
        let front = PopupMenu::new().items(
            hidden
                .iter()
                .map(|x| PopupItem::new(format!("front:{}", x.id), x.name.clone())),
        );
        menu = menu.submenu("Move to Front", front).separator();
    }
    menu.item(PopupItem::new("add", "Add Extension\u{2026}").symbol("plus"))
        .item(PopupItem::new("manage", "Manage Extensions\u{2026}").symbol("puzzlepiece.extension"))
        .item(PopupItem::new("pin", "Pin Extensions\u{2026}").symbol("pin"))
}
