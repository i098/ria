// Ported from ardia apps/browser/src/state/pins/organize.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Organizing tabs: the home of a pinned tab that moves to a new URL, and the selection after tabs go.
//!
//! Changes from Ardia:
//! - `clickTab`, `placeTabs`, `dropTabs` and `pinTabs` are not here: the click and drop actions wait for the drag
//!   slice, and `pinTabs` is in `placing.rs`.
//! - `onUrlChange` returns the whole changed tab, not a patch.

use std::collections::{HashMap, HashSet};

use super::homes::pin_home;
use crate::browser::{BrowserState, Tab, in_pinned_container, view_tab_ids};
use crate::kernel::Effects;
use crate::shared::url::same_page;
use crate::tabs::slice::navigate;

/// `{ ...tab, ...onUrlChange(s, tab, url) }`: a housed tab keeps the home that the new URL gives it.
pub fn on_url_change(s: &BrowserState, tab: &Tab, url: &str) -> Tab {
    let mut next = tab.clone();
    if in_pinned_container(&s.tabs, &s.groups, &tab.id) {
        next.pinned_url = pin_home(tab.pinned_url.as_deref(), url, true);
    }
    next
}

/// `pruneSelection`: removes the `gone` tabs from the selection of each window.
pub fn prune_selection(
    selection: &HashMap<String, Vec<String>>,
    gone: &HashSet<String>,
) -> HashMap<String, Vec<String>> {
    selection
        .iter()
        .map(|(w, ids)| {
            let kept = ids
                .iter()
                .filter(|id| !gone.contains(*id))
                .cloned()
                .collect();
            (w.clone(), kept)
        })
        .collect()
}

/// `setSelection`: keeps the ids that the window shows, once each.
pub fn set_selection(s: &mut BrowserState, window_id: &str, ids: &[String]) {
    let view: HashSet<String> = view_tab_ids(s, window_id, None).into_iter().collect();
    let mut next: Vec<String> = Vec::new();
    for id in ids {
        if view.contains(id) && !next.contains(id) {
            next.push(id.clone());
        }
    }
    if s.selection.get(window_id).map_or(&[][..], Vec::as_slice) != next.as_slice() {
        s.selection.insert(window_id.to_owned(), next);
    }
}

/// `returnToPinnedUrl`.
pub fn return_to_pinned_url(s: &mut BrowserState, fx: &mut Effects, tab_id: &str) {
    let Some(home) = s
        .tabs
        .get(tab_id)
        .and_then(|t| t.pinned_url.clone().filter(|home| !same_page(&t.url, home)))
    else {
        return;
    };
    navigate(s, fx, tab_id, &home, true, false);
}

/// `setPinnedUrl`: `url` or the tab's own URL becomes the home of a housed tab.
pub fn set_pinned_url(s: &mut BrowserState, fx: &mut Effects, tab_id: &str, url: Option<String>) {
    let Some(t) = s.tabs.get(tab_id) else { return };
    let Some(next) = url
        .clone()
        .or_else(|| Some(t.url.clone()))
        .filter(|u| !u.is_empty())
    else {
        return;
    };
    if !in_pinned_container(&s.tabs, &s.groups, tab_id) {
        return;
    }
    let moves = url.as_deref().is_some_and(|u| !same_page(&t.url, u));
    s.tabs.get_mut(tab_id).expect("seen").pinned_url = Some(next.clone());
    if moves {
        navigate(s, fx, tab_id, &next, true, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gone_tabs_leave_the_selection() {
        let selection = HashMap::from([("w".to_owned(), vec!["a".to_owned(), "b".to_owned()])]);
        let gone = HashSet::from(["a".to_owned()]);
        assert_eq!(prune_selection(&selection, &gone)["w"], ["b"]);
    }
}
