// Ported from ardia apps/browser/src/state/browser/hooks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the Downloads page: what `DownloadsPage.tsx` reads from `state/browser`
//! (`useTab(tabId).windowId`) and writes to `state/bookmarks` (`openUrl`).
//!
//! Changes from Ardia:
//! - The downloads and their actions are not here: the page reads the fixture of the downloads popover
//!   ([`crate::downloads::source`]), so the popover and the page show one list.
//! - Ria has no browser store yet, so [`PlaceholderDownloadsPage`] puts the page's tab in the fixture window and
//!   records each URL it is asked to open. A screen reads it through [`with_source`]; a store calls
//!   [`set_source`] once when it starts.

use std::cell::RefCell;

use ria_state::bookmarks::OpenMode;

use crate::downloads::source::WINDOW;

/// The placeholder Downloads tab.
// shortcut: one Downloads tab per window; take the tab id from the shell when it draws a page per tab.
pub const PLACEHOLDER_TAB: &str = "tab-downloads";

/// What the Downloads page reads and writes besides the downloads. The browser store replaces
/// [`PlaceholderDownloadsPage`] later; the page keeps its call sites.
pub trait DownloadsPageSource {
    /// `useTab(tabId, (t) => t?.windowId ?? "")` (`DownloadsPage.tsx:21`).
    fn window_id(&self, tab_id: &str) -> String;
    /// `openUrl(url, windowId, mode)` (`state/bookmarks/actions.ts`).
    fn open_url(&mut self, url: &str, window_id: &str, mode: OpenMode);
}

/// The placeholder: every tab is in the fixture window, and an opened URL is recorded.
#[derive(Default)]
pub struct PlaceholderDownloadsPage {
    pub opened: Vec<(String, String, OpenMode)>,
}

impl DownloadsPageSource for PlaceholderDownloadsPage {
    fn window_id(&self, _tab_id: &str) -> String {
        WINDOW.to_owned()
    }

    fn open_url(&mut self, url: &str, window_id: &str, mode: OpenMode) {
        self.opened
            .push((url.to_owned(), window_id.to_owned(), mode));
    }
}

thread_local! {
    static SOURCE: RefCell<Box<dyn DownloadsPageSource>> =
        RefCell::new(Box::new(PlaceholderDownloadsPage::default()));
}

/// Run `body` on the Downloads page source of this thread. `body` must not call `with_source` again.
pub fn with_source<R>(body: impl FnOnce(&mut dyn DownloadsPageSource) -> R) -> R {
    SOURCE.with(|source| body(&mut **source.borrow_mut()))
}

/// Replace the Downloads page source of this thread.
pub fn set_source(source: Box<dyn DownloadsPageSource>) {
    SOURCE.with(|s| *s.borrow_mut() = source);
}
