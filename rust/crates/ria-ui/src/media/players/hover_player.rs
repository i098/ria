// Ported from ardia apps/browser/src/components/media/HoverPlayer.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover card of a pinned tab that plays media (`components/media/HoverPlayer.tsx`): the mini player, anchored
//! to the tab's row.
//!
//! Changes from Ardia:
//! - The card's shell is the media background on the panel radius. shortcut: Ardia's `HoverCard` (floating
//!   layers, #226) is not on main yet; wrap the card in it when it lands.
//! - The owner of the hover store dismisses the card: `on_back` runs after the tab is selected. `devRegister` is
//!   not ported.

use ria_state::sidebar::Anchor;
use rune::{El, el};

use super::fixture::{self, MediaTab};
use super::mini_player::{MINI_PLAYER_HEIGHT, MINI_PLAYER_WIDTH, mini_player};
use super::tokens::media_tokens;
use crate::host::Host;
use crate::sidebar::kit::hover::{HoverCardBox, HoverCardFrame, hover_card_origin};
use crate::ui::theme::look::{RadiusName, radius};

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
    let card = el()
        .size(MINI_PLAYER_WIDTH, MINI_PLAYER_HEIGHT)
        .radius(radius(RadiusName::Panel))
        .fill(media_tokens().background);
    let card = match hover_card_origin(anchor, frame) {
        HoverCardBox::Left { left, top } => card.pin(Some(left), Some(top), None, None),
        HoverCardBox::Right { right, top } => card.pin(None, Some(top), Some(right), None),
    };
    Some(card.child(player))
}
