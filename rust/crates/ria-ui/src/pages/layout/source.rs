// Ported from ardia apps/browser/src/components/pages/InternalPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the internal pages: what `InternalPage.tsx` reads from `state/pages`,
//! `state/browser` and `state/bookmarks`, and the three tab writes it makes (`state/tabs`).
//!
//! Ria has no browser store yet, so [`PlaceholderInternalPages`] holds one window with a History tab. A screen
//! reads the source through [`internal_page_source`], never through the placeholder type; a store calls
//! [`set_internal_page_source`] once when it starts.
//!
//! The day headings and visit times of `PageLayout.tsx` read the local clock through [`LocalClock`], so a test and
//! the proof fixture give a fixed time and offset.

use std::cell::RefCell;
use std::rc::Rc;

/// The tab fields that `InternalPage` writes (`updateTab(tabId, { url, title, favicon: null })`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabPatch {
    pub url: String,
    pub title: String,
    /// Always `None` for an internal page: it shows no page favicon.
    pub favicon: Option<String>,
}

/// The live fields that `InternalPage` writes (`updateLive(tabId, { isLoading, canGoBack, canGoForward })`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LivePatch {
    pub is_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

/// What an internal page reads and writes. `state/pages`, `state/browser` and `state/bookmarks` replace
/// [`PlaceholderInternalPages`] later; the pages keep their call sites.
pub trait InternalPageSource {
    /// The window of the tab. Later: `state/browser` (`s.tabs[tabId].windowId`).
    fn window_id(&self, tab_id: &str) -> String;
    /// `tabDestination(t)` (`state/pages/urls.ts:34`): the URL the tab navigates to, else its URL.
    fn tab_destination(&self, tab_id: &str) -> String;
    /// The URL and the title the tab shows now (`currentTab(tabId)`), or `None` for a closed tab.
    fn current_tab(&self, tab_id: &str) -> Option<(String, String)>;
    /// The profile of the engine of the tab (`t.profileId`).
    fn profile_id(&self, tab_id: &str) -> String;
    /// `useTabBookmarkProfileId(tabId)` (`state/bookmarks/hooks.ts:34`): the profile whose bookmarks the window
    /// shows. It can differ from [`Self::profile_id`].
    fn bookmark_profile_id(&self, tab_id: &str) -> String;
    /// `updateTab(tabId, patch)` (`state/tabs/actions`).
    fn update_tab(&self, tab_id: &str, patch: TabPatch);
    /// `updateLive(tabId, patch)` (`state/tabs/actions`).
    fn update_live(&self, tab_id: &str, patch: LivePatch);
    /// `setPageProgress(tabId, progress)` (`state/tabs/pageProgress`).
    fn set_page_progress(&self, tab_id: &str, progress: f32);
}

/// The local clock of the day headings and visit times: `Date.now()` and the local offset of `new Date(ms)`.
pub trait LocalClock {
    /// Unix milliseconds now.
    fn now_ms(&self) -> i64;
    /// The offset of local time from UTC at the instant `utc_ms`, in milliseconds (east of UTC is positive).
    fn offset_ms(&self, utc_ms: i64) -> i64;
}

/// A clock with a fixed time and a fixed offset: the placeholder, a test or the proof fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedClock {
    pub now_ms: i64,
    pub offset_ms: i64,
}

impl LocalClock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.now_ms
    }

    // shortcut: one offset for every instant, so a day across a daylight-saving change is off by an hour; read the
    // zone of the system (libc `localtime_r`) when the history store lands.
    fn offset_ms(&self, _utc_ms: i64) -> i64 {
        self.offset_ms
    }
}

/// The tab of the placeholder: one History tab, in its own window, with a bookmark profile that is not its engine
/// profile.
pub const PLACEHOLDER_TAB: &str = "tab-history";

/// The writes the placeholder received, newest last, so a test or the fixture can read them back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Writes {
    pub tabs: Vec<(String, TabPatch)>,
    pub live: Vec<(String, LivePatch)>,
    pub progress: Vec<(String, f32)>,
}

/// The placeholder source: one window `window-1` with the tab [`PLACEHOLDER_TAB`] at `ardia://history`, still
/// titled as the web page it was, profile `default`, and bookmarks of profile `work`.
#[derive(Debug)]
pub struct PlaceholderInternalPages {
    pub destination: String,
    pub tab: RefCell<(String, String)>,
    pub writes: RefCell<Writes>,
}

impl Default for PlaceholderInternalPages {
    fn default() -> Self {
        PlaceholderInternalPages {
            destination: "ardia://history".into(),
            tab: RefCell::new(("ardia://history".into(), "Loading…".into())),
            writes: RefCell::default(),
        }
    }
}

impl InternalPageSource for PlaceholderInternalPages {
    fn window_id(&self, _tab_id: &str) -> String {
        "window-1".into()
    }

    fn tab_destination(&self, tab_id: &str) -> String {
        if tab_id == PLACEHOLDER_TAB {
            self.destination.clone()
        } else {
            String::new()
        }
    }

    fn current_tab(&self, tab_id: &str) -> Option<(String, String)> {
        (tab_id == PLACEHOLDER_TAB).then(|| self.tab.borrow().clone())
    }

    fn profile_id(&self, _tab_id: &str) -> String {
        "default".into()
    }

    fn bookmark_profile_id(&self, _tab_id: &str) -> String {
        "work".into()
    }

    fn update_tab(&self, tab_id: &str, patch: TabPatch) {
        if tab_id == PLACEHOLDER_TAB {
            *self.tab.borrow_mut() = (patch.url.clone(), patch.title.clone());
        }
        self.writes.borrow_mut().tabs.push((tab_id.into(), patch));
    }

    fn update_live(&self, tab_id: &str, patch: LivePatch) {
        self.writes.borrow_mut().live.push((tab_id.into(), patch));
    }

    fn set_page_progress(&self, tab_id: &str, progress: f32) {
        self.writes
            .borrow_mut()
            .progress
            .push((tab_id.into(), progress));
    }
}

/// The placeholder clock: 2026-11-29 15:04 UTC with no offset, so "Today" is Sunday, November 29, 2026.
pub const PLACEHOLDER_CLOCK: FixedClock = FixedClock {
    now_ms: 1_795_964_640_000,
    offset_ms: 0,
};

thread_local! {
    static SOURCE: RefCell<Rc<dyn InternalPageSource>> =
        RefCell::new(Rc::new(PlaceholderInternalPages::default()));
    static CLOCK: RefCell<Rc<dyn LocalClock>> = RefCell::new(Rc::new(PLACEHOLDER_CLOCK));
}

/// The internal page source of this thread.
pub fn internal_page_source() -> Rc<dyn InternalPageSource> {
    SOURCE.with(|s| Rc::clone(&s.borrow()))
}

/// Replace the internal page source of this thread.
pub fn set_internal_page_source(source: Rc<dyn InternalPageSource>) {
    SOURCE.with(|s| *s.borrow_mut() = source);
}

/// The local clock of this thread.
pub fn local_clock() -> Rc<dyn LocalClock> {
    CLOCK.with(|c| Rc::clone(&c.borrow()))
}

/// Replace the local clock of this thread.
pub fn set_local_clock(clock: Rc<dyn LocalClock>) {
    CLOCK.with(|c| *c.borrow_mut() = clock);
}
