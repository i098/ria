// Ported from ardia apps/browser/src/components/omnibox/inline.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The inline completion of the field: how a field change reads, when a completion is accepted, and the list of
//! completion writes that wait for their echo.
//!
//! Changes from Ardia:
//! - Offsets are byte offsets in the field text, as [`Selection`] of the bar field holds them. A count of
//!   characters (`[...s].length`) is a count of `char`s.
//! - `PendingInline.orphaned?` is a `bool`.

pub use crate::omnibox::field::reverted_text::Selection;

/// `Inline` (`inline.ts:2`): a completion and the typed text it completes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inline {
    pub typed: String,
    pub completion: String,
}

/// `PendingInline` (`inline.ts:4`): a completion write that waits for its echo. An orphaned write was made for
/// typed text that changed since.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingInline {
    pub inline: Inline,
    pub orphaned: bool,
}

/// `FieldChange` (`inline.ts:6-17`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldChange {
    /// The user changed the text; `suppress` stops the next inline completion.
    Typed { typed: String, suppress: bool },
    /// The field shows a completion write: `settled` writes are done, and a `stale` echo is of an orphaned write.
    Echo {
        settled: usize,
        inline: Inline,
        stale: bool,
    },
}

/// `EditContext` (`inline.ts:20`): the selection before and after the edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditContext {
    pub before: Selection,
    pub after: Selection,
}

/// `fieldChange` (`inline.ts:22-29`): the field shows `next`. A text that is typed plus a pending completion is
/// the echo of that write, not typing.
pub fn field_change(
    typed: &str,
    shown: &str,
    next: &str,
    pending: &[PendingInline],
    edit: Option<EditContext>,
) -> FieldChange {
    let echo = pending.iter().position(|p| {
        next.len() == p.inline.typed.len() + p.inline.completion.len()
            && next.starts_with(&p.inline.typed)
            && next.ends_with(&p.inline.completion)
            && (p.orphaned || p.inline.typed == typed)
    });
    if let Some(i) = echo {
        return FieldChange::Echo {
            settled: i + 1,
            inline: pending[i].inline.clone(),
            stale: pending[i].orphaned,
        };
    }
    FieldChange::Typed {
        typed: next.to_owned(),
        suppress: prevents_inline(typed, shown, next, edit),
    }
}

/// `[...s].length`.
fn length(s: &str) -> usize {
    s.chars().count()
}

/// `preventsInline` (`inline.ts:33-46`): a paste, an insert of more than one character, a deletion or an edit
/// away from the end stops the next completion.
fn prevents_inline(typed: &str, shown: &str, next: &str, edit: Option<EditContext>) -> bool {
    let old = format!("{typed}{shown}");
    if let Some(edit) = edit {
        let lo = edit.before.start.min(edit.before.end);
        let hi = edit.before.start.max(edit.before.end);
        if hi <= old.len() {
            if next.len() < old.len() && edit.after.start <= lo {
                return true;
            }
            let inserted = next.len() as isize - (old.len() as isize - (hi - lo) as isize);
            if inserted >= 0
                && let (Some(head), Some(tail)) = (old.get(..lo), old.get(hi..))
                && next.starts_with(head)
                && next.ends_with(tail)
                && let Some(piece) = next.get(lo..lo + inserted as usize)
            {
                return length(piece) > 1;
            }
        }
    }
    if next.len() > typed.len()
        && let Some(added) = next.strip_prefix(typed)
    {
        return length(added) > 1;
    }
    only_removed(&old, next) || length(next) as isize - length(typed) as isize > 1
}

/// `previewFieldChange` (`inline.ts:48-51`): while a row's preview shows, a change that is no echo reads against
/// the preview.
pub fn preview_field_change(
    typed: &str,
    shown: &str,
    preview: Option<&str>,
    next: &str,
    pending: &[PendingInline],
    edit: Option<EditContext>,
) -> FieldChange {
    let change = field_change(typed, shown, next, pending, edit);
    match preview {
        Some(preview) if matches!(change, FieldChange::Typed { .. }) => {
            field_change(preview, "", next, &[], edit)
        }
        _ => change,
    }
}

/// `acceptsCompletion` (`inline.ts:53-55`): a caret at the end of typed plus shown accepts the completion.
pub fn accepts_completion(
    typed: &str,
    shown: &str,
    selection: Selection,
    pending: &[PendingInline],
) -> bool {
    !shown.is_empty()
        && pending.is_empty()
        && selection.start == selection.end
        && selection.start == typed.len() + shown.len()
}

/// `completionToWrite` (`inline.ts:57-61`): the write that makes the field show `wanted`, or `None` when it shows
/// it already or a write of it waits.
pub fn completion_to_write(
    typed: &str,
    wanted: &str,
    shown: &str,
    pending: &[PendingInline],
) -> Option<Inline> {
    let showing = match pending.last() {
        Some(last) if !last.orphaned && last.inline.typed == typed => &last.inline.completion,
        _ => shown,
    };
    (wanted != showing).then(|| Inline {
        typed: typed.to_owned(),
        completion: wanted.to_owned(),
    })
}

/// `settlesInline` (`inline.ts:63`).
pub fn settles_inline(written: bool, completion: &str, caret_allows: bool) -> bool {
    written && (completion.is_empty() || caret_allows)
}

/// `withoutFirst` (`inline.ts:65-68`): the list without the first write of `inline`.
pub fn without_first(pending: &[PendingInline], inline: &Inline) -> Vec<PendingInline> {
    let mut rest = pending.to_vec();
    if let Some(i) = rest.iter().position(|p| p.inline == *inline) {
        rest.remove(i);
    }
    rest
}

/// `onlyRemoved` (`inline.ts:70-77`): `next` is `from` with one run of text removed.
fn only_removed(from: &str, next: &str) -> bool {
    let (from, next) = (from.as_bytes(), next.as_bytes());
    if next.len() >= from.len() {
        return false;
    }
    let mut head = 0;
    while head < next.len() && next[head] == from[head] {
        head += 1;
    }
    let mut tail = 0;
    while tail < next.len() - head && next[next.len() - 1 - tail] == from[from.len() - 1 - tail] {
        tail += 1;
    }
    head + tail >= next.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(typed: &str, completion: &str, orphaned: bool) -> PendingInline {
        PendingInline {
            inline: Inline {
                typed: typed.into(),
                completion: completion.into(),
            },
            orphaned,
        }
    }

    fn typed(change: FieldChange) -> (String, bool) {
        match change {
            FieldChange::Typed { typed, suppress } => (typed, suppress),
            echo => panic!("expected typing, got {echo:?}"),
        }
    }

    #[test]
    fn typed_plus_a_pending_completion_is_an_echo() {
        let list = [
            pending("gi", "thub.com", false),
            pending("git", "hub.com", false),
        ];
        let change = field_change("git", "", "github.com", &list, None);
        assert_eq!(
            change,
            FieldChange::Echo {
                settled: 2,
                inline: list[1].inline.clone(),
                stale: false
            }
        );
        // An orphaned write echoes as stale even for other typed text.
        let change = field_change(
            "gitx",
            "",
            "github.com",
            &[pending("g", "ithub.com", true)],
            None,
        );
        assert!(matches!(change, FieldChange::Echo { stale: true, .. }));
    }

    #[test]
    fn one_letter_keeps_the_completion_and_a_paste_or_delete_stops_it() {
        assert_eq!(
            typed(field_change("gi", "thub.com", "git", &[], None)),
            ("git".into(), false)
        );
        assert!(
            typed(field_change("g", "ithub.com", "gith", &[], None)).1,
            "a paste of 3"
        );
        assert!(
            typed(field_change("git", "hub.com", "git", &[], None)).1,
            "the completion was deleted"
        );
        assert!(
            typed(field_change("git", "", "gi", &[], None)).1,
            "backspace"
        );
    }

    #[test]
    fn the_edit_context_finds_a_caret_move_and_an_insert_in_the_middle() {
        // Backspace with the caret inside the text.
        let edit = EditContext {
            before: Selection::caret(2),
            after: Selection::caret(1),
        };
        assert!(typed(field_change("git", "", "gt", &[], Some(edit))).1);
        // One letter typed over the selected completion.
        let edit = EditContext {
            before: Selection { start: 3, end: 10 },
            after: Selection::caret(4),
        };
        assert!(!typed(field_change("git", "hub.com", "gith", &[], Some(edit))).1);
    }

    #[test]
    fn a_preview_reads_the_change_against_the_preview_text() {
        let (text, suppress) = typed(preview_field_change(
            "g",
            "",
            Some("github.com"),
            "github.co",
            &[],
            None,
        ));
        assert_eq!(text, "github.co");
        assert!(suppress, "a deletion from the preview");
    }

    #[test]
    fn the_caret_at_the_end_accepts_and_a_write_waits_for_change() {
        assert!(accepts_completion(
            "git",
            "hub.com",
            Selection::caret(10),
            &[]
        ));
        assert!(!accepts_completion(
            "git",
            "hub.com",
            Selection { start: 3, end: 10 },
            &[]
        ));
        assert!(!accepts_completion("git", "", Selection::caret(3), &[]));
        assert_eq!(completion_to_write("git", "hub.com", "hub.com", &[]), None);
        let wait = [pending("git", "hub.com", false)];
        assert_eq!(completion_to_write("git", "hub.com", "", &wait), None);
        assert_eq!(
            completion_to_write("git", "", "hub.com", &[]),
            Some(Inline {
                typed: "git".into(),
                completion: String::new()
            })
        );
        assert_eq!(without_first(&wait, &wait[0].inline), Vec::new());
        assert!(settles_inline(true, "", false));
        assert!(!settles_inline(true, "x", false));
    }
}
