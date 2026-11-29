// Ported from ardia apps/browser/src/state/history/hooks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the History page: what `HistoryPage.tsx` reads from `state/history`
//! (`useProfileHistory`, `useHistorySearchFocusRequest`), `state/browser` (the active tab of a window) and
//! `state/profiles` (`useClearDataRequest`), and what it writes back as a [`HistoryAction`].
//!
//! Changes from Ardia:
//! - Ria has no history store yet, so [`PlaceholderHistory`] holds dated visits around the placeholder clock of
//!   the internal pages. A screen reads it through [`with_source`]; a store calls [`set_source`] once when it
//!   starts.
//! - The placeholder starts with a search-focus request for the History tab, as `showHistory` (Command-Y) leaves
//!   one, so the page opens with its search focused.

use std::cell::RefCell;

use ria_state::bookmarks::OpenMode;
use ria_state::browser::HistoryEntry;
use ria_state::kernel::Number;

use crate::pages::layout::source::{PLACEHOLDER_CLOCK, PLACEHOLDER_TAB};

/// The window of the placeholder History tab (`PlaceholderInternalPages::window_id`).
const PLACEHOLDER_WINDOW: &str = "window-1";

/// What the History page reads. The history, browser and profile stores replace [`PlaceholderHistory`] later; the
/// page keeps its call sites.
pub trait HistorySource {
    /// `useProfileHistory(profileId)`: the visits of the profile, the latest first.
    fn visits(&self, profile_id: &str) -> Vec<HistoryEntry>;
    /// `w.activeTabIds[w.profileId]`: the active tab of the window.
    fn active_tab(&self, window_id: &str) -> Option<String>;
    /// `useHistorySearchFocusRequest`: the tab whose search must take the focus (`showHistory.ts:8`).
    fn search_focus_request(&self) -> Option<String>;
    /// `useClearDataRequest`: the window that asks for the clear-data dialog (`clearDataRequest.ts`).
    fn clear_data_request(&self) -> Option<String>;
    /// Run one write of the page.
    fn apply(&mut self, action: HistoryAction);
}

/// A write of the History page.
#[derive(Clone, Debug, PartialEq)]
pub enum HistoryAction {
    /// `openUrl` / `openLinks` (`bookmarks/actions.ts`): open `urls` from `window_id`. Open All in New Tabs sends
    /// `OpenMode::Background`.
    Open {
        urls: Vec<String>,
        window_id: String,
        mode: OpenMode,
    },
    /// `takeHistorySearchFocusRequest` (`showHistory.ts:10-13`).
    TakeSearchFocusRequest,
    /// `requestClearData(windowId)`; `None` takes the request (`clearDataRequest.ts`).
    RequestClearData(Option<String>),
    /// `removeHistory(profileId, urls)` (`history/actions.ts`), after the confirmation when it removes a selection.
    Remove {
        profile_id: String,
        urls: Vec<String>,
    },
}

/// The placeholder store: dated visits, the pending requests and every write it received, newest last.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderHistory {
    pub visits: Vec<HistoryEntry>,
    pub focus_request: Option<String>,
    pub clear_request: Option<String>,
    pub log: Vec<HistoryAction>,
}

/// The seeded visits: minutes before the placeholder clock, title and URL. The clock reads 15:04 on Sunday,
/// November 29, 2026, so the rows fall on Today, Yesterday and three earlier days.
const SEED: [(i64, &str, &str); 24] = [
    (3, "Ria · i098/ria", "https://github.com/i098/ria"),
    (
        11,
        "History page · Issue #266",
        "https://github.com/i098/ria/issues/266",
    ),
    (26, "rune - Rust", "https://docs.rs/rune/latest/rune/"),
    (48, "Hacker News", "https://news.ycombinator.com/"),
    (95, "Taffy layout", "https://github.com/DioxusLabs/taffy"),
    (160, "Settings", "ardia://settings"),
    (
        300,
        "Flexbox - Wikipedia",
        "https://en.wikipedia.org/wiki/Flexbox",
    ),
    (540, "", "https://example.com/untitled"),
    (
        930,
        "The Rust Programming Language",
        "https://doc.rust-lang.org/book/",
    ),
    (
        1010,
        "std::collections - Rust",
        "https://doc.rust-lang.org/std/collections/",
    ),
    (
        1130,
        "Weather in Lisbon",
        "https://www.example.org/weather/lisbon",
    ),
    (1290, "Rust Blog", "https://blog.rust-lang.org/"),
    (
        1500,
        "Apple Developer Documentation",
        "https://developer.apple.com/documentation/",
    ),
    (
        1720,
        "Hacker News · Ask HN",
        "https://news.ycombinator.com/ask",
    ),
    (
        2400,
        "accesskit - Rust",
        "https://docs.rs/accesskit/latest/accesskit/",
    ),
    (
        2550,
        "Wikipedia, the free encyclopedia",
        "https://en.wikipedia.org/wiki/Main_Page",
    ),
    (2890, "MDN Web Docs", "https://developer.mozilla.org/en-US/"),
    (
        3900,
        "Pull requests · i098/ria",
        "https://github.com/i098/ria/pulls",
    ),
    (4100, "Crates.io", "https://crates.io/"),
    (4260, "Rust Playground", "https://play.rust-lang.org/"),
    (
        5900,
        "Unicode Text Segmentation",
        "https://www.unicode.org/reports/tr29/",
    ),
    (
        6020,
        "SF Symbols",
        "https://developer.apple.com/sf-symbols/",
    ),
    (
        6200,
        "münchen.example - Startseite",
        "https://xn--mnchen-3ya.example/",
    ),
    (8400, "Old notes", "https://notes.example.net/2026/11/23"),
];

impl Default for PlaceholderHistory {
    fn default() -> Self {
        let visits = SEED
            .iter()
            .map(|&(minutes, title, url)| HistoryEntry {
                url: url.to_owned(),
                title: title.to_owned(),
                // A favicon reference for the GitHub rows; the others fall back to the site icon.
                favicon: url
                    .starts_with("https://github.com/")
                    .then(|| "https://github.com/favicon.ico".to_owned()),
                visits: Number(1.0),
                last_visit: Number((PLACEHOLDER_CLOCK.now_ms - minutes * 60_000) as f64),
                visit_times: None,
            })
            .collect();
        PlaceholderHistory {
            visits,
            focus_request: Some(PLACEHOLDER_TAB.to_owned()),
            clear_request: None,
            log: Vec::new(),
        }
    }
}

impl HistorySource for PlaceholderHistory {
    fn visits(&self, _profile_id: &str) -> Vec<HistoryEntry> {
        self.visits.clone()
    }

    fn active_tab(&self, window_id: &str) -> Option<String> {
        (window_id == PLACEHOLDER_WINDOW).then(|| PLACEHOLDER_TAB.to_owned())
    }

    fn search_focus_request(&self) -> Option<String> {
        self.focus_request.clone()
    }

    fn clear_data_request(&self) -> Option<String> {
        self.clear_request.clone()
    }

    fn apply(&mut self, action: HistoryAction) {
        match &action {
            HistoryAction::TakeSearchFocusRequest => self.focus_request = None,
            HistoryAction::RequestClearData(window) => self.clear_request = window.clone(),
            HistoryAction::Remove { urls, .. } => self.visits.retain(|v| !urls.contains(&v.url)),
            HistoryAction::Open { .. } => {}
        }
        self.log.push(action);
    }
}

thread_local! {
    static SOURCE: RefCell<Box<dyn HistorySource>> = RefCell::new(Box::new(PlaceholderHistory::default()));
}

/// Run `body` on the history source of this thread. `body` must not call `with_source` again.
pub fn with_source<R>(body: impl FnOnce(&mut dyn HistorySource) -> R) -> R {
    SOURCE.with(|source| body(&mut **source.borrow_mut()))
}

/// Replace the history source of this thread.
pub fn set_source(source: Box<dyn HistorySource>) {
    SOURCE.with(|s| *s.borrow_mut() = source);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_lists_the_latest_first_and_removes_rows() {
        let mut history = PlaceholderHistory::default();
        let times: Vec<f64> = history.visits.iter().map(|v| v.last_visit.0).collect();
        assert!(times.windows(2).all(|w| w[0] > w[1]));
        let url = history.visits[0].url.clone();
        history.apply(HistoryAction::Remove {
            profile_id: "default".into(),
            urls: vec![url.clone()],
        });
        assert!(history.visits.iter().all(|v| v.url != url));
        assert_eq!(history.log.len(), 1);
    }

    #[test]
    fn requests_are_taken() {
        let mut history = PlaceholderHistory::default();
        assert_eq!(
            history.search_focus_request().as_deref(),
            Some(PLACEHOLDER_TAB)
        );
        history.apply(HistoryAction::TakeSearchFocusRequest);
        assert_eq!(history.search_focus_request(), None);
        history.apply(HistoryAction::RequestClearData(Some(
            PLACEHOLDER_WINDOW.into(),
        )));
        assert_eq!(
            history.clear_data_request().as_deref(),
            Some(PLACEHOLDER_WINDOW)
        );
    }
}
