// Ported from ardia apps/browser/src/state/tabs/unread.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placeholder for the unread store (`state/tabs/unread.ts`): what unread signal each tab shows.
//!
//! Ardia derives it per tab from page badges, favicons and titles (`useTabUnread`). The UI goes first in Ria, so this
//! gives each tab a fixed demo value until the tab store replaces it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ria_state::shared::unread::{Unread, unread_count};

/// What the badges read from the store.
pub trait UnreadSource {
    /// `useTabUnread(tabId)`.
    fn unread(&self, tab_id: &str) -> Option<Unread>;
    /// `useTheme().dark`.
    fn dark(&self) -> bool;
}

/// A map from tab id to its unread value; a tab with no entry has none.
pub struct PlaceholderUnread {
    dark: bool,
    tabs: RefCell<HashMap<String, Unread>>,
}

impl PlaceholderUnread {
    /// Tab `"0"` shows a count of `12`, tab `"1"` shows a dot, tab `"2"` shows `99+`.
    pub fn demo() -> Rc<Self> {
        Self::themed(true)
    }

    /// The demo tabs for the dark or the light theme.
    pub fn themed(dark: bool) -> Rc<Self> {
        let s = PlaceholderUnread {
            dark,
            tabs: RefCell::new(HashMap::new()),
        };
        s.set("0", unread_count(12.0, false));
        s.set("1", Some(Unread::Dot));
        s.set("2", unread_count(120.0, true));
        Rc::new(s)
    }

    /// Sets or clears the unread value of a tab.
    pub fn set(&self, tab_id: &str, unread: Option<Unread>) {
        let mut tabs = self.tabs.borrow_mut();
        match unread {
            Some(u) => tabs.insert(tab_id.to_owned(), u),
            None => tabs.remove(tab_id),
        };
    }
}

impl UnreadSource for PlaceholderUnread {
    fn unread(&self, tab_id: &str) -> Option<Unread> {
        self.tabs.borrow().get(tab_id).cloned()
    }

    fn dark(&self) -> bool {
        self.dark
    }
}
