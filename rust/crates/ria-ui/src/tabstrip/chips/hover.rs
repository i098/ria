// Ported from ardia apps/browser/src/components/tabstrip/reachableHover.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `reachableHover.ts:7-52`: the hover of a chip counts only while the strip is on stage, so a strip that leaves
//! the stage under a resting pointer never keeps a hover it can no longer lose.
//!
//! Changes from Ardia:
//! - `useChipHover` is a subscribable cell per chip; Rune reports the hover of an element with `on_hover_change`,
//!   so the hover is one field of the strip ([`StripUi::hover`]) that the handler sets and the view reads.
//! - `useOffstage` is [`StripUi::on_stage`]: [`set_on_stage`] drops the hover and the card when the strip leaves.

use rune::El;

use super::placeholder_chips::with_chips;
use super::state::StripUi;

/// The pointer entered (`inside`) or left the chip `id`. Off stage the strip takes no hover.
pub fn follow_hover(ui: &mut StripUi, id: &str, inside: bool) {
    if !ui.on_stage {
        ui.hover = None;
    } else if inside {
        ui.hover = Some(id.to_owned());
    } else if ui.hover.as_deref() == Some(id) {
        ui.hover = None;
    }
}

/// The strip comes on stage or leaves it; leaving drops the hover and the hover card.
pub fn set_on_stage(ui: &mut StripUi, on: bool) {
    ui.on_stage = on;
    if !on {
        ui.hover = None;
        ui.card = None;
    }
}

/// `useChipHover().hoverProps`: `chip` reports its hover to the strip.
pub fn hover_props<S: 'static>(chip: El, id: &str) -> El {
    let id = id.to_owned();
    chip.on_hover_change(move |_: &mut S, inside, _| {
        with_chips(|c| follow_hover(&mut c.ui, &id, inside))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leave_clears_only_its_own_hover_and_offstage_takes_none() {
        let mut ui = StripUi {
            on_stage: true,
            ..StripUi::default()
        };
        follow_hover(&mut ui, "a", true);
        follow_hover(&mut ui, "b", true);
        follow_hover(&mut ui, "a", false);
        assert_eq!(ui.hover.as_deref(), Some("b"));
        set_on_stage(&mut ui, false);
        follow_hover(&mut ui, "a", true);
        assert_eq!(ui.hover, None);
    }
}
