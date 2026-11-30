// Ported from ardia apps/browser/src/state/pins/organize.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Organizing tabs: the home of a pinned tab that moves to a new URL, and the selection after tabs go.
//!
//! Changes from Ardia:
//! - Only `onUrlChange` and `pruneSelection` are here; the selection actions come with the organize slice actions.
//! - `onUrlChange` returns the whole changed tab, not a patch.

use std::collections::{HashMap, HashSet};

use super::homes::pin_home;
use crate::browser::{BrowserState, Tab, in_pinned_container};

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
