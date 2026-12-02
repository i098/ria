// Ported from ardia apps/browser/src/components/omnibox/useBarText.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The bar text of one bar and its caret tracker, restored from the saved New Tab query.
//!
//! Changes from Ardia:
//! - The hook is a function that returns the start state; the bar owns the state after that.
//! - The saved New Tab queries (`savedNtpQuery` and `saveNtpQuery` of `state/omnibox/barState.ts:20-27`) are
//!   [`NtpQueries`], a value of the window, in the place of a module map. `ria_state::omnibox` replaces it later.

use std::collections::HashMap;

use super::bar_text::{BarSnapshot, BarText, Selection, SelectionTracker};

/// The saved queries of the New Tab bars, by tab id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NtpQueries(HashMap<String, BarSnapshot>);

impl NtpQueries {
    /// `savedNtpQuery` (`barState.ts:22`).
    pub fn saved(&self, tab_id: &str) -> Option<&BarSnapshot> {
        self.0.get(tab_id)
    }

    /// `saveNtpQuery` (`barState.ts:24-27`): a bar with typed text or a scope is saved, another one is dropped.
    pub fn save(&mut self, tab_id: &str, snapshot: Option<BarSnapshot>) {
        match snapshot {
            Some(s) if !s.typed.is_empty() || s.scope.is_some() => {
                self.0.insert(tab_id.to_owned(), s);
            }
            _ => {
                self.0.remove(tab_id);
            }
        }
    }
}

/// `useBarText` (`useBarText.ts:5-13`): a hero bar starts from the saved query of its tab, else from
/// `initial_text`; the tracker starts at the restored caret, else at the end of the text.
pub fn bar_text(
    hero: bool,
    tab_id: &str,
    initial_text: &str,
    saved: &NtpQueries,
) -> (BarText, SelectionTracker) {
    let restored = hero.then(|| saved.saved(tab_id)).flatten();
    let bar = BarText::initial(restored, initial_text);
    let start = restored.map_or(Selection::caret(bar.typed.len()), |r| r.selection);
    (bar, SelectionTracker::new(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hero_bar_restores_its_saved_query_and_a_panel_does_not() {
        let mut saved = NtpQueries::default();
        saved.save(
            "t1",
            Some(BarSnapshot {
                typed: "rust".into(),
                edited: true,
                selection: Selection::caret(2),
                selected: 1,
                ..BarSnapshot::default()
            }),
        );
        let (bar, tracker) = bar_text(true, "t1", "", &saved);
        assert_eq!(
            (bar.typed.as_str(), bar.edited, bar.selected),
            ("rust", true, 1)
        );
        assert_eq!(tracker.current, Selection::caret(2));
        let (panel, tracker) = bar_text(false, "t1", "ria.dev", &saved);
        assert_eq!(panel.typed, "ria.dev");
        assert_eq!(tracker.current, Selection::caret(7));
        saved.save("t1", Some(BarSnapshot::default()));
        assert!(saved.saved("t1").is_none());
    }
}
