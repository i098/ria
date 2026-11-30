// Ported from ardia apps/browser/src/state/pins/tabCleanup.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Tab clean-up: which pinned tabs count as closed.
//!
//! Changes from Ardia:
//! - Only `isClosedPin` is here; the clean-up sweep and its undo come with the clean-up actions.

use super::share::holder_of;
use crate::browser::{BrowserState, active_tab_id, in_pinned_container, pin_section};
use crate::tabs::page_session::has_page;

/// `isClosedPin`: a pin in a row with no page of its own, not active and with no holder, shows as closed.
pub fn is_closed_pin(s: &BrowserState, id: &str) -> bool {
    let Some(t) = s.tabs.get(id) else {
        return false;
    };
    if !in_pinned_container(&s.tabs, &s.groups, id) || pin_section(Some(t)) == "tile" {
        return false;
    }
    !has_page(t)
        && active_tab_id(s, &t.window_id, None).as_deref() != Some(id)
        && holder_of(s, id).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{Tab, TabPin};

    #[test]
    fn a_pin_without_a_page_is_closed() {
        let mut s = BrowserState::default();
        let t = Tab {
            id: "t".into(),
            window_id: "w".into(),
            pin: Some(TabPin::Row),
            ..Default::default()
        };
        s.tabs.insert("t".into(), t);
        assert!(is_closed_pin(&s, "t"));
        s.tabs.get_mut("t").unwrap().pin = None;
        assert!(!is_closed_pin(&s, "t"));
    }
}
