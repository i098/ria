// Ported from ardia apps/browser/src/components/sidebar/ListMotion.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The motion of a list (`ListMotion.tsx`): when entries open, close or move, the kept rows slide to their new
//! places, the tail and the New Tab row slide with the list, and a closed entry leaves a ghost
//! ([`super::ghost`]).
//!
//! Changes from Ardia:
//! - Ardia translates each row from its old place by an `Animated.Value`. Rune moves a row on its layout motion,
//!   so a plan only chooses which rows slide: a row whose offset changed and whose path crosses the visible band
//!   (`seenSliding`) slides on [`slide_spring`]; any other row lands at once.
//! - The plan of a list lives in a thread-local map keyed by the scope of the list (`list` or `group:<id>`), in
//!   place of the refs of the hook. A second plan merges into the running slides: a key that moves again takes
//!   its new slide.
//! - An overrun is counted in [`overruns`] in place of `noteSidebarMotion("overrun")`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use rune::{El, Spring, el};

use super::ghost::ghost_transition;
use super::settle::{ListBand, Offsets, Slide, offsets, seen_sliding, settle_slides};
use crate::sidebar::kit::tokens::sidebar_motion;
use crate::ui::theme::layout;

/// The key of the tail of a list (`TAIL`).
pub const TAIL: &str = "~tail";
/// The time a slide may run past its length before it counts as an overrun (`FRAME_SLACK_MS`).
const FRAME_SLACK_MS: f64 = 50.0;

/// The slide of a row (A-115): `SIDEBAR_MOTION.listSlide` with no bounce.
// shortcut: Rune layout motion runs on springs, so `curve.cssEase` is a spring of the same length.
pub fn slide_spring() -> Spring {
    Spring::new(sidebar_motion::LIST_SLIDE / 1000.0, 0.0)
}

/// What a list remembers between two views.
#[derive(Default)]
struct ScopeState {
    entries: Vec<String>,
    offsets: Offsets,
    slides: HashMap<String, Slide>,
    /// The clock until which an added row slides in, so the row after it clips.
    clip_until: f64,
    overruns: u32,
}

thread_local! {
    static SCOPES: RefCell<HashMap<String, ScopeState>> = RefCell::new(HashMap::new());
}

/// The overruns that the list `scope` counted.
pub fn overruns(scope: &str) -> u32 {
    SCOPES.with_borrow(|s| s.get(scope).map_or(0, |st| st.overruns))
}

/// Forget every list, as a new window does.
pub fn reset() {
    SCOPES.with_borrow_mut(HashMap::clear);
}

/// The motion of one list for one view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListMotion {
    pub animated: bool,
    /// The keys whose slide runs; [`TAIL`] for the tail.
    pub moving: HashSet<String>,
    /// An added row slides in, so the tail clips until it lands.
    pub clipped: bool,
}

/// `useListMotion` (`ListMotion.tsx:140-290`): compare the entries of `scope` with the last view, start a slide
/// for each row that moved where the band sees it, and settle the slides past their deadline. A list that does not
/// animate (`animated` false: not the current page, or off screen) moves nothing.
pub fn plan(
    scope: &str,
    entries: &[String],
    height: impl Fn(&str) -> f32,
    now: f64,
    band: Option<ListBand>,
    animated: bool,
) -> ListMotion {
    let next = offsets(entries, &height, 0, 0.0);
    SCOPES.with_borrow_mut(|scopes| {
        let state = scopes.entry(scope.to_owned()).or_default();
        if !animated {
            state.slides.clear();
        } else if state.entries != entries {
            plan_moves(state, entries, &next, &height, now, band);
        }
        state.entries = entries.to_vec();
        state.offsets = next;
        for slide in state.slides.values_mut() {
            slide.run = now < slide.at + sidebar_motion::LIST_SLIDE as f64;
            slide.landed = !slide.run;
        }
        if settle_slides(state.slides.values_mut(), now) {
            state.overruns += 1;
        }
        state.slides.retain(|_, s| s.until != 0.0);
        ListMotion {
            animated,
            moving: state.slides.keys().cloned().collect(),
            clipped: animated && now < state.clip_until,
        }
    })
}

/// The moves of `ListMotion.tsx:78-110`: each kept row, and the tail, that changed its top.
fn plan_moves(
    state: &mut ScopeState,
    entries: &[String],
    next: &Offsets,
    height: &impl Fn(&str) -> f32,
    now: f64,
    band: Option<ListBand>,
) {
    let until = now + sidebar_motion::LIST_SLIDE as f64 + FRAME_SLACK_MS;
    let mut start = |key: &str, top: f32, row: f32, from: f32| {
        if from != 0.0 && seen_sliding(top, row, from, band) {
            state.slides.insert(
                key.to_owned(),
                Slide {
                    value: from,
                    from,
                    at: now,
                    until,
                    run: true,
                    landed: false,
                },
            );
        }
    };
    for entry in entries {
        let (Some(was), Some(top)) = (state.offsets.at.get(entry), next.at.get(entry)) else {
            continue;
        };
        start(entry, *top, height(entry), was - top);
    }
    if !state.entries.is_empty() {
        start(
            TAIL,
            next.end,
            layout::row_height(),
            state.offsets.end - next.end,
        );
    }
    let added = entries.iter().any(|e| !state.offsets.at.contains_key(e));
    if added && !state.entries.is_empty() {
        state.clip_until = now + sidebar_motion::LIST_SLIDE as f64;
    }
}

impl ListMotion {
    /// The layout spring of `key`: the slide while it runs, else none.
    pub fn spring(&self, key: &str) -> Spring {
        if self.moving.contains(key) {
            slide_spring()
        } else {
            Spring::NONE
        }
    }

    /// The slot of the entry `key` (`SidebarEntry` with its `motion`): it slides on its plan and leaves as a ghost.
    pub fn slot(&self, key: &str, node: El) -> El {
        el().key(key.to_owned())
            .w_full()
            .motion(self.spring(key))
            .transition(ghost_transition(self.animated))
            .child(node)
    }

    /// The tail of the list (the New Tab row, the clean-up card): it slides with the list, and clips while an
    /// added row slides in (`tailClip`).
    pub fn tail(&self, key: &str, node: El) -> El {
        let slot = el()
            .key(key.to_owned())
            .w_full()
            .motion(self.spring(TAIL))
            .child(node);
        if self.clipped {
            slot.clip_rounded(0.0)
        } else {
            slot
        }
    }
}
