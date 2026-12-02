// Ported from ardia apps/browser/src/components/media/HoverPlayer.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover card of a pinned tab that plays media (`components/media/HoverPlayer.tsx`): the mini player, anchored
//! to the tab's row.
//!
//! Changes from Ardia:
//! - The card is the kit's `hover_card` at the mini player's height.
//! - The owner of the hover store dismisses the card: `on_back` runs after the tab is selected. `devRegister` is
//!   not ported.

use ria_state::sidebar::Anchor;
use rune::El;

use super::fixture::{self, MediaTab};
use super::mini_player::{MINI_PLAYER_HEIGHT, MINI_PLAYER_WIDTH, mini_player};
use crate::host::Host;
use crate::sidebar::kit::hover::{HoverCardBox, HoverCardFrame, hover_card_origin};
use crate::ui::floating::hover_card;

/// `useShowsMiniPlayer` (`HoverPlayer.tsx:11-18`).
pub fn shows_mini_player(tab_id: &str) -> bool {
    fixture::read(|p| p.shows_mini_player(tab_id))
}

/// `HoverPlayer` (`HoverPlayer.tsx:20-33`): the 320 by 76 card of `tab` at the place of its row `anchor`, or
/// nothing when the tab shows no mini player. The artwork returns to the tab and dismisses the card.
pub fn hover_player<S: Host>(
    tab: &MediaTab,
    anchor: &Anchor,
    frame: HoverCardFrame,
    on_back: impl Fn(&mut S) + Clone + 'static,
) -> Option<El> {
    if !shows_mini_player(&tab.id) {
        return None;
    }
    let id = tab.id.clone();
    let player = mini_player::<S>(tab, move |s| {
        fixture::write(|p| p.back_to_tab(&id));
        on_back(s);
    })?;
    let card = hover_card(MINI_PLAYER_WIDTH, None).h(MINI_PLAYER_HEIGHT);
    let card = match hover_card_origin(anchor, frame) {
        HoverCardBox::Left { left, top } => card.pin(Some(left), Some(top), None, None),
        HoverCardBox::Right { right, top } => card.pin(None, Some(top), Some(right), None),
    };
    Some(card.child(player))
}
