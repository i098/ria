// Ported from ardia apps/browser/src/components/pages/historyLayout.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `layoutHistory` (`historyLayout.ts:18-45`): the visits that match the query, grouped by local day, with the
//! offset of each day header and row. The row selection of the page (`state/history/historySelection.ts`) is
//! ported here too, beside its only reader's layout.
//!
//! Changes from Ardia:
//! - `assignSlots`, `rowAt` and `historyScroll` (`historyLayout.ts:5,47-78`) are not here: the list is a Rune
//!   virtual list keyed by URL, which mounts only the rows near the viewport and keeps a row's identity while it
//!   scrolls.
//! - The search text of a visit is built on each layout; Ardia caches it in a `WeakMap` per entry object.
//! - A selection keeps its URLs in a `BTreeSet`, so a removal lists them in URL order, not in selection order.

use std::collections::BTreeSet;

use ria_state::browser::HistoryEntry;

use crate::pages::layout::tokens;
use crate::pages::layout::{LocalClock, day_label, day_start, query_words, search_text};

// Through `tokens`: sentrux resolves a `tokens::history_row` import to `history_row.rs` and reports a cycle.
const HEADER: f32 = tokens::history_row::HEADER;
const HEIGHT: f32 = tokens::history_row::HEIGHT;

/// One day of the list: its heading and the offset of the heading.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub label: String,
    pub offset: f32,
}

/// One visit of the list: its day, whether it opens or closes the day's group, and its offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub entry: HistoryEntry,
    pub day: usize,
    pub first: bool,
    pub last: bool,
    pub offset: f32,
}

/// The laid-out list: its days, its rows and its height.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub days: Vec<Day>,
    pub rows: Vec<Row>,
    pub height: f32,
}

impl Layout {
    /// The URLs of the rows, in list order.
    pub fn urls(&self) -> Vec<String> {
        self.rows.iter().map(|r| r.entry.url.clone()).collect()
    }
}

/// `layoutHistory` (`historyLayout.ts:18-45`): `history` is the latest first.
pub fn layout_history(history: &[HistoryEntry], query: &str, clock: &dyn LocalClock) -> Layout {
    let words = query_words(query);
    let mut out = Layout::default();
    let mut offset = 0.0;
    let (mut from, mut to) = (i64::MAX, i64::MIN);
    for entry in history {
        if !words.is_empty() {
            let text = search_text(&[&entry.title, &entry.url]);
            if !words.iter().all(|w| text.contains(w.as_str())) {
                continue;
            }
        }
        let at = entry.last_visit.0 as i64;
        let first = at < from || at >= to;
        if first {
            from = day_start(at, clock);
            // A day and a half on is always in the next local day, whatever daylight saving does.
            to = day_start(from + 36 * 3_600_000, clock);
            if let Some(last) = out.rows.last_mut() {
                last.last = true;
            }
            out.days.push(Day {
                label: day_label(from, clock),
                offset,
            });
            offset += HEADER;
        }
        out.rows.push(Row {
            entry: entry.clone(),
            day: out.days.len() - 1,
            first,
            last: false,
            offset,
        });
        offset += HEIGHT;
    }
    if let Some(last) = out.rows.last_mut() {
        last.last = true;
    }
    out.height = offset;
    out
}

/// `RowSelection` (`historySelection.ts:1`): the selected URLs, the anchor of a Shift range and the keyboard
/// cursor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowSelection {
    pub selected: BTreeSet<String>,
    pub anchor: Option<String>,
    pub cursor: Option<String>,
}

fn index_of(urls: &[String], url: &str) -> Option<usize> {
    urls.iter().position(|u| u == url)
}

/// `rangeOf` (`historySelection.ts:5-7`).
fn range_of(urls: &[String], from: usize, to: usize) -> &[String] {
    &urls[from.min(to)..=from.max(to)]
}

/// `movedRange` (`historySelection.ts:9-16`): `anchor` is in `urls`.
fn moved_range(urls: &[String], s: &RowSelection, anchor: &str, to: usize) -> RowSelection {
    let from = index_of(urls, anchor).unwrap_or(to);
    let end = s
        .cursor
        .as_deref()
        .and_then(|c| index_of(urls, c))
        .unwrap_or(from);
    let mut selected = s.selected.clone();
    for url in range_of(urls, from, end) {
        selected.remove(url);
    }
    selected.extend(range_of(urls, from, to).iter().cloned());
    RowSelection {
        selected,
        anchor: Some(anchor.to_owned()),
        cursor: Some(urls[to].clone()),
    }
}

/// `toggledRow` (`historySelection.ts:18-25`): Shift extends from the anchor, else the row flips.
pub fn toggled_row(urls: &[String], s: &RowSelection, url: &str, shift: bool) -> RowSelection {
    if shift
        && let (Some(anchor), Some(to)) = (s.anchor.as_deref(), index_of(urls, url))
        && index_of(urls, anchor).is_some()
    {
        return moved_range(urls, s, anchor, to);
    }
    let mut selected = s.selected.clone();
    if !selected.remove(url) {
        selected.insert(url.to_owned());
    }
    RowSelection {
        selected,
        anchor: Some(url.to_owned()),
        cursor: Some(url.to_owned()),
    }
}

/// `movedCursor` (`historySelection.ts:27-34`): `step` is 1 or -1; `extend` grows the range from the anchor.
pub fn moved_cursor(urls: &[String], s: &RowSelection, step: i8, extend: bool) -> RowSelection {
    if urls.is_empty() {
        return s.clone();
    }
    let at = s.cursor.as_deref().and_then(|c| index_of(urls, c));
    let index = match at {
        None if step > 0 => 0,
        None => urls.len() - 1,
        Some(at) => at.saturating_add_signed(step as isize).min(urls.len() - 1),
    };
    let cursor = urls[index].clone();
    if !extend {
        return RowSelection {
            selected: s.selected.clone(),
            anchor: Some(cursor.clone()),
            cursor: Some(cursor),
        };
    }
    let anchor = match (&s.anchor, at) {
        (Some(a), _) if index_of(urls, a).is_some() => a.clone(),
        (_, Some(at)) => urls[at].clone(),
        _ => cursor,
    };
    if s.anchor.as_deref() == Some(anchor.as_str()) {
        return moved_range(urls, s, &anchor, index);
    }
    let from_anchor = RowSelection {
        cursor: Some(anchor.clone()),
        ..s.clone()
    };
    moved_range(urls, &from_anchor, &anchor, index)
}

/// `toggledCursor` (`historySelection.ts:36`).
pub fn toggled_cursor(urls: &[String], s: &RowSelection) -> RowSelection {
    match s.cursor.as_deref() {
        Some(cursor) if index_of(urls, cursor).is_some() => toggled_row(urls, s, cursor, false),
        _ => s.clone(),
    }
}

/// `allRows` (`historySelection.ts:38`).
pub fn all_rows(urls: &[String], s: &RowSelection) -> RowSelection {
    RowSelection {
        selected: urls.iter().cloned().collect(),
        ..s.clone()
    }
}

/// `shownRows` (`historySelection.ts:40-46`): drop the selected rows, cursor and anchor the list no longer shows.
pub fn shown_rows(urls: &[String], s: &RowSelection) -> RowSelection {
    let shown = |url: &String| urls.contains(url);
    RowSelection {
        selected: s.selected.iter().filter(|u| shown(u)).cloned().collect(),
        anchor: s.anchor.clone().filter(shown),
        cursor: s.cursor.clone().filter(shown),
    }
}

/// `withoutRows` (`historySelection.ts:48-52`).
pub fn without_rows(s: &RowSelection, urls: &[String]) -> RowSelection {
    RowSelection {
        selected: s
            .selected
            .iter()
            .filter(|u| !urls.contains(u))
            .cloned()
            .collect(),
        ..s.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::layout::FixedClock;
    use ria_state::kernel::Number;

    /// 2026-11-29 15:04 UTC, a Sunday.
    const NOW: i64 = 1_795_964_640_000;
    const CLOCK: FixedClock = FixedClock {
        now_ms: NOW,
        offset_ms: 0,
    };

    fn visit(title: &str, url: &str, minutes_ago: i64) -> HistoryEntry {
        HistoryEntry {
            url: url.into(),
            title: title.into(),
            last_visit: Number((NOW - minutes_ago * 60_000) as f64),
            ..HistoryEntry::default()
        }
    }

    fn history() -> Vec<HistoryEntry> {
        vec![
            visit("Rust", "https://rust-lang.org/", 10),
            visit("Docs", "https://docs.rs/", 20),
            visit("News", "https://news.example/", 24 * 60),
            visit("Old", "https://old.example/", 4 * 24 * 60),
        ]
    }

    #[test]
    fn groups_visits_by_local_day() {
        let layout = layout_history(&history(), "", &CLOCK);
        let labels: Vec<&str> = layout.days.iter().map(|d| d.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Today – Sunday, November 29, 2026",
                "Yesterday – Saturday, November 28, 2026",
                "Wednesday, November 25, 2026",
            ]
        );
        let flags: Vec<(usize, bool, bool)> = layout
            .rows
            .iter()
            .map(|r| (r.day, r.first, r.last))
            .collect();
        assert_eq!(
            flags,
            [
                (0, true, false),
                (0, false, true),
                (1, true, true),
                (2, true, true)
            ]
        );
        assert_eq!(layout.rows[1].offset, HEADER + HEIGHT);
        assert_eq!(layout.height, 3.0 * HEADER + 4.0 * HEIGHT);
    }

    #[test]
    fn every_query_word_must_match_the_title_or_url() {
        let layout = layout_history(&history(), "DOCS rs", &CLOCK);
        assert_eq!(layout.urls(), ["https://docs.rs/"]);
        assert!(
            layout_history(&history(), "docs news", &CLOCK)
                .rows
                .is_empty()
        );
    }

    fn urls() -> Vec<String> {
        ["a", "b", "c", "d"].map(String::from).to_vec()
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn shift_extends_from_the_anchor() {
        let s = toggled_row(&urls(), &RowSelection::default(), "b", false);
        let s = toggled_row(&urls(), &s, "d", true);
        assert_eq!(s.selected, set(&["b", "c", "d"]));
        let s = toggled_row(&urls(), &s, "c", true);
        assert_eq!(s.selected, set(&["b", "c"]));
        assert_eq!(s.anchor.as_deref(), Some("b"));
    }

    #[test]
    fn cursor_moves_and_extends() {
        let s = moved_cursor(&urls(), &RowSelection::default(), 1, false);
        assert_eq!(s.cursor.as_deref(), Some("a"));
        let s = moved_cursor(&urls(), &s, -1, false);
        assert_eq!(s.cursor.as_deref(), Some("a"));
        let s = moved_cursor(&urls(), &s, 1, true);
        let s = moved_cursor(&urls(), &s, 1, true);
        assert_eq!(s.selected, set(&["a", "b", "c"]));
        let s = toggled_cursor(&urls(), &s);
        assert_eq!(s.selected, set(&["a", "b"]));
        assert_eq!(all_rows(&urls(), &s).selected.len(), 4);
    }

    #[test]
    fn hidden_and_removed_rows_leave_the_selection() {
        let s = all_rows(
            &urls(),
            &moved_cursor(&urls(), &RowSelection::default(), 1, false),
        );
        let shown = shown_rows(&["b".to_string()], &s);
        assert_eq!(shown.selected, set(&["b"]));
        assert_eq!(shown.cursor, None);
        assert_eq!(
            without_rows(&s, &["a".into()]).selected,
            set(&["b", "c", "d"])
        );
    }
}
