// Ported from ardia apps/browser/src/components/window/usePeek.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The peek of the sidebar (`usePeek`): the sidebar slides out from the window edge over a closed dock and slides
//! back after a short delay.
//!
//! Changes from Ardia:
//! - Rune runs the slide: [`Peek::slide`] is the target (0 or 1) and [`Peek::anim`] the tween to it. The close
//!   delay (`PEEK_CLOSE_DELAY_MS`) is the delay of the tween, so a pointer that comes back inside the delay starts a
//!   newer tween and cancels the close, as `clearTimeout(hideTimer)` does.
//! - `held` is asked when the close is asked, not when its timer fires; the tween has no callback at its start.
//! - The peek leaves `live` at once when it closes; Rune keeps drawing the panel through the tween, so the state
//!   `leaving` is never seen (`setLeaving` of `slideOut` has no reader in Ria yet).
//! - The wait for the app to come to the front (`appInFront`, `waitingForFocus`) and the telemetry of
//!   `sampleSlide` (`noteSidebarPeekPastTarget`) are not ported: Rune has no app-state event in a view.

use rune::{Anim, AnimExt};

use super::motion::{PEEK_CLOSE_DELAY_MS, peek_anim};

/// The state of one peek.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peek {
    /// The panel shows (`live`).
    pub live: bool,
    /// The panel slides back (`leaving`).
    pub leaving: bool,
    /// The panel is out or on its way out (`out.current`).
    pub out: bool,
    /// A close waits until `held` lets it go (`heldBack.current`).
    pub held_back: bool,
    /// The target of the slide: 1 out, 0 at the edge.
    pub slide: f32,
    /// The tween of the last move of the slide.
    pub anim: Anim,
}

impl Default for Peek {
    fn default() -> Self {
        Peek {
            live: false,
            leaving: false,
            out: false,
            held_back: false,
            slide: 0.0,
            anim: Anim::INSTANT,
        }
    }
}

impl Peek {
    /// `show`: slide out. Returns `Some(bounce)` when the peek opens anew, the `onOpen` call; `bounce` is true when it
    /// opens again before the last close finished.
    pub fn show(&mut self, enabled: bool, arc: bool) -> Option<bool> {
        self.held_back = false;
        if !enabled {
            return None;
        }
        let opened = (!self.out).then_some(self.live);
        self.out = true;
        self.leaving = false;
        self.live = true;
        self.slide = 1.0;
        self.anim = peek_anim(true, arc, 0.0);
        opened
    }

    /// `hide`: slide back after the close delay, or at once with `now` (the pointer left to another screen). A peek
    /// that `held` keeps waits for [`Self::recheck`]. Returns true when the peek slides back (`onSlideOut`).
    pub fn hide(&mut self, now: bool, held: bool, arc: bool) -> bool {
        if !self.out {
            return false;
        }
        self.held_back = held;
        if held {
            return false;
        }
        self.out = false;
        self.live = false;
        self.leaving = false;
        self.slide = 0.0;
        let delay = if now { 0.0 } else { PEEK_CLOSE_DELAY_MS };
        self.anim = peek_anim(false, arc, delay);
        true
    }

    /// `recheck`: a close held back runs once `held` lets it go.
    pub fn recheck(&mut self, held: bool, arc: bool) -> bool {
        if !self.held_back || held {
            return false;
        }
        self.held_back = false;
        self.hide(false, false, arc)
    }

    /// `reset`: the dock opened; the peek lands at the edge at once.
    pub fn reset(&mut self) {
        *self = Peek::default();
    }

    /// `enabled` turned off (`useEffect([enabled])`): a live peek slides back at once.
    pub fn disable(&mut self, arc: bool) -> bool {
        self.held_back = false;
        self.live && self.hide(true, false, arc)
    }

    /// The tween of the slide, with no delay: for the layers that follow it without the close delay.
    pub fn anim_now(&self) -> Anim {
        self.anim.delay(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peek_opens_once_and_closes_after_the_delay() {
        let mut peek = Peek::default();
        assert_eq!(peek.show(false, false), None);
        assert_eq!(peek.show(true, false), Some(false));
        assert_eq!(peek.show(true, false), None);
        assert!(peek.live && peek.slide == 1.0);
        assert!(peek.hide(false, false, false));
        assert!(!peek.live && peek.slide == 0.0);
        assert_eq!(peek.anim.delay, PEEK_CLOSE_DELAY_MS / 1000.0);
        assert!(!peek.hide(false, false, false));
    }

    #[test]
    fn a_held_peek_closes_on_recheck() {
        let mut peek = Peek::default();
        peek.show(true, true);
        assert!(!peek.hide(false, true, true));
        assert!(peek.live && peek.held_back);
        assert!(!peek.recheck(true, true));
        assert!(peek.recheck(false, true));
        assert!(!peek.live);
    }

    #[test]
    fn a_closing_peek_shown_again_cancels_the_close() {
        let mut peek = Peek::default();
        peek.show(true, false);
        peek.hide(false, false, false);
        assert_eq!(peek.show(true, false), Some(false));
        assert!(peek.live && peek.anim.delay == 0.0);
        assert!(peek.disable(false));
        assert_eq!(peek.anim.delay, 0.0);
        peek.reset();
        assert_eq!(peek, Peek::default());
    }
}
