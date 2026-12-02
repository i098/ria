// Ported from ardia apps/browser/src/state/pins/pinHomes.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The home URL of a pinned tab (`pinnedUrl`), and the settle steps that keep it and the live item right.
//!
//! Changes from Ardia:
//! - `pinHome` takes the two URL fields, not a tab, so a caller with a changed URL needs no tab copy.
//! - The settle steps return the whole next state, as `browser::settle` expects.

use crate::browser::{BrowserState, changed_ids, pinned_group_members};

/// `pinHome`: the home of a tab, kept only while it is pinned or in a pinned group (`housed`).
pub fn pin_home(pinned_url: Option<&str>, url: &str, housed: bool) -> Option<String> {
    if !housed {
        return None;
    }
    pinned_url
        .filter(|u| !u.is_empty())
        .or(Some(url).filter(|u| !u.is_empty()))
        .map(str::to_owned)
}

/// `settlePinHomes`: gives each housed tab its home and takes it from the others.
pub fn settle_pin_homes(s: &BrowserState, prev: &BrowserState) -> Option<BrowserState> {
    if s.tabs == prev.tabs && s.groups == prev.groups {
        return None;
    }
    let members = pinned_group_members(&s.groups);
    let ids = if s.groups != prev.groups {
        s.tabs.keys().cloned().collect()
    } else {
        changed_ids(&s.tabs, &prev.tabs)
    };
    let mut next: Option<BrowserState> = None;
    for id in ids {
        let Some(t) = s.tabs.get(&id) else { continue };
        let housed = t.pin.is_some() || members.contains(id.as_str());
        if !housed && t.live_item.is_some() {
            continue;
        }
        let home = pin_home(t.pinned_url.as_deref(), &t.url, housed);
        if home == t.pinned_url {
            continue;
        }
        let n = next.get_or_insert_with(|| s.clone());
        n.tabs.get_mut(&id).expect("listed").pinned_url = home;
    }
    next
}

/// `pinnedTabsLeaveLive`: a tab that becomes pinned stops being a live item.
pub fn pinned_tabs_leave_live(s: &BrowserState, prev: &BrowserState) -> Option<BrowserState> {
    if s.tabs == prev.tabs {
        return None;
    }
    let mut next: Option<BrowserState> = None;
    for id in changed_ids(&s.tabs, &prev.tabs) {
        let Some(t) = s.tabs.get(&id) else { continue };
        let was_pinned = prev.tabs.get(&id).is_some_and(|p| p.pin.is_some());
        if t.pin.is_none() || t.live_item.is_none() || was_pinned {
            continue;
        }
        let n = next.get_or_insert_with(|| s.clone());
        n.tabs.get_mut(&id).expect("listed").live_item = None;
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{Tab, TabPin};

    #[test]
    fn a_home_is_kept_only_for_housed_tabs() {
        assert_eq!(
            pin_home(None, "https://a.test/", true).as_deref(),
            Some("https://a.test/")
        );
        assert_eq!(
            pin_home(Some("https://h.test/"), "https://a.test/", true).as_deref(),
            Some("https://h.test/")
        );
        assert_eq!(
            pin_home(Some("https://h.test/"), "https://a.test/", false),
            None
        );
        assert_eq!(pin_home(None, "", true), None);
    }

    #[test]
    fn pinning_a_tab_sets_its_home() {
        let mut prev = BrowserState::default();
        let tab = Tab {
            id: "t".into(),
            url: "https://a.test/".into(),
            ..Default::default()
        };
        prev.tabs.insert("t".into(), tab.clone());
        let mut s = prev.clone();
        s.tabs.get_mut("t").unwrap().pin = Some(TabPin::Row);
        let next = settle_pin_homes(&s, &prev).expect("a change");
        assert_eq!(
            next.tabs["t"].pinned_url.as_deref(),
            Some("https://a.test/")
        );
        assert!(settle_pin_homes(&next, &s).is_none());
    }
}
