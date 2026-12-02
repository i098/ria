// Ported from ardia apps/browser/src/components/window/useEmptyWindowPeek.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The peek of an empty window (`useEmptyWindowPeek`): a window that shows no tab peeks its closed dock, so the user
//! finds the tabs, and the peek stays while the window stays empty.
//!
//! Changes from Ardia:
//! - The effects of `useEmptyWindowPeek` become [`EmptyPeek::changed`], which the dock calls when the window becomes
//!   empty or not. The `AppState` listener (show again when the app comes to the front) is not ported: Rune has no
//!   app-state event in a view.

/// What the dock does to its peek after a change of the empty window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyAction {
    Show,
    Hide,
    Nothing,
}

/// `emptyWindowPeekCount` and the `shown` ref of `useEmptyWindowPeek`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmptyPeek {
    /// The peek shows for the empty window (`shown.current`); `held` keeps it out.
    pub shown: bool,
    /// The next open counts as an empty-window peek (`asked`).
    asked: bool,
}

impl EmptyPeek {
    /// `useEffect([empty])`: an empty window with the peek enabled shows it; a window that is no longer empty lets an
    /// empty-window peek go.
    pub fn changed(&mut self, empty: bool, enabled: bool) -> EmptyAction {
        if empty && enabled {
            self.shown = true;
            self.asked = true;
            return EmptyAction::Show;
        }
        self.asked = false;
        let was = std::mem::take(&mut self.shown);
        if was {
            EmptyAction::Hide
        } else {
            EmptyAction::Nothing
        }
    }

    /// `useEffect([enabled])`: the dock opened, so the empty window no longer holds a peek.
    pub fn enabled(&mut self, enabled: bool) {
        if !enabled {
            self.shown = false;
        }
    }

    /// `opened`: the peek opened. True when it counts as an empty-window peek (`noteSidebarEmptyWindowPeek`).
    pub fn opened(&mut self) -> bool {
        std::mem::take(&mut self.asked)
    }

    /// `byHand`: the user revealed the peek at the edge, so it does not count.
    pub fn by_hand(&mut self) {
        self.asked = false;
    }

    /// `held`: the empty window keeps the peek out.
    pub fn held(&self) -> bool {
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_window_peeks_once_and_holds_it() {
        let mut empty = EmptyPeek::default();
        assert_eq!(empty.changed(true, true), EmptyAction::Show);
        assert!(empty.held());
        assert!(empty.opened());
        assert!(!empty.opened());
        assert_eq!(empty.changed(false, true), EmptyAction::Hide);
        assert!(!empty.held());
        assert_eq!(empty.changed(false, true), EmptyAction::Nothing);
        assert_eq!(empty.changed(true, false), EmptyAction::Nothing);
        empty.changed(true, true);
        empty.by_hand();
        assert!(!empty.opened());
        empty.enabled(false);
        assert!(!empty.held());
    }
}
