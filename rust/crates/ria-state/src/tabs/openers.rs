// Ported from ardia apps/browser/src/state/tabs/openers.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Where a new tab goes in the list, and which tab shows when one closes.

use std::collections::HashSet;

use super::page_session::is_asleep;
use super::pending_siblings::{group_of, pinned_child_group};
use crate::browser::{BrowserState, BrowserWindow, Tab, WindowKind, in_pinned_container};
use crate::groups::with_shown_tab;
use crate::settings::SettingsNewTabPosition;
use crate::splits::splits::{split_of, split_tab_ids, split_tab_ids_of};

fn regular(s: &BrowserState, id: &str) -> bool {
    !in_pinned_container(&s.tabs, &s.groups, id)
}

fn index_of(w: &BrowserWindow, id: &str) -> i64 {
    w.tab_ids
        .iter()
        .position(|t| t == id)
        .map_or(-1, |i| i as i64)
}

/// `Math.max(...panes.map(indexOf)) + 1`.
fn after_all(w: &BrowserWindow, panes: &[String]) -> usize {
    (panes.iter().map(|id| index_of(w, id)).max().unwrap_or(-1) + 1) as usize
}

fn panes_of(s: &BrowserState, id: &str) -> Vec<String> {
    split_tab_ids_of(split_of(&s.splits, Some(id))).unwrap_or_else(|| vec![id.to_owned()])
}

/// `insertionIndex`.
pub fn insertion_index(s: &BrowserState, w: &BrowserWindow, tab: &Tab, background: bool) -> usize {
    let opener = tab.opener_id.as_ref().and_then(|id| s.tabs.get(id));
    let index = match opener {
        Some(o) if o.window_id == w.id && o.profile_id == tab.profile_id && regular(s, &o.id) => {
            let at = after_all(w, &panes_of(s, &o.id));
            if background {
                after_family(s, w, tab, at, &o.id)
            } else {
                at
            }
        }
        Some(o) if o.window_id == w.id && o.profile_id == tab.profile_id => {
            match pinned_child_group(s, &o.id, &tab.profile_id) {
                Some(g) => after_all(w, &g.tab_ids),
                None => after_family(s, w, tab, first_regular(s, w, &tab.profile_id), &o.id),
            }
        }
        _ => {
            let start = list_start(s, w, &tab.profile_id);
            match opener {
                Some(o) => after_family(s, w, tab, start, &o.id),
                None => start,
            }
        }
    };
    outside_split(s, w, index)
}

/// `firstRegular`.
pub fn first_regular(s: &BrowserState, w: &BrowserWindow, profile_id: &str) -> usize {
    w.tab_ids
        .iter()
        .position(|id| s.tabs.get(id).is_some_and(|t| t.profile_id == profile_id) && regular(s, id))
        .unwrap_or(w.tab_ids.len())
}

/// The result of `newTabPlacement`.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub index: usize,
    pub opener_id: Option<String>,
}

/// `newTabPlacement`.
pub fn new_tab_placement(
    s: &BrowserState,
    w: &BrowserWindow,
    profile_id: Option<&str>,
) -> Placement {
    let profile = match profile_id {
        Some(p) if w.kind != WindowKind::Private && s.profiles.contains_key(p) => p,
        _ => &w.profile_id,
    };
    let beside = (s.settings.new_tab_position == SettingsNewTabPosition::NextToCurrent)
        .then(|| below_current(s, w, profile))
        .flatten();
    beside.unwrap_or_else(|| Placement {
        index: list_start(s, w, profile),
        opener_id: None,
    })
}

fn below_current(s: &BrowserState, w: &BrowserWindow, profile_id: &str) -> Option<Placement> {
    let active = s.tabs.get(w.active_tab_ids.get(profile_id)?)?;
    if active.window_id != w.id {
        return None;
    }
    let index = if regular(s, &active.id) {
        outside_split(s, w, after_all(w, &panes_of(s, &active.id)))
    } else {
        first_regular(s, w, &active.profile_id)
    };
    Some(Placement {
        index,
        opener_id: Some(active.id.clone()),
    })
}

/// `joinedWithCurrent`.
pub fn joined_with_current(
    s: BrowserState,
    ids: &[String],
    opener_id: Option<&str>,
) -> BrowserState {
    let group = opener_id
        .filter(|o| !in_pinned_container(&s.tabs, &s.groups, o))
        .and_then(|o| group_of(&s, o));
    let Some(group) = group else { return s };
    let joining: Vec<&String> = ids
        .iter()
        .filter(|id| {
            !in_pinned_container(&s.tabs, &s.groups, id)
                && s.tabs
                    .get(*id)
                    .is_some_and(|t| t.profile_id == group.profile_id)
        })
        .collect();
    if joining.is_empty() {
        return s;
    }
    let members: HashSet<&String> = group
        .tab_ids
        .iter()
        .chain(joining.iter().copied())
        .collect();
    let tab_ids = s.windows[&group.window_id]
        .tab_ids
        .iter()
        .filter(|id| members.contains(id))
        .cloned()
        .collect();
    let mut groups = s.groups.clone();
    groups.insert(
        group.id.clone(),
        crate::browser::TabGroup { tab_ids, ..group },
    );
    for id in joining {
        groups = with_shown_tab(&groups, id);
    }
    BrowserState { groups, ..s }
}

fn list_start(s: &BrowserState, w: &BrowserWindow, profile_id: &str) -> usize {
    if s.settings.new_tab_position == SettingsNewTabPosition::Top {
        first_regular(s, w, profile_id)
    } else {
        w.tab_ids.len()
    }
}

fn after_family(
    s: &BrowserState,
    w: &BrowserWindow,
    tab: &Tab,
    from: usize,
    opener_id: &str,
) -> usize {
    let mut family: HashSet<String> = HashSet::from([opener_id.to_owned()]);
    let group =
        if s.tabs.get(opener_id).is_some_and(|o| o.window_id == w.id) && regular(s, opener_id) {
            group_of(s, opener_id).map(|g| g.id)
        } else {
            None
        };
    let mut index = from;
    for (i, id) in w.tab_ids.iter().enumerate().skip(from) {
        let Some(t) = s.tabs.get(id) else { continue };
        if t.profile_id != tab.profile_id {
            continue;
        }
        let in_family = t.opener_id.as_ref().is_some_and(|o| family.contains(o));
        if !in_family || group_of(s, &t.id).map(|g| g.id) != group {
            break;
        }
        family.insert(t.id.clone());
        index = i + 1;
    }
    index
}

fn outside_split(s: &BrowserState, w: &BrowserWindow, index: usize) -> usize {
    let before = index.checked_sub(1).and_then(|i| w.tab_ids.get(i));
    let after = w.tab_ids.get(index);
    let (Some(before), Some(after)) = (before, after) else {
        return index;
    };
    match split_of(&s.splits, Some(before)) {
        Some(split) if split_tab_ids(split).contains(after) => after_all(w, &split_tab_ids(split)),
        _ => index,
    }
}

/// `forgetOpeners`.
pub fn forget_openers(s: BrowserState, window_id: &str, profile_id: &str) -> BrowserState {
    let ids: Vec<String> = s.windows.get(window_id).map_or_else(Vec::new, |w| {
        w.tab_ids
            .iter()
            .filter(|id| {
                s.tabs
                    .get(*id)
                    .is_some_and(|t| t.opener_id.is_some() && t.profile_id == profile_id)
            })
            .cloned()
            .collect()
    });
    if ids.is_empty() {
        return s;
    }
    let mut s = s;
    for id in ids {
        if let Some(t) = s.tabs.get_mut(&id) {
            t.opener_id = None;
        }
    }
    s
}

/// `switchKeepsOpeners`.
pub fn switch_keeps_openers(s: &BrowserState, from: &str, to: &str) -> bool {
    let a = s.tabs.get(from).and_then(|t| t.opener_id.as_deref());
    let b = s.tabs.get(to).and_then(|t| t.opener_id.as_deref());
    a == b || b == Some(from) || a == Some(to)
}

/// `closeSuccessor`.
pub fn close_successor(
    s: &BrowserState,
    closed: &str,
    order: &[String],
    left: &[String],
) -> Option<String> {
    let pos = |id: &str| order.iter().position(|o| o == id).map_or(-1, |i| i as i64);
    let at = pos(closed);
    let nearest: Vec<&String> = left
        .iter()
        .filter(|id| pos(id) > at)
        .chain(left.iter().filter(|id| pos(id) < at).rev())
        .collect();
    let awake: Vec<&String> = nearest
        .iter()
        .copied()
        .filter(|id| !is_asleep(s.tabs.get(*id)))
        .collect();
    let pool = if awake.is_empty() { nearest } else { awake };
    let seen: Vec<&String> = pool
        .iter()
        .copied()
        .filter(|id| s.tabs[*id].unseen != Some(true))
        .collect();
    let Some(first) = seen.first() else {
        return pool.first().map(|id| (*id).clone());
    };
    // `reduce` keeps the first of equal `lastActiveAt` values.
    let best = seen.iter().skip(1).fold(*first, |best, id| {
        if s.tabs[*id].last_active_at.0 > s.tabs[best].last_active_at.0 {
            id
        } else {
            best
        }
    });
    Some(best.clone())
}
