// Ported from ardia apps/browser/src/state/pins/tabCleanup.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Tab clean-up: which pinned tabs count as closed.
//!
//! Changes from Ardia:
//! - Only `isClosedPin`, `recentTabIds` and `sessionTabIds` are here; the clean-up sweep and its undo come with the
//!   clean-up actions.
//! - `isSleeping` reads the `discarded` map of `tabs::State`; the caller passes it.

use super::share::holder_of;
use crate::browser::{BrowserState, active_tab_id, in_pinned_container, pin_section};
use std::collections::{HashMap, HashSet};

use crate::browser::{Tab, view_tab_ids};
use crate::tabs::page_session::{has_page, is_asleep};

/// `CLEAN_UP_AFTER_MS`: 12 hours.
pub const CLEAN_UP_AFTER_MS: f64 = 12.0 * 60.0 * 60.0 * 1000.0;

/// `recentTabIds`: the open tabs of a window, most recent first, each unseen tab after the tab that opened it.
pub fn recent_tab_ids(
    s: &BrowserState,
    window_id: &str,
    now: f64,
    stale_after_ms: f64,
) -> Vec<String> {
    let current = active_tab_id(s, window_id, None);
    let is_current = |t: &Tab| current.as_deref() == Some(t.id.as_str());
    let open: Vec<&Tab> = view_tab_ids(s, window_id, None)
        .iter()
        .filter_map(|id| s.tabs.get(id))
        .filter(|t| !is_asleep(Some(t)) || is_current(t))
        .collect();
    let place: HashMap<&str, usize> = open
        .iter()
        .enumerate()
        .map(|(i, t)| (t.id.as_str(), i))
        .collect();
    let newer = |a: &&Tab, b: &&Tab| {
        b.created_at
            .0
            .total_cmp(&a.created_at.0)
            .then(place[b.id.as_str()].cmp(&place[a.id.as_str()]))
    };
    let unseen = |t: &Tab| t.unseen == Some(true);
    let mut children: HashMap<&str, Vec<&Tab>> = HashMap::new();
    let mut loose: Vec<&Tab> = Vec::new();
    for &t in &open {
        if is_current(t) || !unseen(t) {
            continue;
        }
        let parent = t
            .opener_id
            .as_deref()
            .filter(|o| *o != t.id && place.contains_key(o));
        match parent {
            Some(p) => children.entry(p).or_default().push(t),
            None => loose.push(t),
        }
    }
    for list in children.values_mut() {
        list.sort_by(newer);
    }
    loose.sort_by(newer);
    let mut recent: Vec<&Tab> = open
        .iter()
        .copied()
        .filter(|t| !is_current(t) && !unseen(t))
        .collect();
    recent.sort_by(|a, b| {
        b.last_active_at
            .0
            .total_cmp(&a.last_active_at.0)
            .then(newer(a, b))
    });
    let mut all = open.clone();
    all.sort_by(newer);
    let mut ordered: Vec<&Tab> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let roots = open
        .iter()
        .copied()
        .filter(|t| is_current(t))
        .chain(recent)
        .chain(loose)
        .chain(all);
    for root in roots {
        let mut stack = vec![root];
        while let Some(t) = stack.pop() {
            if !seen.insert(t.id.as_str()) {
                continue;
            }
            ordered.push(t);
            if let Some(next) = children.get(t.id.as_str()) {
                stack.extend(next.iter().rev());
            }
        }
    }
    ordered
        .into_iter()
        .enumerate()
        .filter(|(i, t)| *i < 2 || now - t.last_active_at.0 < stale_after_ms)
        .map(|(_, t)| t.id.clone())
        .collect()
}

/// `sessionTabIds`: the recent tabs that the tab switcher lists, those of this session when there are 2 or more.
pub fn session_tab_ids(
    s: &BrowserState,
    discarded: &HashMap<String, bool>,
    window_id: &str,
    session_start: f64,
    now: f64,
) -> Vec<String> {
    let visible = |id: &String| {
        !is_asleep(s.tabs.get(id))
            && !discarded.get(id).copied().unwrap_or(false)
            && !super::share::is_page_unloaded(s, id)
    };
    let recent: Vec<String> = recent_tab_ids(s, window_id, now, f64::INFINITY)
        .into_iter()
        .filter(visible)
        .collect();
    let active = active_tab_id(s, window_id, None);
    let from_session: Vec<String> = recent
        .iter()
        .filter(|id| {
            let t = &s.tabs[*id];
            active.as_ref() == Some(*id)
                || t.last_active_at.0 >= session_start
                || t.created_at.0 >= session_start
        })
        .cloned()
        .collect();
    if from_session.len() >= 2 {
        return from_session;
    }
    recent
        .into_iter()
        .enumerate()
        .filter(|(i, id)| *i < 2 || now - s.tabs[id].last_active_at.0 < CLEAN_UP_AFTER_MS)
        .map(|(_, id)| id)
        .collect()
}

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
