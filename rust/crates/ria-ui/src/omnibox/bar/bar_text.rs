// Ported from ardia apps/browser/src/components/omnibox/barText.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The text state of one bar, its reducer and the caret tracker.
//!
//! Changes from Ardia:
//! - `previewText` and `fullUrlShown` live in `suggestions::bar_items`, which reads them; this file does not copy
//!   them.
//! - The reducer changes the state in place ([`BarText::reduce`]) in place of returning a copy.
//! - The tracker takes the clock time of each call (`now_ms`) in place of a clock function.
//! - Offsets are byte offsets in the field text, as [`Selection`] of the bar field holds them.

use ria_core::search::site_search::SearchScope;

pub use crate::omnibox::field::reverted_text::Selection;

/// `BarSnapshot` (`state/omnibox/barState.ts:11-18`): what a New Tab bar saves when it unmounts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarSnapshot {
    pub typed: String,
    pub edited: bool,
    pub selection: Selection,
    pub selected: usize,
    pub scope: Option<SearchScope>,
    pub scope_from: String,
}

/// `BarText` (`barText.ts:6-14`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarText {
    pub typed: String,
    pub edited: bool,
    pub suppress_completion: bool,
    pub selected: usize,
    pub scope: Option<SearchScope>,
    pub scope_from: String,
    pub pending_selection: Option<Selection>,
}

/// `BarEvent` (`barText.ts:16-28`).
#[derive(Clone, Debug, PartialEq)]
pub enum BarEvent {
    Typed {
        text: String,
        suppress: bool,
        selected: usize,
    },
    Edited {
        text: String,
        caret: usize,
    },
    CaretAccepted {
        text: String,
    },
    TabAccepted {
        text: String,
    },
    Calculated {
        text: String,
    },
    CompletionDropped,
    EnteredScope {
        scope: SearchScope,
        from: String,
    },
    LeftScope {
        restore: Option<String>,
    },
    Reset,
    Selected {
        index: usize,
    },
    Select {
        selection: Selection,
    },
    SelectionApplied,
}

impl BarText {
    /// `initialBar` (`barText.ts:30-40`): the saved query of a New Tab bar, else `initial_text` selected whole.
    pub fn initial(restored: Option<&BarSnapshot>, initial_text: &str) -> BarText {
        let Some(r) = restored else {
            return BarText {
                typed: initial_text.to_owned(),
                suppress_completion: true,
                pending_selection: (!initial_text.is_empty()).then_some(Selection {
                    start: 0,
                    end: initial_text.len(),
                }),
                ..BarText::default()
            };
        };
        BarText {
            typed: r.typed.clone(),
            edited: r.edited,
            suppress_completion: true,
            selected: r.selected,
            scope: r.scope.clone(),
            scope_from: r.scope_from.clone(),
            pending_selection: Some(r.selection),
        }
    }

    /// `barReducer` (`barText.ts:52-80`).
    pub fn reduce(&mut self, e: BarEvent) {
        match e {
            BarEvent::Typed {
                text,
                suppress,
                selected,
            } => {
                self.typed = text;
                self.edited = true;
                self.suppress_completion = suppress;
                self.selected = selected;
            }
            BarEvent::Edited { text, caret } => {
                self.typed = text;
                self.edited = true;
                self.suppress_completion = true;
                self.selected = 0;
                self.pending_selection = Some(Selection::caret(caret));
            }
            BarEvent::CaretAccepted { text } => {
                self.typed = text;
                self.suppress_completion = true;
                self.selected = 0;
            }
            BarEvent::TabAccepted { text } => {
                self.pending_selection = Some(Selection::caret(text.len()));
                self.typed = text;
                self.suppress_completion = true;
            }
            BarEvent::Calculated { text } => {
                self.pending_selection = Some(Selection {
                    start: 0,
                    end: text.len(),
                });
                self.typed = text;
                self.suppress_completion = true;
                self.selected = 0;
            }
            BarEvent::CompletionDropped => self.suppress_completion = true,
            BarEvent::EnteredScope { scope, from } => {
                self.scope = Some(scope);
                self.scope_from = from;
                self.typed.clear();
                self.edited = true;
                self.selected = 0;
                self.suppress_completion = true;
            }
            BarEvent::LeftScope { restore } => {
                self.scope = None;
                self.selected = 0;
                self.suppress_completion = true;
                if let Some(text) = restore {
                    self.edited = true;
                    self.pending_selection = Some(Selection::caret(text.len()));
                    self.typed = text;
                }
            }
            BarEvent::Reset => {
                self.typed.clear();
                self.edited = false;
                self.scope = None;
                self.selected = 0;
                self.suppress_completion = true;
            }
            BarEvent::Selected { index } => self.selected = index,
            BarEvent::Select { selection } => self.pending_selection = Some(selection),
            BarEvent::SelectionApplied => self.pending_selection = None,
        }
    }
}

/// `CARET_WITH_KEY_MS` (`barText.ts:82`): a caret move this soon before an edit came with the key of the edit.
pub const CARET_WITH_KEY_MS: u64 = 100;

/// `selectionTracker` (`barText.ts:84-107`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectionTracker {
    pub current: Selection,
    pub before: Selection,
    moved_at: u64,
}

impl SelectionTracker {
    pub fn new(initial: Selection) -> SelectionTracker {
        SelectionTracker {
            current: initial,
            before: initial,
            moved_at: 0,
        }
    }

    /// `note`: a move keeps the selection from before it.
    pub fn note(&mut self, next: Selection, now_ms: u64) {
        if self.current != next {
            self.before = self.current;
            self.moved_at = now_ms;
        }
        self.current = next;
    }

    pub fn collapse(&mut self) {
        self.current = Selection::default();
    }

    /// `beforeEdit`: the selection before the last move when the move came with the key, else the current one.
    pub fn before_edit(&self, now_ms: u64) -> Selection {
        if now_ms.saturating_sub(self.moved_at) < CARET_WITH_KEY_MS {
            self.before
        } else {
            self.current
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_core::search::site_search::ScopeKind;

    fn scope() -> SearchScope {
        SearchScope {
            kind: ScopeKind::Site,
            name: "YouTube".into(),
            host: "youtube.com".into(),
            url: "https://youtube.com/results?q=%s".into(),
            engine_id: None,
            provider_id: None,
        }
    }

    #[test]
    fn typing_scope_and_reset_follow_the_reducer() {
        let mut bar = BarText::initial(None, "");
        bar.reduce(BarEvent::Typed {
            text: "yo".into(),
            suppress: false,
            selected: 0,
        });
        assert!(bar.edited && !bar.suppress_completion);
        bar.reduce(BarEvent::EnteredScope {
            scope: scope(),
            from: "youtube".into(),
        });
        assert_eq!(
            (bar.typed.as_str(), bar.scope_from.as_str()),
            ("", "youtube")
        );
        bar.reduce(BarEvent::LeftScope {
            restore: Some("youtube".into()),
        });
        assert_eq!(bar.scope, None);
        assert_eq!(bar.typed, "youtube");
        assert_eq!(bar.pending_selection, Some(Selection::caret(7)));
        bar.reduce(BarEvent::Selected { index: 2 });
        bar.reduce(BarEvent::Reset);
        assert_eq!(
            (bar.typed.as_str(), bar.edited, bar.selected),
            ("", false, 0)
        );
    }

    #[test]
    fn the_initial_bar_selects_the_initial_text_or_restores_the_snapshot() {
        let bar = BarText::initial(None, "ria.dev");
        assert_eq!(bar.pending_selection, Some(Selection { start: 0, end: 7 }));
        let saved = BarSnapshot {
            typed: "git".into(),
            edited: true,
            selection: Selection::caret(2),
            selected: 1,
            scope: Some(scope()),
            scope_from: "yt".into(),
        };
        let bar = BarText::initial(Some(&saved), "ignored");
        assert_eq!(bar.typed, "git");
        assert_eq!(bar.selected, 1);
        assert_eq!(bar.pending_selection, Some(Selection::caret(2)));
        assert_eq!(bar.scope, Some(scope()));
    }

    #[test]
    fn the_tracker_keeps_the_caret_from_before_a_move_for_100_ms() {
        let mut t = SelectionTracker::new(Selection::caret(3));
        t.note(Selection::caret(4), 1_000);
        assert_eq!(t.before_edit(1_050), Selection::caret(3));
        assert_eq!(t.before_edit(1_100), Selection::caret(4));
        t.collapse();
        assert_eq!(t.current, Selection::caret(0));
    }
}
