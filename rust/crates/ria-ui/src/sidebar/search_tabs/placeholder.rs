// Ported from ardia apps/browser/src/state/sidebar/searchTabs.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What Search Tabs reads from stores that Ria does not have yet.
//!
//! - [`TabSearchSource`] stands in for `state/sidebar/searchTabs` (`searchCandidates`), `state/tabs/hooks`,
//!   `state/sidebar/hooks`, `switchToTab` (state/browser/actions) and `restoreClosed` (state/windows/actions).
//! - [`PlaceholderTabs`] keeps the rows of [`placeholder_search_rows`] in memory, so a choice changes what the
//!   next open of the panel shows.
//! - [`placeholder_window_width`] stands in for the `windowWidth` prop of `Overlays.tsx` until the panel has
//!   measured the overlay layer.

use std::cell::RefCell;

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

/// The data and the actions of Search Tabs. A store replaces [`PlaceholderTabs`] with its own implementation.
pub trait TabSearchSource {
    /// The open tabs of the window's profile, the last used first (`searchTabs.ts:18-30`).
    fn open_rows(&self, window: &str) -> Vec<Row>;
    /// The closed tabs and groups of the profile, the last closed first (`searchTabs.ts:31-48`).
    fn closed_rows(&self, window: &str) -> Vec<Row>;
    /// The active tab of the window.
    fn active_tab(&self, window: &str) -> Option<String>;
    /// `switchToTab` (state/browser/actions).
    fn switch_to(&mut self, id: &str);
    /// `restoreClosed` (state/windows/actions): reopen a closed tab or group in the window.
    fn restore_closed(&mut self, id: &str, window: &str);
}

/// The placeholder window of Search Tabs.
pub const PLACEHOLDER_WINDOW: &str = "w1";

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

thread_local! {
    static TABS: RefCell<PlaceholderTabs> = RefCell::new(PlaceholderTabs::default());
}

/// Run `body` on the placeholder source of the UI thread.
// shortcut: one in-memory store per UI thread, replace with the tabs store when state/sidebar/searchTabs lands.
pub fn with_source<R>(body: impl FnOnce(&mut dyn TabSearchSource) -> R) -> R {
    TABS.with(|tabs| body(&mut *tabs.borrow_mut()))
}

/// The in-memory store of the placeholder rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceholderTabs {
    open: Vec<Row>,
    closed: Vec<Row>,
}

impl Default for PlaceholderTabs {
    fn default() -> Self {
        let (open, closed) = placeholder_search_rows();
        PlaceholderTabs { open, closed }
    }
}

impl TabSearchSource for PlaceholderTabs {
    fn open_rows(&self, _window: &str) -> Vec<Row> {
        self.open.clone()
    }

    fn closed_rows(&self, _window: &str) -> Vec<Row> {
        self.closed.clone()
    }

    fn active_tab(&self, _window: &str) -> Option<String> {
        self.open
            .iter()
            .find(|row| row.current && row.location.is_none())
            .map(|row| row.id.clone())
    }

    /// The chosen tab becomes the current one and moves to the front, as the last used tab.
    fn switch_to(&mut self, id: &str) {
        let Some(at) = self.open.iter().position(|row| row.id == id) else {
            return;
        };
        for row in &mut self.open {
            row.current = false;
        }
        let mut row = self.open.remove(at);
        row.current = true;
        row.location = None;
        self.open.insert(0, row);
    }

    /// The closed row reopens as the current tab of the window.
    fn restore_closed(&mut self, id: &str, _window: &str) {
        let Some(at) = self.closed.iter().position(|row| row.id == id) else {
            return;
        };
        let closed = self.closed.remove(at);
        let row = Row {
            kind: RowKind::Tab,
            id: format!("restored-{}", closed.id),
            detail: String::new(),
            group: None,
            ..closed
        };
        let id = row.id.clone();
        self.open.push(row);
        self.switch_to(&id);
    }
}
