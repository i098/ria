// Ported from ardia apps/browser/src/components/sidebar/SearchTabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The section and ranking rules of Search Tabs (`SearchTabs.tsx:45-69`): which rows show for a query, in which
//! order, and how the arrow keys move the selection through them.

use ria_core::fuzzy::fuzzy_score;
use ria_core::omnibox::omnibox::host_of;

use super::placeholder::Row;

/// The height of one result row (`ROW`, `SearchTabs.tsx:18`).
pub const ROW: f32 = 36.0;
/// The rows that show before the list scrolls (`MAX_ROWS`, `SearchTabs.tsx:19`).
pub const MAX_ROWS: usize = 10;
/// The most recently closed rows that show (`SearchTabs.tsx:48`, `:55`).
pub const CLOSED_CAP: usize = 8;
/// The weight of a host match and of a URL match against a title match (`SearchTabs.tsx:51`).
pub const HOST_WEIGHT: f64 = 0.9;
pub const URL_WEIGHT: f64 = 0.6;

/// One titled group of result rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

/// The two sections for `query` (`SearchTabs.tsx:45-56`). With no query: every open tab and the first 8 closed
/// tabs. With a query: both ranked, the closed ones cut to 8 after the ranking.
pub fn sections(query: &str, open: Vec<Row>, closed: Vec<Row>) -> [Section; 2] {
    let q = query.trim();
    let (open, mut closed) = if q.is_empty() {
        (open, closed)
    } else {
        (rank_rows(q, open), rank_rows(q, closed))
    };
    closed.truncate(CLOSED_CAP);
    [
        Section {
            title: "Open Tabs",
            rows: open,
        },
        Section {
            title: "Recently Closed",
            rows: closed,
        },
    ]
}

/// The score of one row: the best of its title, its host × 0.9 and its URL × 0.6 (`SearchTabs.tsx:51`).
pub fn score(query: &str, row: &Row) -> f64 {
    let title = fuzzy_score(query, &row.title) as f64;
    let host = fuzzy_score(query, &host_of(&row.url)) as f64 * HOST_WEIGHT;
    let url = fuzzy_score(query, &row.url) as f64 * URL_WEIGHT;
    title.max(host).max(url)
}

/// The rows that match `query`, best first; rows that score 0 or less drop (`SearchTabs.tsx:49-54`). The sort is
/// stable, as `Array.prototype.sort` is, so equal scores keep the source order.
pub fn rank_rows(query: &str, rows: Vec<Row>) -> Vec<Row> {
    let mut scored: Vec<(f64, Row)> = rows
        .into_iter()
        .map(|row| (score(query, &row), row))
        .filter(|(score, _)| *score > 0.0)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().map(|(_, row)| row).collect()
}

/// The selection after an arrow key: `delta` rows on, clamped to the rows (`SearchTabs.tsx:66`). With no rows the
/// selection stays 0.
pub fn move_selection(selected: usize, delta: isize, len: usize) -> usize {
    let last = len.saturating_sub(1) as isize;
    (selected as isize + delta).clamp(0, last) as usize
}

/// The scroll offset that keeps row `selected` in view (`SearchTabs.tsx:68`).
pub fn scroll_for(selected: usize) -> f32 {
    (selected as f32 - MAX_ROWS as f32 + 2.0).max(0.0) * ROW
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sidebar::search_tabs::placeholder::{RowKind, placeholder_search_rows};

    fn row(kind: RowKind, id: &str, title: &str, url: &str) -> Row {
        Row {
            kind,
            id: id.into(),
            title: title.into(),
            url: url.into(),
            ..Row::default()
        }
    }

    #[test]
    fn host_and_url_matches_weigh_less_than_a_title_match() {
        let by_title = row(RowKind::Tab, "t", "Rust", "https://example.com/");
        let by_host = row(RowKind::Tab, "h", "Home", "https://rust.org/");
        let by_url = row(RowKind::Tab, "u", "Home", "https://example.com/rust");
        let title = fuzzy_score("rust", "Rust") as f64;
        assert_eq!(score("rust", &by_title), title);
        assert_eq!(
            score("rust", &by_host),
            fuzzy_score("rust", "rust.org") as f64 * 0.9
        );
        assert_eq!(
            score("rust", &by_url),
            fuzzy_score("rust", "https://example.com/rust") as f64 * 0.6
        );
        let ranked = rank_rows("rust", vec![by_url, by_host, by_title]);
        let ids: Vec<&str> = ranked.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["t", "h", "u"]);
    }

    #[test]
    fn rows_that_score_zero_drop() {
        let rows = vec![row(RowKind::Tab, "a", "Alpha", "https://alpha.dev/")];
        assert!(rank_rows("zzzz", rows).is_empty());
    }

    #[test]
    fn closed_rows_cap_at_8_with_and_without_a_query() {
        let closed: Vec<Row> = (0..12)
            .map(|i| {
                row(
                    RowKind::Closed,
                    &i.to_string(),
                    &format!("Docs {i}"),
                    "https://docs.rs/",
                )
            })
            .collect();
        let open: Vec<Row> = (0..12)
            .map(|i| row(RowKind::Tab, &i.to_string(), "Docs", "https://docs.rs/"))
            .collect();
        for query in ["", "  ", "docs"] {
            let [open_section, closed_section] = sections(query, open.clone(), closed.clone());
            assert_eq!(open_section.rows.len(), 12, "open tabs are not capped");
            assert_eq!(closed_section.rows.len(), CLOSED_CAP, "{query:?}");
        }
    }

    #[test]
    fn the_placeholder_rows_rank_by_query() {
        let (open, closed) = placeholder_search_rows();
        let [open_section, closed_section] = sections("github", open, closed);
        assert!(!open_section.rows.is_empty());
        assert!(
            open_section.rows[0].url.contains("github.com")
                || open_section.rows[0].title.to_lowercase().contains("github")
        );
        assert!(closed_section.rows.len() <= CLOSED_CAP);
    }

    #[test]
    fn arrow_keys_clamp_at_both_ends() {
        assert_eq!(move_selection(0, -1, 5), 0);
        assert_eq!(move_selection(4, 1, 5), 4);
        assert_eq!(move_selection(2, 1, 5), 3);
        assert_eq!(move_selection(0, 1, 0), 0, "no rows");
        assert_eq!(scroll_for(3), 0.0);
        assert_eq!(scroll_for(12), 4.0 * ROW);
    }
}
