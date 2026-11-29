// Ported from ardia apps/browser/src/components/extensions/ToolbarExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Where each toolbar slot is, in window points, by window, tab and slot (`useAnchor`, `ToolbarExtensions.tsx:124-160`;
//! `state/extensions/toolbarAnchors`). A popup opens from the anchor of its slot.
//!
//! Changes from Ardia:
//! - Rune reports a slot's laid-out rect with `El::on_layout`: after its first layout, then when the rect moves or
//!   resizes. That covers Ardia's `onLayout` and the measure after the interface scale settles, as a new scale lays
//!   the window out again.
//! - A slot measures under a drag too, where Ardia holds the old anchor (`ToolbarExtensions.tsx:229`). Rune reports
//!   where layout puts a slot, not where its spring is, and only on a change: a neighbour that makes room gets no
//!   report after the drop.
//! - Rune has no unmount hook. Each view of a toolbar names the slots it drew ([`sweep`]), and the slots of that
//!   window and tab it did not draw lose their anchor; the anchors of other windows and tabs stay.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::El;

use super::tokens::BUTTON;

/// A slot's rect in window points (`Anchor`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The slot of the fallback anchor and of the overflow button (`"*"`).
pub const ANY_SLOT: &str = "*";

type Key = (String, String, String);

thread_local! {
    static ANCHORS: RefCell<HashMap<Key, Anchor>> = RefCell::new(HashMap::new());
}

fn key(window: &str, tab: &str, slot: &str) -> Key {
    (window.into(), tab.into(), slot.into())
}

/// `setToolbarAnchor`.
pub fn set(window: &str, tab: &str, slot: &str, anchor: Anchor) {
    ANCHORS.with(|a| a.borrow_mut().insert(key(window, tab, slot), anchor));
}

/// The measured anchor of a slot, or a button-sized rect at the origin before its first layout
/// (`ToolbarExtensions.tsx:148`).
pub fn anchor(window: &str, tab: &str, slot: &str) -> Anchor {
    ANCHORS
        .with(|a| a.borrow().get(&key(window, tab, slot)).copied())
        .unwrap_or(Anchor {
            x: 0.0,
            y: 0.0,
            width: BUTTON,
            height: BUTTON,
        })
}

/// `dropToolbarAnchor` for every slot of `window` and `tab` not in `mounted`.
pub fn sweep(window: &str, tab: &str, mounted: &[&str]) {
    ANCHORS.with(|a| {
        a.borrow_mut()
            .retain(|(w, t, slot), _| w != window || t != tab || mounted.contains(&slot.as_str()))
    });
}

/// Measure `el` as the anchor of `slot`.
pub fn measured<S: 'static>(el: El, window: &str, tab: &str, slot: &str) -> El {
    let key = key(window, tab, slot);
    el.on_layout(move |_: &mut S, [x, y, width, height]| {
        set(
            &key.0,
            &key.1,
            &key.2,
            Anchor {
                x,
                y,
                width,
                height,
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sweep_drops_only_the_unmounted_slots_of_its_window_and_tab() {
        let rect = Anchor {
            x: 4.0,
            y: 5.0,
            width: 28.0,
            height: 28.0,
        };
        for (w, t, s) in [
            ("a", "1", "x"),
            ("a", "1", "y"),
            ("a", "2", "x"),
            ("b", "1", "x"),
        ] {
            set(w, t, s, rect);
        }
        sweep("a", "1", &["y"]);
        assert_eq!(anchor("a", "1", "x").x, 0.0);
        assert_eq!(anchor("a", "1", "y"), rect);
        assert_eq!(anchor("a", "2", "x"), rect);
        assert_eq!(anchor("b", "1", "x"), rect);
    }
}
