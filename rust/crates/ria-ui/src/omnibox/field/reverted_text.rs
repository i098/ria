// Ported from ardia apps/browser/src/components/omnibox/revertedText.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The revert watch: within 3 s of the first keystroke, a native write that drops the typed letters and keeps only
//! the first one plus the new one is a revert, and the lost letters go back in.
//!
//! Changes from Ardia:
//! - Lengths and the caret are byte offsets of the Rust string, where Ardia counts UTF-16 units. A revert needs
//!   plain ASCII text (`plain`), so the offsets of a restore are the same in both.
//! - "One letter more" is one more `char`; Ardia counts one more UTF-16 unit.

/// `REVERT_WINDOW_MS` (`revertedText.ts:3`).
pub const REVERT_WINDOW_MS: u64 = 3000;

/// A caret or a selection in the field (`Selection` of `inline.ts`), as byte offsets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub start: usize,
    pub end: usize,
}

impl Selection {
    pub fn caret(at: usize) -> Selection {
        Selection { start: at, end: at }
    }
}

/// The letters that a revert dropped, and where they go back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost {
    pub at: usize,
    pub text: String,
}

/// `RevertWatch` (`revertedText.ts:5-13`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevertWatch {
    pub first: Option<String>,
    pub first_at: u64,
    pub heard: String,
    pub typed_only: bool,
    pub lost: Option<Lost>,
    pub shown: String,
    pub spent: bool,
}

/// `freshRevertWatch` (`revertedText.ts:17`).
impl Default for RevertWatch {
    fn default() -> Self {
        RevertWatch {
            first: None,
            first_at: 0,
            heard: String::new(),
            typed_only: true,
            lost: None,
            shown: String::new(),
            spent: false,
        }
    }
}

/// `RevertRead` (`revertedText.ts:15`): the text to hand on, the next watch, the caret to set and what was restored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevertRead {
    pub text: String,
    pub watch: RevertWatch,
    pub caret: Option<usize>,
    pub restored: Option<Lost>,
}

/// `wroteOverField` (`revertedText.ts:19`): something other than typing wrote the field.
pub fn wrote_over_field(watch: RevertWatch) -> RevertWatch {
    RevertWatch {
        lost: None,
        typed_only: false,
        ..watch
    }
}

fn typed_one_more(from: &str, to: &str) -> bool {
    to.strip_prefix(from)
        .is_some_and(|tail| tail.chars().count() == 1)
}

fn plain(text: &str) -> bool {
    text.bytes().all(|b| (0x20..=0x7e).contains(&b))
}

fn caret_at_end(caret: Selection, texts: &[&str]) -> bool {
    caret.start == caret.end && texts.iter().any(|t| caret.end == t.len())
}

fn with_lost(native: &str, lost: &Lost) -> String {
    let at = lost.at.min(native.len());
    format!("{}{}{}", &native[..at], lost.text, &native[at..])
}

fn hand_on(text: &str, watch: RevertWatch) -> RevertRead {
    RevertRead {
        text: text.to_owned(),
        watch,
        caret: None,
        restored: None,
    }
}

/// `readNativeText` (`revertedText.ts:29-55`): read the text `next` that the native field reports, with the caret
/// before it and the time `now` in milliseconds.
pub fn read_native_text(watch: &RevertWatch, next: &str, caret: Selection, now: u64) -> RevertRead {
    let typed = caret_at_end(caret, &[&watch.heard, next]) && typed_one_more(&watch.heard, next);
    let heard = RevertWatch {
        heard: next.to_owned(),
        ..watch.clone()
    };
    if let Some(lost) = &watch.lost {
        return repair_after_lost(watch, lost, typed, next, heard);
    }
    let Some(first) = watch.first.as_deref() else {
        return hear_first(watch, next, now, typed, heard);
    };
    if reverted(watch, first, next, caret, now) {
        return reopen(first, watch, heard, next);
    }
    hand_on(
        next,
        RevertWatch {
            typed_only: watch.typed_only && typed,
            ..heard
        },
    )
}

/// The read after the lost text came back from the field, or the user typed again (`revertedText.ts:31-44`).
fn repair_after_lost(
    watch: &RevertWatch,
    lost: &Lost,
    typed: bool,
    next: &str,
    heard: RevertWatch,
) -> RevertRead {
    if !typed || typed_one_more(&watch.shown, next) {
        let watch = RevertWatch {
            lost: None,
            typed_only: false,
            ..heard
        };
        return hand_on(next, watch);
    }
    let text = with_lost(next, lost);
    let caret = Some(text.len());
    let watch = RevertWatch {
        shown: text.clone(),
        ..heard
    };
    RevertRead {
        text,
        watch,
        caret,
        restored: None,
    }
}

/// The first read of the field: it records the first text (`revertedText.ts:45-54`).
fn hear_first(
    watch: &RevertWatch,
    next: &str,
    now: u64,
    typed: bool,
    heard: RevertWatch,
) -> RevertRead {
    let watch = RevertWatch {
        first: Some(next.to_owned()),
        first_at: now,
        typed_only: watch.typed_only && typed,
        ..heard
    };
    hand_on(next, watch)
}

/// The field lost the typed text in one keystroke (`revertedText.ts`): write it back at its place.
fn reopen(first: &str, watch: &RevertWatch, heard: RevertWatch, next: &str) -> RevertRead {
    let lost = Lost {
        at: first.len(),
        text: watch.heard[first.len()..].to_owned(),
    };
    let text = with_lost(next, &lost);
    RevertRead {
        caret: Some(text.len()),
        watch: RevertWatch {
            lost: Some(lost.clone()),
            shown: text.clone(),
            spent: true,
            ..heard
        },
        text,
        restored: Some(lost),
    }
}

/// The window and the growth that mark the lost typed text (`revertedText.ts:45-54`).
fn reverted(watch: &RevertWatch, first: &str, next: &str, caret: Selection, now: u64) -> bool {
    !watch.spent
        && watch.typed_only
        && in_window(watch, now)
        && caret_at_end(caret, &[&watch.heard, next])
        && grew_from(watch, first, next)
        && plain(&watch.heard)
        && plain(next)
}

/// The revert window still holds at `now`.
fn in_window(watch: &RevertWatch, now: u64) -> bool {
    now.saturating_sub(watch.first_at) <= REVERT_WINDOW_MS
}

/// The heard text grew from `first` by one typed character, and `next` did not delete it.
fn grew_from(watch: &RevertWatch, first: &str, next: &str) -> bool {
    watch.heard.len() > first.len()
        && watch.heard.starts_with(first)
        && typed_one_more(first, next)
        && !(watch.heard.len() > next.len() && watch.heard.starts_with(next))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type `steps` of `(native text, time)`, each with the caret at the end of the text before it.
    fn run(steps: &[(&str, u64)]) -> Vec<RevertRead> {
        let mut watch = RevertWatch::default();
        let mut caret = Selection::default();
        steps
            .iter()
            .map(|&(next, now)| {
                let read = read_native_text(&watch, next, caret, now);
                watch = read.watch.clone();
                caret = Selection::caret(read.caret.unwrap_or(next.len()));
                read
            })
            .collect()
    }

    #[test]
    fn a_revert_inside_the_window_restores_the_lost_letters_and_moves_the_caret() {
        let reads = run(&[("a", 0), ("ab", 50), ("ac", 100)]);
        let last = &reads[2];
        assert_eq!(last.text, "abc");
        assert_eq!(last.caret, Some(3));
        assert_eq!(
            last.restored,
            Some(Lost {
                at: 1,
                text: "b".into()
            })
        );
    }

    #[test]
    fn typing_on_after_a_restore_keeps_the_lost_letters_until_the_field_shows_them() {
        let reads = run(&[
            ("a", 0),
            ("ab", 50),
            ("ac", 100),
            ("acd", 150),
            ("abcde", 200),
        ]);
        assert_eq!(reads[3].text, "abcd");
        assert_eq!(reads[3].caret, Some(4));
        assert_eq!(
            reads[4].text, "abcde",
            "the field shows the restored text now"
        );
        assert_eq!(reads[4].watch.lost, None);
    }

    #[test]
    fn no_restore_after_the_window_or_for_a_delete_or_after_a_write_over() {
        assert_eq!(run(&[("a", 0), ("ab", 50), ("ac", 3101)])[2].text, "ac");
        assert_eq!(run(&[("a", 0), ("ab", 50), ("a", 100)])[2].text, "a");
        let mut watch = RevertWatch::default();
        for (next, now) in [("a", 0), ("ab", 50)] {
            let caret = Selection::caret(watch.heard.len());
            watch = read_native_text(&watch, next, caret, now).watch;
        }
        let watch = wrote_over_field(watch);
        assert_eq!(
            read_native_text(&watch, "ac", Selection::caret(2), 100).text,
            "ac"
        );
    }

    #[test]
    fn one_restore_per_watch() {
        let reads = run(&[
            ("a", 0),
            ("ab", 50),
            ("ac", 100),
            ("x", 150),
            ("xy", 200),
            ("xz", 250),
        ]);
        assert_eq!(reads[5].text, "xz");
    }
}
