// Ported from ardia apps/browser/src/state/site/hiddenElements.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hidden elements family (issue #558): the content blocker's hiding rules behind the hidden-elements panel.
//!
//! Changes from Ardia:
//! - The provider keeps the last read of `getHiddenElements` and reads again on each blocker change, because the
//!   panel draws without waiting; Ardia awaits the read when the panel opens.
//! - The panel shows the rules of the window that opened last; a private window keys its own (`incognito1@`).

use std::cell::RefCell;
use std::rc::Rc;

use ria_host_mac::core::content_blocker;
use ria_host_mac::launch::app_data::AppData;
use ria_ui::provider::Providers;
use ria_ui::site::page_overlays::fixture::{HiddenStore, set_store};

/// Put the content blocker's rules behind the hidden-elements panel.
pub fn register(data: &AppData, _: &mut Providers) {
    let store = Rc::new(BlockerRules {
        data: data.clone(),
        filters: Rc::default(),
    });
    set_store(store.clone());
    let reader = store.clone();
    content_blocker::on_change(move |_, _| reader.read());
    store.read();
}

struct BlockerRules {
    data: AppData,
    filters: Rc<RefCell<Vec<String>>>,
}

impl BlockerRules {
    /// The profile name the blocker keys: `<id>` for `Profile <id>`, `""` for `Default`, the session id of a private
    /// window (`incognito1@`).
    fn profile(&self) -> String {
        match self.data.profile() {
            "Default" => String::new(),
            name => name.strip_prefix("Profile ").unwrap_or(name).to_owned(),
        }
    }

    fn read(&self) {
        let Some(blocker) = content_blocker::blocker() else {
            return;
        };
        let (filters, data) = (self.filters.clone(), self.data.clone());
        blocker.hidden_elements(
            &self.profile(),
            Box::new(move |result| match result {
                Ok(read) => {
                    *filters.borrow_mut() = read;
                    data.redraw();
                }
                Err(error) => eprintln!("[ria] could not read the hidden elements: {error}"),
            }),
        );
    }
}

impl HiddenStore for BlockerRules {
    fn filters(&self) -> Vec<String> {
        self.filters.borrow().clone()
    }

    fn restore(&self, filters: &[String]) {
        let Some(blocker) = content_blocker::blocker() else {
            return;
        };
        self.filters.borrow_mut().retain(|f| !filters.contains(f));
        blocker.restore_elements(
            filters,
            &self.profile(),
            Box::new(|error| {
                if let Some(error) = error {
                    eprintln!("[ria] could not show the hidden elements again: {error}");
                }
            }),
        );
    }
}
