// Ported from ardia apps/browser/src/components/tabstrip/model.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The records that the strip shares with its chips: the dock, the strip, and the outcome of a release
//! (`model.ts`).
//!
//! Changes from Ardia:
//! - `ReleaseSteps` is a trait in place of an object of callbacks, and `releaseDrop` takes it by `&mut`.
//! - `StripDrag`, `Cross` and `GroupOut` belong to the drags of the dock (#321) and the groups (#320); the top strip
//!   drags only its own slots, so [`super::drag::DragState`] keeps what it needs of `StripDrag`.
//! - `reorder` moves a top-level slot of the placeholder store; `dropAt` belongs to the window tab drag.

use super::layout::DragGeometry;
use super::state::update;

/// `chipKey`, `folderKey` and `nameKey`: the keys of the group chip, the folder chip and the group name.
pub fn chip_key(group_id: &str) -> String {
    format!("strip-group-chip|{group_id}")
}

pub fn folder_key(group_id: &str) -> String {
    format!("strip-folder-chip|{group_id}")
}

pub fn name_key(group_id: &str) -> String {
    format!("strip-group-name|{group_id}")
}

/// `Dock`: the pinned cells, the left of the dock from the tabs, and its slots.
#[derive(Clone, Debug, PartialEq)]
pub struct Dock {
    pub ids: Vec<String>,
    pub left: f32,
    pub geometry: DragGeometry,
}

/// `Strip`: the record of the strip that its chips read (`DockContext`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Strip {
    pub dock: Option<Dock>,
    pub top: DragGeometry,
    pub chip: f32,
    pub animate_widths: bool,
}

impl Strip {
    /// `slotOf`: the top slot that holds `tab_id`.
    pub fn slot_of(&self, tab_id: &str) -> Option<usize> {
        self.top
            .slots
            .iter()
            .position(|s| s.tab_ids.iter().any(|t| t == tab_id))
    }
}

/// `reorder`: the tabs of slot `from` move to slot `to` of the top row.
pub fn reorder(from: usize, to: usize) -> bool {
    update(|f| f.move_slot(from, to))
}

/// `Release`: what a release did.
#[derive(Clone, Debug, PartialEq)]
pub enum Release {
    /// The drag went to another window or the window tab drag.
    HandedOff,
    /// The tabs land across a boundary (the dock, a group) at `dx`.
    Across { dx: f32 },
    /// A drop target took the tabs.
    Dropped,
    /// The chip settles into its slot.
    Settle,
}

/// `ReleaseSteps`: the facts and the steps of a release.
pub trait ReleaseSteps {
    fn local(&self) -> bool;
    fn lifted(&self) -> bool;
    /// The slot the drag started in, `None` for a drag that came from outside the row.
    fn from(&self) -> Option<usize>;
    fn drops(&self) -> bool;
    fn crossed(&self) -> bool;
    fn end_window_drag(&mut self) -> bool;
    fn land_across(&mut self) -> Option<f32>;
    fn clear_aim(&mut self);
    fn move_tabs(&mut self) -> bool;
}

/// `releaseDrop` (`model.ts:59-66`).
pub fn release_drop(s: &mut impl ReleaseSteps) -> Release {
    if (!s.local() && (s.end_window_drag() || s.lifted())) || (s.from().is_none() && !s.drops()) {
        return Release::HandedOff;
    }
    let landing = if s.crossed() { s.land_across() } else { None };
    if let Some(dx) = landing {
        return Release::Across { dx };
    }
    s.clear_aim();
    if !s.local() && s.move_tabs() {
        return Release::Dropped;
    }
    if s.from().is_none() {
        Release::HandedOff
    } else {
        Release::Settle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Steps {
        local: bool,
        lifted: bool,
        from: Option<usize>,
        carried: bool,
        moved: bool,
        cleared: bool,
    }

    impl ReleaseSteps for Steps {
        fn local(&self) -> bool {
            self.local
        }
        fn lifted(&self) -> bool {
            self.lifted
        }
        fn from(&self) -> Option<usize> {
            self.from
        }
        fn drops(&self) -> bool {
            false
        }
        fn crossed(&self) -> bool {
            false
        }
        fn end_window_drag(&mut self) -> bool {
            self.carried
        }
        fn land_across(&mut self) -> Option<f32> {
            None
        }
        fn clear_aim(&mut self) {
            self.cleared = true;
        }
        fn move_tabs(&mut self) -> bool {
            self.moved
        }
    }

    #[test]
    fn a_lifted_tab_hands_off_and_a_held_one_settles() {
        let mut lifted = Steps {
            lifted: true,
            from: Some(1),
            ..Steps::default()
        };
        assert_eq!(release_drop(&mut lifted), Release::HandedOff);
        assert!(!lifted.cleared);
        let mut held = Steps {
            from: Some(1),
            ..Steps::default()
        };
        assert_eq!(release_drop(&mut held), Release::Settle);
        assert!(held.cleared);
        let mut dropped = Steps {
            from: Some(1),
            moved: true,
            ..Steps::default()
        };
        assert_eq!(release_drop(&mut dropped), Release::Dropped);
    }
}
