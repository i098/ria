// Ported from ardia apps/browser/src/components/tabstrip/StripHoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover card of the strip (`StripHoverCard.tsx`), A-057: a chip that keeps the pointer for the show delay
//! opens a card under the strip; leaving the chip closes it after the leave delay; a press on the chip closes it
//! until the pointer leaves (`useStripCardHover`, `:11-34`). The card is a 264-point panel with the tab summary,
//! near the chip, at least 8 points from the window edges and 4 points under the strip (`:36-59`).
//!
//! Changes from Ardia:
//! - `stripHover.ts` runs the show and leave timers; Rune delays the hover report of the chip itself
//!   ([`rune::El::hover_delays`]) by the same 500 and 160 ms, so the strip needs no timer.
//! - `measureInWindow` is the layout rect of the chip, read by the view; `useHoverCardMotion` is the entrance and
//!   exit fade of the card element, keyed by its tab so a switch between chips fades too.

use std::time::Duration;

use rune::{El, SpringPair, Transition, el};

use super::placeholder_chips::with_chips;
use super::state::StripUi;
use super::tokens::{STRIP_CARD_GAP, STRIP_CARD_MARGIN, STRIP_CARD_WIDTH};
use crate::sidebar::hover_card::placeholder::CardTab;
use crate::sidebar::hover_card::summary::summary;
use crate::sidebar::kit::hover::HOVER_CARD_FADE_MS;
use crate::ui::floating::{hover_card, timing_spring};
use crate::ui::theme::space;

/// `STRIP_HOVER_DELAY_MS` (`state/tabs/stripHover.ts:11`).
pub const SHOW_DELAY: Duration = Duration::from_millis(500);
pub const LEAVE_DELAY: Duration = Duration::from_millis(160);

/// `stripChipEntered`, `stripChipLeft` and `stripChipGone`: the delayed hover of the chip `id`.
pub fn follow_card(ui: &mut StripUi, id: &str, inside: bool) {
    let own = ui.card.as_deref() == Some(id);
    if !ui.on_stage {
        if own {
            ui.card = None;
        }
    } else if inside {
        if ui.pressed.as_deref() != Some(id) {
            ui.card = Some(id.to_owned());
        }
    } else {
        if own {
            ui.card = None;
        }
        if ui.pressed.as_deref() == Some(id) {
            ui.pressed = None;
        }
    }
}

/// `stripChipPressed`: a press closes the card of the chip and keeps it closed until the pointer leaves.
pub fn chip_pressed(ui: &mut StripUi, id: &str) {
    if ui.card.as_deref() == Some(id) {
        ui.card = None;
    }
    ui.pressed = Some(id.to_owned());
}

/// `useStripCardHover`: `chip` opens and closes its card after the hover delays.
pub fn card_hover<S: 'static>(chip: El, id: &str) -> El {
    let id = id.to_owned();
    chip.hover_delays(SHOW_DELAY, LEAVE_DELAY)
        .on_hover_change(move |_: &mut S, inside, _| {
            with_chips(|c| follow_card(&mut c.ui, &id, inside))
        })
}

/// The left of the card: at the chip, or right-aligned to it when the chip is wide, inside the window margins
/// (`StripHoverCard.tsx:41-42`).
pub fn card_left(anchor_x: f32, anchor_width: f32, window_width: f32) -> f32 {
    let near = anchor_x.max(anchor_x + anchor_width - STRIP_CARD_WIDTH);
    near.min(window_width - STRIP_CARD_WIDTH - STRIP_CARD_MARGIN)
        .max(STRIP_CARD_MARGIN)
}

/// `StripHoverCard`: the card of `tab`, its left at `left` and its top `STRIP_CARD_GAP` under `strip_bottom`.
pub fn strip_hover_card(tab: &CardTab, left: f32, strip_bottom: f32) -> El {
    let fade = timing_spring(HOVER_CARD_FADE_MS);
    el().key(format!("strip-card-{}", tab.id))
        .absolute(left, strip_bottom + STRIP_CARD_GAP)
        .w(STRIP_CARD_WIDTH)
        .inert()
        .transition(Transition::opacity().springs(SpringPair::new(fade, fade)))
        .child(hover_card(STRIP_CARD_WIDTH, Some(space::ML)).children(summary(tab, false)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_stays_inside_the_window_margins() {
        assert_eq!(card_left(2.0, 100.0, 800.0), STRIP_CARD_MARGIN);
        assert_eq!(card_left(300.0, 100.0, 800.0), 300.0);
        assert_eq!(card_left(300.0, 400.0, 800.0), 436.0);
        assert_eq!(
            card_left(700.0, 100.0, 800.0),
            800.0 - STRIP_CARD_WIDTH - STRIP_CARD_MARGIN
        );
    }

    #[test]
    fn a_press_holds_the_card_closed_until_the_pointer_leaves() {
        let mut ui = StripUi {
            on_stage: true,
            ..StripUi::default()
        };
        follow_card(&mut ui, "a", true);
        assert_eq!(ui.card.as_deref(), Some("a"));
        chip_pressed(&mut ui, "a");
        follow_card(&mut ui, "a", true);
        assert_eq!(ui.card, None);
        follow_card(&mut ui, "a", false);
        follow_card(&mut ui, "a", true);
        assert_eq!(ui.card.as_deref(), Some("a"));
    }
}
