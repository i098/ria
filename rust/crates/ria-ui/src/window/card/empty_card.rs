// Ported from ardia apps/browser/src/components/window/EmptyCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The card of a new tab when a new tab opens the command bar: it draws nothing, and the first time it shows it
//! opens the new tab bar over the card (`EmptyCard.tsx:4-6`, `showOnceOverEmptyCard` of `newTabBar.ts:81-93`).
//!
//! Changes from Ardia: the new tab bar is the command bar route of the window ([`Route::CommandBar`]); the
//! `shownOver` set is the card store's, and the launch telemetry note has no client yet.

use rune::{El, el};

use super::state::with_card;
use crate::host::Host;
use crate::route::Route;

/// `showOnceOverEmptyCard` (`newTabBar.ts:81-93`): whether the bar opens over `tab`. It opens once per tab, and only
/// while the bar is not open already.
pub fn show_once(tab: &str, bar_open: bool) -> bool {
    with_card(|card| {
        if card.shown_over.iter().any(|t| t == tab) {
            return false;
        }
        card.shown_over.push(tab.to_owned());
        !bar_open
    })
}

/// `EmptyCard`: nothing drawn, and the new tab bar opens once when the card shows.
pub fn view<S: Host>(tab: &str) -> El {
    let tab = tab.to_owned();
    el().key(format!("empty-card-{tab}"))
        .w_full()
        .h_full()
        .on_visible(move |s: &mut S, shown, _| {
            let ui = s.ui_mut();
            if shown && show_once(&tab, ui.overlays.contains(&Route::CommandBar)) {
                ui.open(Route::CommandBar);
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_opens_once_per_tab() {
        assert!(show_once("tab-new-a", false));
        assert!(!show_once("tab-new-a", false));
        assert!(!show_once("tab-new-b", true), "an open bar stays as it is");
        assert!(!show_once("tab-new-b", false), "the tab counts as shown");
    }
}
