// Ported from ardia apps/browser/src/components/omnibox/useRevertRepair.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The repair of the first keystroke that the native field drops: each change goes through the revert watch of
//! [`super::reverted_text`] before the bar sees it.
//!
//! Changes from Ardia:
//! - The hook is a value that the bar keeps with its field ([`RevertRepair`]); its two layout effects are
//!   [`RevertRepair::value_changed`], which the field calls after each change it hands on.
//! - `barFieldMarks.repair` and `noteDroppedLetterRestored` (telemetry) are not ported: Ria has no telemetry store.
//! - The repair runs only where `PLATFORM_FEATURES.textInputRevertsFirstChange` is set, as in Ardia. The Mac build
//!   leaves it off (`ria_state::shared::platform_features`), and Rune draws its own field, which never reverts.

use ria_state::shared::platform_features::PLATFORM_FEATURES;

use super::reverted_text::{RevertWatch, Selection, read_native_text, wrote_over_field};

/// `useRevertRepair` (`useRevertRepair.ts:9-54`): the watch, the last caret, the text handed on and the caret to
/// restore once the bar shows the repaired text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RevertRepair {
    watch: RevertWatch,
    caret: Selection,
    handed_on: Option<String>,
    pending: Option<(String, usize)>,
}

impl RevertRepair {
    /// `changed` (`useRevertRepair.ts:36-47`): the text to hand on for the native text `next` at `now_ms`.
    pub fn changed(&mut self, next: &str, now_ms: u64) -> String {
        self.changed_with(
            PLATFORM_FEATURES.text_input_reverts_first_change,
            next,
            now_ms,
        )
    }

    fn changed_with(&mut self, reverts: bool, next: &str, now_ms: u64) -> String {
        if !reverts {
            return next.to_owned();
        }
        let read = read_native_text(&self.watch, next, self.caret, now_ms);
        self.watch = read.watch;
        self.pending = read.caret.map(|at| (read.text.clone(), at));
        self.handed_on = Some(read.text.clone());
        read.text
    }

    /// `selected` (`useRevertRepair.ts:49-51`): the caret moved.
    pub fn selected(&mut self, next: Selection) {
        self.caret = next;
    }

    /// The two layout effects on `value` (`useRevertRepair.ts:21-34`): a value that this repair did not hand on
    /// wrote over the field, and a restored text gets its caret back. Returns the caret to set.
    pub fn value_changed(&mut self, value: &str) -> Option<Selection> {
        if self
            .handed_on
            .as_deref()
            .is_some_and(|handed| handed != value)
        {
            self.watch = wrote_over_field(std::mem::take(&mut self.watch));
        }
        let (text, at) = self.pending.take()?;
        if !value.starts_with(&text) {
            return None;
        }
        self.caret = Selection::caret(at);
        Some(self.caret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restore_hands_on_the_repaired_text_and_sets_the_caret_after_it() {
        let mut repair = RevertRepair::default();
        for (next, now) in [("a", 0), ("ab", 50)] {
            let text = repair.changed_with(true, next, now);
            assert_eq!(repair.value_changed(&text), None);
            repair.selected(Selection::caret(text.len()));
        }
        let text = repair.changed_with(true, "ac", 100);
        assert_eq!(text, "abc");
        assert_eq!(repair.value_changed(&text), Some(Selection::caret(3)));
    }

    #[test]
    fn a_value_from_elsewhere_stops_the_repair() {
        let mut repair = RevertRepair::default();
        for (next, now) in [("a", 0), ("ab", 50)] {
            let text = repair.changed_with(true, next, now);
            repair.value_changed(&text);
            repair.selected(Selection::caret(text.len()));
        }
        repair.value_changed("ab completed");
        repair.selected(Selection::caret(2));
        assert_eq!(repair.changed_with(true, "ac", 100), "ac");
    }

    #[test]
    fn the_repair_is_off_where_the_field_never_reverts() {
        let mut repair = RevertRepair::default();
        assert_eq!(repair.changed_with(false, "ac", 0), "ac");
    }
}
