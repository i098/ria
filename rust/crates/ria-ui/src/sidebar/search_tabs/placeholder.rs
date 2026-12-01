// Ported from ardia apps/browser/src/state/sidebar/searchTabs.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The row type of Search Tabs, and what it reads from stores that Ria does not have yet.
//!
//! - The open rows come from `Providers::tabs` (`panel::open_rows`), the closed rows from `Tabs::closed`.
//! - [`placeholder_search_rows`] holds sample open and closed rows for the ranking tests.
//! - [`placeholder_window_width`] stands in for the `windowWidth` prop of `Overlays.tsx` until the panel has
//!   measured the overlay layer.

use crate::sidebar::kit::tokens::GroupColor;

/// The kind of a row: an open tab or a recently closed tab or group (`Row["kind"]`, `searchTabs.ts:7-9`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowKind {
    #[default]
    Tab,
    Closed,
}

/// The group of a closed group row; `color` is `None` for a group without a colour (`searchTabs.ts:42`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub color: Option<GroupColor>,
}

/// One candidate of Search Tabs (`Row`, `searchTabs.ts:7-9`). Ardia splits it into two shapes; here the fields of
/// the other kind stay empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub id: String,
    pub title: String,
    pub url: String,
    pub favicon: Option<String>,
    pub icon: Option<String>,
    /// `where`: `Window N` for an open tab of another window, `None` for one of this window.
    pub location: Option<String>,
    /// The active tab of its window.
    pub current: bool,
    /// A closed group, with its colour.
    pub group: Option<Group>,
    /// The detail of a closed row: empty for a tab, `Group · N tabs` for a group.
    pub detail: String,
}

/// Placeholder rows: 6 open tabs with long titles and URLs (one current, one in another window), and 3 recently
/// closed rows, one of them a group.
pub fn placeholder_search_rows() -> (Vec<Row>, Vec<Row>) {
    let tab = |id: &str, title: &str, url: &str| Row {
        kind: RowKind::Tab,
        id: id.into(),
        title: title.into(),
        url: url.into(),
        ..Row::default()
    };
    let mut open = vec![
        tab(
            "t1",
            "Ria: the Rust and Rune copy of the Ardia browser, issue tracker and milestone board",
            "https://github.com/i098/ria/milestone/1?closed=0&sort=updated&direction=desc",
        ),
        tab(
            "t2",
            "Rune: a retained-mode UI framework for Rust with layout, text and motion",
            "https://github.com/anomalyco/rune/blob/main/README.md",
        ),
        tab(
            "t3",
            "std::iter::Iterator - Rust standard library documentation for the Iterator trait",
            "https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.sort_by",
        ),
        tab(
            "t4",
            "Fuzzy string matching: subsequence scoring and word-prefix ranking explained",
            "https://en.wikipedia.org/wiki/Approximate_string_matching",
        ),
        tab(
            "t5",
            "Hacker News: the front page for the most discussed links of the day",
            "https://news.ycombinator.com/news?p=2",
        ),
        tab(
            "t6",
            "Apple Human Interface Guidelines: search fields, sheets and popovers on macOS",
            "https://developer.apple.com/design/human-interface-guidelines/search-fields",
        ),
    ];
    open[0].current = true;
    open[4].location = Some("Window 2".into());
    let closed = vec![
        Row {
            kind: RowKind::Closed,
            id: "c1".into(),
            title: "Reading list".into(),
            url: "https://www.nytimes.com/section/technology".into(),
            group: Some(Group {
                color: Some(GroupColor::Blue),
            }),
            detail: "Group · 3 tabs".into(),
            ..Row::default()
        },
        Row {
            kind: RowKind::Closed,
            id: "c2".into(),
            title: "crates.io: Rust package registry, search results for fuzzy matcher".into(),
            url: "https://crates.io/search?q=fuzzy%20matcher&sort=downloads".into(),
            ..Row::default()
        },
        Row {
            kind: RowKind::Closed,
            id: "c3".into(),
            title: "The Rust Programming Language: chapter 8, common collections".into(),
            url: "https://doc.rust-lang.org/book/ch08-00-common-collections.html".into(),
            ..Row::default()
        },
    ];
    (open, closed)
}

/// The width of the browser window. [`NARROW_WINDOW_WIDTH`] is the case that hits the 24 px margin.
pub fn placeholder_window_width() -> f32 {
    WINDOW_WIDTH
}

pub const WINDOW_WIDTH: f32 = 1200.0;
pub const NARROW_WINDOW_WIDTH: f32 = 420.0;
