// Ported from ardia apps/browser/src/components/omnibox/useInlineCompletion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The inline completion of the field: it writes the completion after the typed text, reads the echo of that
//! write, and selects the completed part.
//!
//! Changes from Ardia:
//! - The hook is a value of the bar, [`InlineCompletion`]. The bar calls [`InlineCompletion::update`] and
//!   [`InlineCompletion::select`] after it builds the rows, where the original runs two layout effects.
//! - The native write (`completeInline`) is the [`InlineWriter`] trait and answers when it is called.
//!   [`AlwaysWritten`] stands in until the overlay host writes into the real field (`ria-surface`).
//! - The key-hold replay is a flag that the caller reads from its [`super::key_hold_replay::KeyHoldReplay`].
//! - `noteInlineCompletionShown` (telemetry) is not ported; [`InlineCompletion::shown_count`] counts the same
//!   shows.
//! - `PLATFORM_FEATURES.inlineWritesEcho` is true on the Mac, so the pending writes always take part in a read.

use super::inline::{
    EditContext, FieldChange, Inline, PendingInline, Selection, accepts_completion,
    completion_to_write, preview_field_change, settles_inline, without_first,
};

/// The answer of a write of the completion into the field (`completeInline`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineWriteResult {
    /// The field took no write (0).
    Refused,
    /// The field shows the completion (1).
    Written,
    /// A later write replaced this one; its echo settles it (2).
    Superseded,
}

/// Writes a completion into the field.
pub trait InlineWriter {
    fn write(&mut self, typed: &str, completion: &str) -> InlineWriteResult;
}

/// Every write is written.
#[derive(Clone, Copy, Debug, Default)]
pub struct AlwaysWritten;

impl InlineWriter for AlwaysWritten {
    fn write(&mut self, _typed: &str, _completion: &str) -> InlineWriteResult {
        InlineWriteResult::Written
    }
}

/// `caretAllowsInline` of `platform/inlineSelection.ts`: the Mac and Linux fields allow a completion at any caret.
pub fn caret_allows_inline(_start: usize, _end: usize, _typed_length: usize) -> bool {
    true
}

/// `useInlineCompletion` (`useInlineCompletion.ts:9-61`).
pub struct InlineCompletion {
    writer: Box<dyn InlineWriter>,
    inline: Option<Inline>,
    pending: Vec<PendingInline>,
    heard: String,
    counted: String,
    shown_count: u32,
}

impl Default for InlineCompletion {
    fn default() -> Self {
        InlineCompletion::new(Box::new(AlwaysWritten))
    }
}

impl InlineCompletion {
    pub fn new(writer: Box<dyn InlineWriter>) -> InlineCompletion {
        InlineCompletion {
            writer,
            inline: None,
            pending: Vec::new(),
            heard: String::new(),
            counted: String::new(),
            shown_count: 0,
        }
    }

    /// The completion the field shows after `typed` (`useInlineCompletion.ts:15`); none while a key replays.
    pub fn shown(&self, typed: &str, replaying: bool) -> &str {
        match &self.inline {
            Some(inline) if !replaying && inline.typed == typed => &inline.completion,
            _ => "",
        }
    }

    /// The write effect (`useInlineCompletion.ts:17-34`): new typed text orphans the pending writes; without a
    /// preview or a replay, the wanted completion is written when the field does not show it yet.
    pub fn update(
        &mut self,
        typed: &str,
        wanted: &str,
        preview: Option<&str>,
        replaying: bool,
        caret: Selection,
    ) {
        if typed != self.heard {
            self.heard = typed.to_owned();
            self.pending.iter_mut().for_each(|p| p.orphaned = true);
        }
        if preview.is_some() || replaying {
            return;
        }
        let shown = self.shown(typed, replaying).to_owned();
        if let Some(write) = completion_to_write(typed, wanted, &shown, &self.pending) {
            self.write(write, caret);
        }
    }

    /// Writes `write` into the field; a written or refused write leaves the pending list, a superseded one waits for
    /// its echo.
    fn write(&mut self, write: Inline, caret: Selection) {
        self.pending.push(PendingInline {
            inline: write.clone(),
            orphaned: false,
        });
        let result = self.writer.write(&write.typed, &write.completion);
        if result == InlineWriteResult::Superseded {
            return;
        }
        self.pending = without_first(&self.pending, &write);
        let allows = caret_allows_inline(caret.start, caret.end, write.typed.len());
        if settles_inline(
            result == InlineWriteResult::Written,
            &write.completion,
            allows,
        ) {
            self.inline = Some(write);
        }
    }

    /// `read` (`useInlineCompletion.ts:36-46`): a change of the field, read as an echo of a write or as typing.
    pub fn read(
        &mut self,
        typed: &str,
        preview: Option<&str>,
        replaying: bool,
        next: &str,
        edit: Option<EditContext>,
    ) -> FieldChange {
        let shown = self.shown(typed, replaying).to_owned();
        let change = preview_field_change(typed, &shown, preview, next, &self.pending, edit);
        match &change {
            FieldChange::Echo {
                settled,
                inline,
                stale,
            } => {
                self.pending.drain(..*settled);
                if !stale {
                    self.inline = Some(inline.clone());
                }
            }
            FieldChange::Typed { typed, .. } => {
                self.heard = typed.clone();
                self.inline = None;
            }
        }
        change
    }

    /// The select effect (`useInlineCompletion.ts:48-56`): the range of the shown completion to select, counted
    /// once per typed text and completion.
    pub fn select(
        &mut self,
        typed: &str,
        preview: Option<&str>,
        replaying: bool,
    ) -> Option<Selection> {
        let shown = self.shown(typed, replaying).to_owned();
        if shown.is_empty() {
            self.counted.clear();
        }
        if shown.is_empty() || preview.is_some() {
            return None;
        }
        let key = format!("{typed}\n{shown}");
        if self.counted != key {
            self.counted = key;
            self.shown_count += 1;
        }
        Some(Selection {
            start: typed.len(),
            end: typed.len() + shown.len(),
        })
    }

    /// `accepts` (`useInlineCompletion.ts:58`): the caret at the end of the completion accepts it.
    pub fn accepts(
        &self,
        typed: &str,
        preview: Option<&str>,
        replaying: bool,
        selection: Selection,
    ) -> bool {
        preview.is_none()
            && accepts_completion(
                typed,
                self.shown(typed, replaying),
                selection,
                &self.pending,
            )
    }

    /// How many completions showed, one per typed text and completion.
    pub fn shown_count(&self) -> u32 {
        self.shown_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers a fixed result.
    struct Answer(InlineWriteResult);

    impl InlineWriter for Answer {
        fn write(&mut self, _typed: &str, _completion: &str) -> InlineWriteResult {
            self.0
        }
    }

    #[test]
    fn a_written_completion_shows_and_is_selected_once() {
        let mut inline = InlineCompletion::default();
        inline.update("git", "hub.com", None, false, Selection::caret(3));
        assert_eq!(inline.shown("git", false), "hub.com");
        assert_eq!(inline.shown("gi", false), "", "only for its typed text");
        assert_eq!(inline.shown("git", true), "", "hidden while a key replays");
        assert_eq!(
            inline.select("git", None, false),
            Some(Selection { start: 3, end: 10 })
        );
        assert_eq!(
            inline.select("git", None, false),
            Some(Selection { start: 3, end: 10 })
        );
        assert_eq!(inline.shown_count(), 1);
        assert_eq!(
            inline.select("git", Some("github.com/x"), false),
            None,
            "no select under a preview"
        );
        assert!(inline.accepts("git", None, false, Selection::caret(10)));
        assert!(!inline.accepts("git", Some("x"), false, Selection::caret(10)));
    }

    #[test]
    fn a_preview_or_a_replay_writes_nothing() {
        let mut inline = InlineCompletion::default();
        inline.update(
            "git",
            "hub.com",
            Some("github.com/x"),
            false,
            Selection::caret(3),
        );
        inline.update("git", "hub.com", None, true, Selection::caret(3));
        assert_eq!(inline.shown("git", false), "");
    }

    #[test]
    fn a_superseded_write_waits_for_its_echo_and_typing_drops_it() {
        let mut inline = InlineCompletion::new(Box::new(Answer(InlineWriteResult::Superseded)));
        inline.update("git", "hub.com", None, false, Selection::caret(3));
        assert_eq!(inline.shown("git", false), "");
        let echo = inline.read("git", None, false, "github.com", None);
        assert!(matches!(echo, FieldChange::Echo { stale: false, .. }));
        assert_eq!(inline.shown("git", false), "hub.com");
        // Typing one more letter is typing, and drops the completion.
        let typed = inline.read("git", None, false, "gith", None);
        assert_eq!(
            typed,
            FieldChange::Typed {
                typed: "gith".into(),
                suppress: false
            }
        );
        assert_eq!(inline.shown("gith", false), "");
    }

    #[test]
    fn new_text_orphans_a_pending_write_and_its_echo_is_stale() {
        let mut inline = InlineCompletion::new(Box::new(Answer(InlineWriteResult::Superseded)));
        inline.update("git", "hub.com", None, false, Selection::caret(3));
        inline.update("gitx", "", None, false, Selection::caret(4));
        let echo = inline.read("gitx", None, false, "github.com", None);
        assert!(
            matches!(echo, FieldChange::Echo { stale: true, .. }),
            "{echo:?}"
        );
        assert_eq!(inline.shown("git", false), "", "a stale echo shows nothing");
    }

    #[test]
    fn a_refused_write_shows_nothing() {
        let mut inline = InlineCompletion::new(Box::new(Answer(InlineWriteResult::Refused)));
        inline.update("git", "hub.com", None, false, Selection::caret(3));
        assert_eq!(inline.shown("git", false), "");
    }
}
