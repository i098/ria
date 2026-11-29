// Ported from ardia apps/browser/src/components/window/ProfileSwipe.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ProfileSwipeArea` and `ProfileTint` (`ProfileSwipe.tsx:23-89`): a horizontal swipe over the sidebar or the
//! strip pages to the previous or the next profile, and the window tint crossfades between the profile pages as
//! the pager moves.
//!
//! Changes from Ardia:
//! - Ria has no native pager yet, so a trackpad swipe that lifts past its start steps one page, as Ardia's
//!   `swipe` phase does, and the pager position springs; a mouse wheel moves the pager by its delta.
//! - The tint is the gradient of the window tint of each profile theme; the grain and the vibrancy of
//!   `WindowBackdrop` belong to the backdrop of the window.
//! - The dev log of received events is not ported.

use std::cell::RefCell;

use rune::{El, Tx, WheelEvent, el};

use crate::ui::motion::springs;
use crate::ui::theme::{LookSource, profile_theme, use_theme};

use super::state::{with_store, with_store_mut};
use super::{Direction, Phase, Tracker};

/// The surface of a profile swipe area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Sidebar,
    Strip,
}

thread_local! {
    static TRACKERS: RefCell<[Tracker; 2]> = RefCell::new([Tracker::default(); 2]);
}

/// `onSwipe`: a whole swipe steps one page; a wheel moves the pager by its delta over a page `width` wide.
fn on_swipe(phase: Phase, direction: Direction, dx: f32, width: f32) {
    match phase {
        Phase::Swipe | Phase::Ended => with_store_mut(|s| s.pager_step(direction.delta())),
        Phase::Wheel => with_store_mut(|s| s.pager_wheel(dx, width)),
        Phase::Began | Phase::Changed | Phase::Cancelled => {}
    }
}

/// `ProfileSwipeArea`: `None` with a single profile and no native pager. A wheel moves the pager by its delta over
/// `page_width`: the width of the area, or of the page of the strip.
pub fn profile_swipe_area<S: 'static>(surface: Surface, page_width: f32) -> Option<El> {
    let neighbours = with_store(|s| s.profile_neighbours());
    if !neighbours.multiple && !with_store(|s| s.native_pager()) {
        return None;
    }
    let slot = surface as usize;
    let key = match surface {
        Surface::Sidebar => "profile-swipe-sidebar",
        Surface::Strip => "profile-swipe-strip",
    };
    // `tracksUnavailableDirections`: with several profiles the area takes the swipe at an end too.
    let can = move |d: Direction| {
        neighbours.multiple
            || match d {
                Direction::Back => neighbours.previous,
                Direction::Forward => neighbours.next,
            }
    };
    Some(
        el().key(key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .on_wheel(move |_: &mut S, ev: WheelEvent, tx: &mut Tx| {
                let now = tx.clock();
                let event = TRACKERS.with(|t| t.borrow_mut()[slot].step(&ev, page_width, can, now));
                let Some(e) = event else {
                    return false;
                };
                on_swipe(e.phase, e.direction, e.dx, e.width);
                true
            }),
    )
}

/// The opacity of page `k` at the pager `position`: the first page stays opaque under the others, and each next
/// page fades in between the slot before it and its own.
fn page_opacity(slots: &[i32], k: usize, position: f32) -> f32 {
    if k == 0 {
        return 1.0;
    }
    let (from, to) = (slots[k - 1] as f32, slots[k] as f32);
    ((position - from) / (to - from).max(f32::EPSILON)).clamp(0.0, 1.0)
}

/// `ProfileTint`: `None` while the pager does not page.
pub fn profile_tint() -> Option<El> {
    if !with_store(|s| s.paging()) {
        return None;
    }
    let pages = with_store(|s| s.profile_pages());
    let position = with_store(|s| s.pager_position());
    let dark = use_theme().dark;
    let slots: Vec<i32> = pages.iter().map(|p| p.slot).collect();
    let layers = pages.iter().enumerate().map(|(k, page)| {
        let theme = profile_theme(Some(&page.look), dark, LookSource::Own, None, true);
        let [top, bottom] = theme.window_tint;
        el().key(format!("profile-tint-{}", page.id))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .linear_gradient(std::f32::consts::PI, [(0.0, top), (1.0, bottom)])
            .opacity(page_opacity(&slots, k, position))
            .opacity_motion(springs::SMOOTH.anim())
            .inert()
    });
    Some(
        el().key("profile-tint")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .children(layers),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_page_fades_in_between_its_neighbour_slot_and_its_own() {
        let slots = [0, 1, 2];
        assert_eq!(page_opacity(&slots, 0, 1.5), 1.0);
        assert_eq!(page_opacity(&slots, 1, 0.5), 0.5);
        assert_eq!(page_opacity(&slots, 2, 0.5), 0.0);
        assert_eq!(page_opacity(&slots, 2, 2.0), 1.0);
    }

    #[test]
    fn a_whole_swipe_steps_one_page_and_stops_at_the_ends() {
        on_swipe(Phase::Swipe, Direction::Forward, 0.0, 200.0);
        assert_eq!(with_store(|s| s.pager_position()), 1.0);
        on_swipe(Phase::Ended, Direction::Back, 0.0, 200.0);
        on_swipe(Phase::Ended, Direction::Back, 0.0, 200.0);
        assert_eq!(with_store(|s| s.pager_position()), 0.0);
        on_swipe(Phase::Wheel, Direction::Forward, -100.0, 200.0);
        assert_eq!(with_store(|s| s.pager_position()), 0.5);
    }
}
