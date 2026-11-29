// Ported from ardia apps/browser/src/components/window/TabSwipe.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `TabSwipeArea` (`TabSwipe.tsx:10-36`): a horizontal swipe over the toolbar or the sidebar field steps once to
//! the next or the previous tab, after `TAB_SWIPE.distance` of travel. Each gesture steps at most once.
//!
//! Changes from Ardia: Ria reads the platform support as on, since Rune reports trackpad phases on every
//! platform it runs. The dev log of received events is not ported.

use std::cell::RefCell;

use rune::{El, Tx, WheelEvent, el};

use crate::window::card::tokens::TAB_SWIPE_DISTANCE;

use super::state::{with_store, with_store_mut};
use super::{Phase, Tracker};

/// `TabSwipeSurface`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Toolbar,
    SidebarField,
}

/// The gesture of one surface: its tracker and whether it stepped.
#[derive(Clone, Copy, Debug, Default)]
struct Area {
    tracker: Tracker,
    stepped: bool,
}

thread_local! {
    static AREAS: RefCell<[Area; 2]> = RefCell::new([Area::default(); 2]);
}

/// One event of a surface: returns whether it stepped to a tab.
fn on_swipe(area: &mut Area, phase: Phase, distance: f32, delta: i32) -> bool {
    if phase == Phase::Began {
        area.stepped = false;
    }
    let stepping = matches!(phase, Phase::Began | Phase::Changed | Phase::Ended);
    if area.stepped || !stepping || distance < TAB_SWIPE_DISTANCE {
        return false;
    }
    area.stepped = true;
    with_store_mut(|s| s.swipe_to_neighbour_tab(delta)).is_some()
}

/// `TabSwipeArea`: `None` while the setting is off.
pub fn tab_swipe_area<S: 'static>(surface: Surface) -> Option<El> {
    if !with_store(|s| s.swipe_between_tabs()) {
        return None;
    }
    let slot = surface as usize;
    let key = match surface {
        Surface::Toolbar => "tab-swipe-toolbar",
        Surface::SidebarField => "tab-swipe-sidebar-field",
    };
    Some(
        el().key(key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .on_wheel(move |_: &mut S, ev: WheelEvent, tx: &mut Tx| {
                let now = tx.clock();
                AREAS.with(|areas| {
                    let area = &mut areas.borrow_mut()[slot];
                    let Some(e) = area.tracker.step(&ev, 0.0, |_| true, now) else {
                        return false;
                    };
                    on_swipe(area, e.phase, e.distance, e.direction.delta());
                    true
                })
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gesture_steps_once_after_the_distance() {
        let mut area = Area::default();
        assert!(!on_swipe(&mut area, Phase::Began, 4.0, 1));
        assert!(on_swipe(&mut area, Phase::Changed, 20.0, 1));
        assert!(!on_swipe(&mut area, Phase::Changed, 60.0, 1));
        // The next gesture steps again.
        assert!(on_swipe(&mut area, Phase::Began, 30.0, -1));
    }
}
