// Ported from ardia apps/browser/src/state/pins/closedTabs.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The entries of closed tabs and groups, and how long the lists keep them.
//!
//! Changes from Ardia:
//! - Only the list limits, `keptDeletedGroups`, `keptCleanedTabs` and `closedTabEntry` are here; the restore
//!   functions come with the actions that call them.
//! - The kept lists read the clock themselves; Ardia takes `now` as a default argument.
//! - `closedTabEntry` takes `no_group` for the `null` group argument, in place of an optional group.

use crate::browser::{BrowserState, ClosedTab, Tab, new_id, snapshot_tab};
use crate::groups::groups::closed_group_info;
use crate::groups::nesting::{ancestor_ids, innermost_group_of};
use crate::kernel::Number;
use crate::tabs::adopt_ids::pending_restore;
use crate::tabs::tabs::now;

/// `MAX_CLOSED_TABS`.
pub const MAX_CLOSED_TABS: usize = 50;
const PURGED_AFTER_MS: f64 = 7.0 * 86_400_000.0;

fn kept_a_week<T>(list: Vec<T>, closed_at: impl Fn(&T) -> f64, at: f64) -> Vec<T> {
    list.into_iter()
        .filter(|c| at - closed_at(c) < PURGED_AFTER_MS)
        .collect()
}

/// `keptDeletedGroups`.
pub fn kept_deleted_groups(
    list: Vec<crate::browser::ClosedGroup>,
) -> Vec<crate::browser::ClosedGroup> {
    kept_a_week(list, |c| c.closed_at.0, now())
}

/// `keptCleanedTabs`.
pub fn kept_cleaned_tabs(list: Vec<ClosedTab>) -> Vec<ClosedTab> {
    kept_a_week(list, |c| c.closed_at.0, now())
}

/// `closedTabEntry`: the entry that the closed-tab list keeps for `t`.
pub fn closed_tab_entry(
    s: &BrowserState,
    t: &Tab,
    window_id: &str,
    index: usize,
    closed_at: f64,
    no_group: bool,
) -> ClosedTab {
    let group = if no_group {
        None
    } else {
        innermost_group_of(&s.groups, &t.id)
    };
    let parents: Vec<_> = group
        .map(|g| ancestor_ids(&s.groups, &g.id))
        .unwrap_or_default()
        .iter()
        .filter_map(|id| s.groups.get(id).map(closed_group_info))
        .collect();
    ClosedTab {
        kind: "tab".into(),
        id: new_id("ct"),
        tab: snapshot_tab(t),
        tab_id: Some(t.id.clone()),
        restore_from: pending_restore(Some(t)),
        window_id: window_id.to_owned(),
        index: Number(index as f64),
        group: group.map(closed_group_info),
        parents: (!parents.is_empty()).then_some(parents),
        closed_at: Number(closed_at),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_drop_entries_older_than_a_week() {
        let at = now();
        let entry = |age: f64| ClosedTab {
            closed_at: Number(at - age),
            ..Default::default()
        };
        let kept = kept_cleaned_tabs(vec![entry(1000.0), entry(PURGED_AFTER_MS + 1000.0)]);
        assert_eq!(kept.len(), 1);
    }
}
