// Ported from ardia apps/browser/src/state/groups/shownTabs.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tabs that a collapsed group still shows (`shownTabIds`): the active tab, and tabs moved into it.
//!
//! Changes from Ardia: the `WeakMap` cache of `shownIdsOf` is left out; the set is built when the step runs.

use std::collections::HashSet;

use super::nesting::{Groups, ancestor_ids, descendant_ids, innermost_group_of};
use crate::browser::{BrowserState, TabGroup, active_tab_id, changed_ids, in_pinned_container};
use crate::tabs::page_session::is_asleep;

fn with_shown(mut g: TabGroup, ids: Vec<String>) -> TabGroup {
    g.shown_tab_ids = (!ids.is_empty()).then_some(ids);
    g
}

/// `withoutShownTabs`.
pub fn without_shown_tabs(groups: &Groups, ids: &[String]) -> Groups {
    let mut next = groups.clone();
    for id in ids {
        if let Some(g) = next.get_mut(id).filter(|g| g.shown_tab_ids.is_some()) {
            g.shown_tab_ids = None;
        }
    }
    next
}

/// `withShownTab`: each collapsed group around `tab_id` shows it.
pub fn with_shown_tab(groups: &Groups, tab_id: &str) -> Groups {
    let Some(inner) = innermost_group_of(groups, tab_id) else {
        return groups.clone();
    };
    let mut next = groups.clone();
    for id in std::iter::once(inner.id.clone()).chain(ancestor_ids(groups, &inner.id)) {
        let g = &groups[&id];
        if g.collapsed
            && !g
                .shown_tab_ids
                .as_ref()
                .is_some_and(|s| s.iter().any(|t| t == tab_id))
        {
            let mut ids = g.shown_tab_ids.clone().unwrap_or_default();
            ids.push(tab_id.to_owned());
            next.insert(id, with_shown(g.clone(), ids));
        }
    }
    next
}

fn shown_through(groups: &Groups, tab_id: &str, outer_id: &str) -> bool {
    let mut g = innermost_group_of(groups, tab_id);
    while let Some(x) = g.filter(|x| x.id != outer_id) {
        if x.collapsed
            && !x
                .shown_tab_ids
                .as_ref()
                .is_some_and(|s| s.iter().any(|t| t == tab_id))
        {
            return false;
        }
        g = x.parent_id.as_ref().and_then(|p| groups.get(p));
    }
    true
}

/// `settleShownTabs` (a settle step).
pub fn settle_shown_tabs(s: &BrowserState, prev: &BrowserState) -> Option<BrowserState> {
    if s.groups == prev.groups {
        let shown: HashSet<&str> = s
            .groups
            .values()
            .flat_map(|g| g.shown_tab_ids.iter().flatten().map(String::as_str))
            .collect();
        let quiet = s.windows == prev.windows
            && !changed_ids(&s.tabs, &prev.tabs)
                .iter()
                .any(|id| shown.contains(id.as_str()));
        if shown.is_empty() || quiet {
            return None;
        }
    }
    let moved_hidden = |groups: &Groups, id: &str, outer_id: &str| {
        let was = innermost_group_of(&prev.groups, id);
        was.is_some_and(|was| Some(&was.id) != innermost_group_of(&s.groups, id).map(|g| &g.id))
            && !shown_through(groups, id, outer_id)
    };
    let toggled: Vec<&TabGroup> = super::nesting::ordered(&s.groups)
        .into_iter()
        .filter(|g| {
            prev.groups
                .get(&g.id)
                .is_some_and(|p| p.collapsed != g.collapsed)
        })
        .collect();
    let mut groups = s.groups.clone();
    for g in &toggled {
        groups = without_shown_tabs(&groups, &descendant_ids(&s.groups, &g.id));
    }
    for g in &toggled {
        let active = active_tab_id(s, &g.window_id, Some(&g.profile_id));
        if let Some(active) = active.filter(|a| g.collapsed && g.tab_ids.contains(a)) {
            groups = with_shown_tab(&groups, &active);
        }
    }
    let ids: Vec<String> = super::nesting::ordered(&groups)
        .iter()
        .map(|g| g.id.clone())
        .collect();
    for id in ids {
        let g = groups[&id].clone();
        let Some(shown) = &g.shown_tab_ids else {
            continue;
        };
        if !g.collapsed {
            groups = without_shown_tabs(&groups, &[id]);
            continue;
        }
        let active = active_tab_id(s, &g.window_id, Some(&g.profile_id));
        let live: Vec<String> = shown
            .iter()
            .filter(|t| {
                g.tab_ids.contains(t)
                    && !moved_hidden(&s.groups, t, &g.id)
                    && !(Some(*t) != active.as_ref()
                        && in_pinned_container(&s.tabs, &s.groups, t)
                        && is_asleep(s.tabs.get(*t)))
            })
            .cloned()
            .collect();
        if live.len() != shown.len() {
            groups.insert(id, with_shown(g.clone(), live));
        }
    }
    (groups != s.groups).then(|| BrowserState {
        groups,
        ..s.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::super::nesting::tests::{group, map};
    use super::*;

    #[test]
    fn a_collapsed_group_and_its_parents_show_the_tab() {
        let mut a = group("a", &["1", "2"], None, 1.0);
        a.collapsed = true;
        let b = group("b", &["2"], Some("a"), 2.0);
        let out = with_shown_tab(&map(vec![a, b]), "2");
        assert_eq!(
            out["a"].shown_tab_ids.as_deref(),
            Some(&["2".to_owned()][..])
        );
        assert_eq!(out["b"].shown_tab_ids, None);
        assert_eq!(
            without_shown_tabs(&out, &["a".into()])["a"].shown_tab_ids,
            None
        );
    }
}
