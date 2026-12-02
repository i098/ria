// Ported from ardia apps/browser/src/components/omnibox/usePreviewSelection.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The caret around a preview: a selected row below the first shows its text in the field with the caret at its
//! end; when the preview ends, the field gets back the caret it had, or the range of the shown completion.
//!
//! Changes from Ardia:
//! - The hook is a value of the bar, [`PreviewSelection`]. [`PreviewSelection::update`] runs after each build of
//!   the rows and returns the selection that the original dispatches; it acts only when the preview text changed,
//!   as the effect of the original runs only then.
//! - Times are clock milliseconds that the caller passes, not `Date.now()`.
//! - Offsets are byte offsets of the field text.

use super::inline::Selection;

/// `RESTORE_ECHO_MS` (`usePreviewSelection.ts:4`).
pub const RESTORE_ECHO_MS: u64 = 150;
/// `RESTORE_ECHOES` (`usePreviewSelection.ts:5`).
pub const RESTORE_ECHOES: u32 = 2;

/// What the field shows and holds when the bar builds its rows.
#[derive(Clone, Copy, Debug)]
pub struct PreviewInput<'a> {
    pub previewing: bool,
    /// The text of the field.
    pub value: &'a str,
    pub typed: &'a str,
    pub shown_completion: &'a str,
    pub suppress_completion: bool,
    /// The selection of the field now.
    pub selection: Selection,
}

#[derive(Clone, Copy, Debug, Default)]
struct Echoes {
    until_ms: u64,
    left: u32,
}

#[derive(Clone, Debug)]
struct Entered {
    selection: Selection,
    typed: String,
}

/// `usePreviewSelection` (`usePreviewSelection.ts:7-60`).
#[derive(Clone, Debug, Default)]
pub struct PreviewSelection {
    echoes: Echoes,
    entered: Option<Entered>,
    /// The preview text of the last update; `None` before the first.
    before: Option<Option<String>>,
}

impl PreviewSelection {
    /// The effect (`usePreviewSelection.ts:28-43`): the selection to give the field, when the preview text
    /// changed.
    pub fn update(&mut self, input: PreviewInput<'_>, now_ms: u64) -> Option<Selection> {
        let shown = input.previewing.then(|| input.value.to_owned());
        let was = match self.before.replace(shown.clone()) {
            Some(was) if was == shown => return None,
            Some(was) => was,
            None => shown.clone(),
        };
        if let Some(shown) = &shown {
            if was.is_none() {
                self.entered = Some(Entered {
                    selection: input.selection,
                    typed: input.typed.to_owned(),
                });
            }
            return Some(Selection::caret(shown.len()));
        }
        let entry = self.entered.take();
        let was = was?;
        let completion = (!input.shown_completion.is_empty() && !input.suppress_completion)
            .then_some(Selection {
                start: input.typed.len(),
                end: input.value.len(),
            });
        let restored = completion.or_else(|| {
            entry
                .filter(|e| e.typed == input.typed && input.shown_completion.is_empty())
                .map(|e| e.selection)
        })?;
        self.echoes = Echoes {
            until_ms: now_ms + RESTORE_ECHO_MS,
            left: if was == input.value {
                0
            } else {
                RESTORE_ECHOES
            },
        };
        Some(restored)
    }

    /// `settle` (`usePreviewSelection.ts:46-48`).
    pub fn settle(&mut self) {
        self.echoes.left = 0;
    }

    /// `edited` (`usePreviewSelection.ts:49-52`).
    pub fn edited(&mut self) {
        self.echoes.left = 0;
        self.entered = None;
    }

    /// `isRestoreEcho` (`usePreviewSelection.ts:53-58`): a caret at the end of `value` soon after a restore is
    /// the echo of the restore, not a move of the user.
    pub fn is_restore_echo(&mut self, next: Selection, value: &str, now_ms: u64) -> bool {
        let pending = &mut self.echoes;
        if pending.left == 0
            || now_ms >= pending.until_ms
            || next.start != value.len()
            || next.end != value.len()
        {
            return false;
        }
        pending.left -= 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input<'a>(
        previewing: bool,
        value: &'a str,
        typed: &'a str,
        shown: &'a str,
        selection: Selection,
    ) -> PreviewInput<'a> {
        PreviewInput {
            previewing,
            value,
            typed,
            shown_completion: shown,
            suppress_completion: false,
            selection,
        }
    }

    #[test]
    fn a_preview_puts_the_caret_at_its_end_and_gives_the_old_caret_back() {
        let mut preview = PreviewSelection::default();
        assert_eq!(
            preview.update(input(false, "gith", "gith", "", Selection::caret(2)), 0),
            None
        );
        assert_eq!(
            preview.update(
                input(true, "github.com/x", "gith", "", Selection::caret(2)),
                0
            ),
            Some(Selection::caret(12))
        );
        assert_eq!(
            preview.update(
                input(true, "github.com/x", "gith", "", Selection::caret(12)),
                0
            ),
            None,
            "no change"
        );
        assert_eq!(
            preview.update(input(false, "gith", "gith", "", Selection::caret(12)), 1000),
            Some(Selection::caret(2))
        );
        // Two carets at the end within 150 ms are echoes of the restore.
        assert!(preview.is_restore_echo(Selection::caret(4), "gith", 1100));
        assert!(preview.is_restore_echo(Selection::caret(4), "gith", 1100));
        assert!(!preview.is_restore_echo(Selection::caret(4), "gith", 1100));
    }

    #[test]
    fn leaving_a_preview_selects_the_shown_completion() {
        let mut preview = PreviewSelection::default();
        preview.update(
            input(false, "github.com", "git", "hub.com", Selection::caret(3)),
            0,
        );
        preview.update(
            input(true, "gitlab.com", "git", "hub.com", Selection::caret(3)),
            0,
        );
        assert_eq!(
            preview.update(
                input(false, "github.com", "git", "hub.com", Selection::caret(10)),
                10
            ),
            Some(Selection { start: 3, end: 10 })
        );
        assert!(
            !preview.is_restore_echo(Selection::caret(10), "github.com", 200),
            "too late"
        );
    }
}
