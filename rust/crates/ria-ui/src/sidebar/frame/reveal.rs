// Ported from ardia apps/browser/src/components/sidebar/useRevealTabs.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The reveal of an opened or selected tab (`useRevealTabs.ts`): one scroll that brings its row out from under
//! the glow room, animated only for a press of the selected-row pill.
//!
//! Changes from Ardia:
//! - `startRevealTabs` is the state [`RevealTabs`]. Its owner feeds it the targets of `watchRevealTargets`, runs
//!   [`RevealTabs::reveal`] in the frame it asked for, and applies the scroll with `Tx::scroll_to_y` (a jump) or
//!   `Tx::scroll_to` (the one animated scroll). The row comes from `locate`, which is synchronous here.

use super::selected_row::RowSpot;
use crate::sidebar::list::page_layout::GLOW_ROOM;
use crate::ui::theme::space;

/// `REVEAL_ROW_MARGIN` (`tokens.ts:384`): the room left between a revealed row and the glow room.
pub const REVEAL_ROW_MARGIN: f32 = space::S;

/// `RevealScroll` (`useRevealTabs.ts:9`): where the list scrolls to, and whether it animates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealScroll {
    pub y: f32,
    pub animated: bool,
}

/// `revealScrollFor` (`useRevealTabs.ts:11-16`): a row under the top glow room scrolls to just below it, a row past
/// the bottom glow room scrolls up into view, and a row in view does not scroll.
pub fn reveal_scroll_for(
    row: RowSpot,
    top: f32,
    viewport: f32,
    edge_lift: f32,
    animated: bool,
) -> Option<RevealScroll> {
    if row.y - top < GLOW_ROOM {
        return Some(RevealScroll {
            y: (row.y - GLOW_ROOM + edge_lift - REVEAL_ROW_MARGIN).max(0.0),
            animated,
        });
    }
    if row.y + row.height - top > viewport - GLOW_ROOM {
        return Some(RevealScroll {
            y: row.y + row.height - viewport + REVEAL_ROW_MARGIN,
            animated,
        });
    }
    None
}

/// `startRevealTabs` (`useRevealTabs.ts:20-55`): the targets waiting for the next frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RevealTabs {
    switched: Option<String>,
    opened: Option<String>,
    via_pill: bool,
    frame: bool,
}

impl RevealTabs {
    /// The listener of `watchRevealTargets` (`:47-52`): a new target folds into the pending one. True when it asks
    /// for a frame.
    pub fn target(&mut self, switched: Option<&str>, opened: Option<&str>, pill: bool) -> bool {
        if let Some(id) = switched {
            self.switched = Some(id.to_owned());
        }
        if let Some(id) = opened {
            self.opened = Some(id.to_owned());
        }
        self.via_pill = pill;
        self.schedule()
    }

    /// `schedule` (`:44-46`), also the `laidOut` call of the page: asks for one frame while a target waits. True
    /// when it asks.
    pub fn schedule(&mut self) -> bool {
        let wanted = (self.switched.is_some() || self.opened.is_some()) && !self.frame;
        self.frame |= wanted;
        wanted
    }

    /// Whether a frame is asked for.
    pub fn pending(&self) -> bool {
        self.frame
    }

    /// `reveal` (`:29-43`): the scroll of the frame. Before the page has a viewport the targets wait for the
    /// next layout. `still_motion` is Reduce Motion: the pill's scroll jumps then.
    pub fn reveal(
        &mut self,
        viewport: f32,
        scroll_y: f32,
        edge_lift: f32,
        locate: impl Fn(&str) -> Option<RowSpot>,
        still_motion: bool,
    ) -> Option<RevealScroll> {
        self.frame = false;
        if viewport <= 0.0 {
            return None;
        }
        let switched = self.switched.take();
        let opened = self.opened.take();
        let pill = std::mem::take(&mut self.via_pill);
        let row = locate(&switched.or(opened)?)?;
        reveal_scroll_for(row, scroll_y, viewport, edge_lift, pill && !still_motion)
    }
}
