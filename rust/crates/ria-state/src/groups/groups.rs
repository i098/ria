// Ported from ardia apps/browser/src/state/groups/groups.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The order of grouped tabs in a window, and the group store methods.
//!
//! Changes from Ardia:
//! - The store methods take the `BrowserState` of `tabs::world` and change it in place.
//! - `createGroup`, `groupTabs`, `groupOnto`, `moveGroup`, `closeGroup`, `deleteGroup`, `duplicateGroup` and
//!   `moveGroupToBookmarksBar` build on the pins slice (`tabGrouping.ts`, `closedTabs.ts`, `placing.ts`), and
//!   `newTabInGroup` on `newTabHome`; `apply` lists them as pending until those slices merge.

use std::collections::{HashMap, HashSet};

use super::UpdateGroupPatch;
use super::nesting::{
    Groups, depth_of, descendant_ids, innermost_group_of, nest_groups, ordered, reparent,
};
use super::shown::{with_shown_tab, without_shown_tabs};
use crate::browser::{
    BrowserState, BrowserWindow, ClosedGroupInfo, Tab, TabGroup, is_pinned_row, new_id,
    pinned_group_members,
};
use crate::kernel::Number;
use crate::splits::splits::with_split_rows;
use crate::tabs::NewTabOptions;
use crate::tabs::tabs::{now, with_new_tab};

/// `syncGroupOrder`: each group of `window` lists its tabs in the window's order.
pub fn sync_group_order(groups: &Groups, window: &BrowserWindow) -> Groups {
    let mut groups = nest_groups(groups);
    let at: HashMap<&str, usize> = window
        .tab_ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    for g in groups.values_mut().filter(|g| g.window_id == window.id) {
        let spots: Option<Vec<usize>> = g
            .tab_ids
            .iter()
            .map(|id| at.get(id.as_str()).copied())
            .collect();
        if spots.is_some_and(|s| s.windows(2).all(|p| p[1] > p[0])) {
            continue;
        }
        let members: HashSet<&String> = g.tab_ids.iter().collect();
        g.tab_ids = window
            .tab_ids
            .iter()
            .filter(|id| members.contains(id))
            .cloned()
            .collect();
    }
    groups
}

/// `orderSections`: pinned tabs, then pinned rows and pinned groups, then the rest.
pub fn order_sections(
    ids: Vec<String>,
    tabs: &HashMap<String, Tab>,
    groups: &Groups,
) -> Vec<String> {
    let pinned_group = pinned_group_members(groups);
    let rank = |id: &String| match tabs.get(id) {
        Some(t) if t.pin.is_some() => usize::from(is_pinned_row(Some(t))),
        _ if pinned_group.contains(id.as_str()) => 1,
        _ => 2,
    };
    let mut out = ids;
    out.sort_by_key(rank);
    out
}

/// `insertAll`.
pub fn insert_all(list: &mut Vec<String>, at: usize, items: Vec<String>) {
    let tail = list.split_off(at.min(list.len()));
    list.extend(items);
    list.extend(tail);
}

/// `placeBlock`: the tabs of `block` move together to where the first of them was.
pub fn place_block(tab_ids: &[String], block: Vec<String>) -> Vec<String> {
    let members: HashSet<&String> = block.iter().collect();
    let at = tab_ids
        .iter()
        .position(|id| members.contains(id))
        .unwrap_or(tab_ids.len());
    let before = tab_ids[..at].len();
    let mut rest: Vec<String> = tab_ids
        .iter()
        .filter(|id| !members.contains(id))
        .cloned()
        .collect();
    insert_all(&mut rest, before, block);
    rest
}

/// `placeGroups`: each group of the window holds one unbroken run of tabs, outer groups first.
pub fn place_groups(tab_ids: Vec<String>, groups: &Groups, window_id: &str) -> Vec<String> {
    let mut own: Vec<(&TabGroup, usize)> = ordered(groups)
        .into_iter()
        .filter(|g| g.window_id == window_id)
        .map(|g| (g, depth_of(groups, &g.id)))
        .collect();
    own.sort_by_key(|(_, d)| *d);
    let mut tab_ids = tab_ids;
    for (g, _) in own {
        let at: HashMap<&str, usize> = tab_ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i))
            .collect();
        let spots: Vec<usize> = g
            .tab_ids
            .iter()
            .filter_map(|id| at.get(id.as_str()).copied())
            .collect();
        let (Some(low), Some(high)) = (spots.iter().min(), spots.iter().max()) else {
            continue;
        };
        if high - low + 1 == spots.len() {
            continue;
        }
        let members: HashSet<&String> = g.tab_ids.iter().collect();
        let block = tab_ids
            .iter()
            .filter(|id| members.contains(id))
            .cloned()
            .collect();
        tab_ids = place_block(&tab_ids, block);
    }
    tab_ids
}

/// `leaveGroups`: the tabs of `ids` leave every group except those of `keep`; a group left empty (or with one tab,
/// for an auto group) goes.
pub fn leave_groups(
    groups: &Groups,
    ids: &HashSet<String>,
    keep: Option<&HashSet<String>>,
) -> Groups {
    let kept = |g: &TabGroup| keep.is_some_and(|k| k.contains(&g.id));
    if !groups
        .values()
        .any(|g| !kept(g) && g.tab_ids.iter().any(|id| ids.contains(id)))
    {
        return groups.clone();
    }
    let mut next = Groups::new();
    for g in groups.values() {
        let tab_ids: Vec<String> = if kept(g) {
            g.tab_ids.clone()
        } else {
            g.tab_ids
                .iter()
                .filter(|id| !ids.contains(*id))
                .cloned()
                .collect()
        };
        let floor = usize::from(g.auto_ungroup == Some(true) && g.pinned_opener_id.is_none());
        if tab_ids.len() == g.tab_ids.len() {
            next.insert(g.id.clone(), g.clone());
        } else if tab_ids.len() > floor {
            next.insert(
                g.id.clone(),
                TabGroup {
                    tab_ids,
                    ..g.clone()
                },
            );
        }
    }
    reparent(next, groups)
}

/// `closedGroupInfo`.
pub fn closed_group_info(g: &TabGroup) -> ClosedGroupInfo {
    ClosedGroupInfo {
        id: g.id.clone(),
        name: g.name.clone(),
        icon: g.icon.clone(),
        color: g.color.clone(),
        pinned: g.pinned.then_some(true),
    }
}

/// `rejoinGroups`: the tabs of `tab_ids` join the innermost group of `chain` that is still open in the window, and
/// the groups inside it come back. `made` maps a closed group's id to the id it came back with.
pub fn rejoin_groups(
    groups: &Groups,
    chain: &[ClosedGroupInfo],
    tab_ids: &[String],
    window_id: &str,
    profile_id: &str,
    made: &mut HashMap<String, String>,
) -> Groups {
    let here = |info: &ClosedGroupInfo| {
        let id = made.get(&info.id).unwrap_or(&info.id);
        groups
            .get(id)
            .filter(|g| g.window_id == window_id && g.profile_id == profile_id)
            .map(|g| g.id.clone())
    };
    let at = chain.iter().position(|i| here(i).is_some());
    let mut next = groups.clone();
    let mut parent_id = None;
    if let Some(at) = at {
        let id = here(&chain[at]).expect("found");
        let g = next.get_mut(&id).expect("open");
        let more: Vec<String> = tab_ids
            .iter()
            .filter(|t| !g.tab_ids.contains(t))
            .cloned()
            .collect();
        g.tab_ids.extend(more);
        parent_id = Some(id);
    }
    for info in chain[..at.unwrap_or(chain.len())].iter().rev() {
        let id = if next.contains_key(&info.id) {
            new_id("g")
        } else {
            info.id.clone()
        };
        let g = TabGroup {
            id: id.clone(),
            name: info.name.clone(),
            icon: info.icon.clone(),
            color: info.color.clone(),
            window_id: window_id.to_owned(),
            profile_id: profile_id.to_owned(),
            collapsed: false,
            pinned: info.pinned == Some(true),
            tab_ids: tab_ids.to_vec(),
            created_at: Number(now()),
            parent_id: parent_id.take(),
            ..Default::default()
        };
        next.insert(id.clone(), g);
        made.insert(info.id.clone(), id.clone());
        parent_id = Some(id);
    }
    nest_groups(&next)
}

/// `withGroupsPlaced`: put `groups` in `s` with the tabs of `window_id` in group and section order.
pub fn with_groups_placed(s: &mut BrowserState, window_id: &str, groups: Groups) {
    let w = &s.windows[window_id];
    let tab_ids = order_sections(
        place_groups(w.tab_ids.clone(), &groups, window_id),
        &s.tabs,
        &groups,
    );
    if tab_ids != w.tab_ids {
        s.windows.get_mut(window_id).expect("checked").tab_ids = tab_ids;
    }
    s.groups = sync_group_order(&groups, &s.windows[window_id]);
}

/// `settleNesting` with the guard of its settle step (settle.ts:31).
pub fn settle_nesting(s: &BrowserState, prev: &BrowserState) -> Option<BrowserState> {
    let same_order = s.windows.values().all(|w| {
        prev.windows
            .get(&w.id)
            .is_some_and(|p| p.tab_ids == w.tab_ids)
    });
    if (s.groups == prev.groups && same_order) || !s.groups.values().any(|g| g.parent_id.is_some())
    {
        return None;
    }
    let mut next = BrowserState {
        groups: nest_groups(&s.groups),
        ..s.clone()
    };
    let windows: HashSet<String> = next
        .groups
        .values()
        .filter(|g| g.parent_id.is_some())
        .map(|g| g.window_id.clone())
        .collect();
    for window_id in windows {
        if next.windows.contains_key(&window_id) {
            let groups = next.groups.clone();
            with_groups_placed(&mut next, &window_id, groups);
        }
    }
    (next.groups != s.groups || next.windows != s.windows).then_some(next)
}

/// `updateGroup`.
pub fn update_group(s: &mut BrowserState, id: &str, patch: &UpdateGroupPatch) {
    let Some(g) = s.groups.get(id).cloned() else {
        return;
    };
    let hides = patch.shown_tab_ids.as_ref().is_some_and(Vec::is_empty);
    let starts_over = patch.collapsed.is_some_and(|c| c != g.collapsed);
    let reset: Vec<String> = if hides || starts_over {
        std::iter::once(id.to_owned())
            .chain(descendant_ids(&s.groups, id))
            .collect()
    } else {
        Vec::new()
    };
    let mut patched = g.clone();
    if let Some(v) = &patch.name {
        patched.name = v.clone();
    }
    if let Some(v) = &patch.icon {
        patched.icon = Some(v.clone());
    }
    if let Some(v) = &patch.color {
        patched.color = v.as_str().map(str::to_owned);
    }
    if let Some(v) = patch.collapsed {
        patched.collapsed = v;
    }
    if let Some(v) = patch.pinned {
        patched.pinned = v;
    }
    if let Some(v) = &patch.shown_tab_ids {
        patched.shown_tab_ids = Some(v.clone());
    }
    let mut groups = s.groups.clone();
    groups.insert(id.to_owned(), patched);
    let groups = without_shown_tabs(&groups, &reset);
    let Some(w) = s
        .windows
        .get_mut(&g.window_id)
        .filter(|_| patch.pinned.is_some_and(|p| p != g.pinned))
    else {
        s.groups = groups;
        return;
    };
    w.tab_ids = order_sections(std::mem::take(&mut w.tab_ids), &s.tabs, &groups);
    s.groups = sync_group_order(&groups, w);
}

/// `addTabsToGroup`.
pub fn add_tabs_to_group(s: &mut BrowserState, group_id: &str, tab_ids: &[String]) {
    let Some(group) = s.groups.get(group_id).cloned() else {
        return;
    };
    let adding: Vec<String> = with_split_rows(&s.tabs, &s.splits, tab_ids)
        .into_iter()
        .filter(|id| {
            s.tabs.get(id).is_some_and(|t| {
                t.pin.is_none()
                    && t.window_id == group.window_id
                    && t.profile_id == group.profile_id
            }) && !group.tab_ids.contains(id)
        })
        .collect();
    if adding.is_empty() {
        return;
    }
    let Some(w) = s.windows.get(&group.window_id) else {
        return;
    };
    let members: Vec<String> = group.tab_ids.iter().chain(&adding).cloned().collect();
    let block = place_block(&w.tab_ids, members.clone());
    let mut left = leave_groups(&s.groups, &adding.iter().cloned().collect(), None);
    left.insert(
        group_id.to_owned(),
        TabGroup {
            tab_ids: members,
            ..group.clone()
        },
    );
    let groups = adding
        .iter()
        .fold(nest_groups(&left), |g, id| with_shown_tab(&g, id));
    let w = s.windows.get_mut(&group.window_id).expect("checked");
    w.tab_ids = place_groups(block, &groups, &group.window_id);
    s.groups = sync_group_order(&groups, w);
}

/// `removeTabsFromGroup`: each tab leaves its innermost group and goes just after that group's last tab.
pub fn remove_tabs_from_group(s: &mut BrowserState, tab_ids: &[String]) {
    let mut touched: Vec<String> = Vec::new();
    for id in with_split_rows(&s.tabs, &s.splits, tab_ids) {
        let Some(g) = innermost_group_of(&s.groups, &id).cloned() else {
            continue;
        };
        let Some(w) = s.windows.get_mut(&g.window_id) else {
            continue;
        };
        if !touched.contains(&w.id) {
            touched.push(w.id.clone());
        }
        let kept: Vec<String> = g.tab_ids.iter().filter(|x| **x != id).cloned().collect();
        if let Some(last) = kept.last() {
            w.tab_ids.retain(|x| *x != id);
            let at = w
                .tab_ids
                .iter()
                .position(|x| x == last)
                .map_or(0, |i| i + 1);
            w.tab_ids.insert(at, id);
            s.groups
                .insert(g.id.clone(), TabGroup { tab_ids: kept, ..g });
        } else {
            let was = s.groups.clone();
            s.groups.remove(&g.id);
            s.groups = reparent(std::mem::take(&mut s.groups), &was);
        }
    }
    for window_id in touched {
        let groups = s.groups.clone();
        with_groups_placed(s, &window_id, groups);
    }
}

/// `ungroup`.
pub fn ungroup(s: &mut BrowserState, group_id: &str) {
    let Some(group) = s.groups.get(group_id).cloned() else {
        return;
    };
    let mut rest = s.groups.clone();
    rest.remove(group_id);
    let groups = reparent(rest, &s.groups);
    if s.windows.contains_key(&group.window_id) {
        with_groups_placed(s, &group.window_id, groups);
    } else {
        s.groups = groups;
    }
}

/// `newNestedGroup`: a new tab in a new group inside `parent_id`; the id of the new group, or `""`.
pub fn new_nested_group(s: &mut BrowserState, parent_id: &str) -> String {
    let Some(p) = s.groups.get(parent_id).cloned() else {
        return String::new();
    };
    let Some(w) = s.windows.get(&p.window_id) else {
        return String::new();
    };
    let index = p
        .tab_ids
        .last()
        .and_then(|l| w.tab_ids.iter().position(|x| x == l))
        .map_or(0, |i| i + 1);
    let options = NewTabOptions {
        profile_id: Some(p.profile_id.clone()),
        index: Some(Number(index as f64)),
        ..Default::default()
    };
    let (mut next, tab_id) = with_new_tab(std::mem::take(s), &p.window_id, &options);
    let group = TabGroup {
        id: new_id("g"),
        window_id: p.window_id.clone(),
        profile_id: p.profile_id.clone(),
        pinned: p.pinned,
        tab_ids: vec![tab_id],
        created_at: Number(now()),
        parent_id: Some(parent_id.to_owned()),
        ..Default::default()
    };
    let id = group.id.clone();
    let mut groups = next.groups.clone();
    groups.insert(
        parent_id.to_owned(),
        TabGroup {
            collapsed: false,
            ..p.clone()
        },
    );
    groups.insert(id.clone(), group);
    with_groups_placed(&mut next, &p.window_id, nest_groups(&groups));
    *s = next;
    id
}

#[cfg(test)]
mod tests {
    use super::super::nesting::tests::{group, map};
    use super::*;
    use crate::browser::make_tab;

    fn browser(order: &[&str], groups: Vec<TabGroup>) -> BrowserState {
        let mut s = BrowserState::default();
        for id in order {
            s.tabs.insert(
                (*id).into(),
                make_tab((*id).into(), "w", "p", "https://a.test/", None, 0.0),
            );
        }
        let w = BrowserWindow {
            id: "w".into(),
            profile_id: "p".into(),
            tab_ids: order.iter().map(|t| (*t).into()).collect(),
            ..Default::default()
        };
        s.windows.insert("w".into(), w);
        s.groups = map(groups);
        s
    }

    #[test]
    fn added_tabs_join_the_group_run() {
        let mut s = browser(&["1", "2", "3"], vec![group("g", &["1"], None, 1.0)]);
        add_tabs_to_group(&mut s, "g", &["3".into()]);
        assert_eq!(s.windows["w"].tab_ids, ["1", "3", "2"]);
        assert_eq!(s.groups["g"].tab_ids, ["1", "3"]);
        remove_tabs_from_group(&mut s, &["1".into()]);
        assert_eq!(s.windows["w"].tab_ids, ["3", "1", "2"]);
        assert_eq!(s.groups["g"].tab_ids, ["3"]);
    }

    #[test]
    fn ungroup_keeps_the_children_under_the_grandparent() {
        let mut s = browser(
            &["1", "2"],
            vec![
                group("a", &["1", "2"], None, 1.0),
                group("b", &["1", "2"], Some("a"), 2.0),
                group("c", &["2"], Some("b"), 3.0),
            ],
        );
        ungroup(&mut s, "b");
        assert_eq!(s.groups["c"].parent_id.as_deref(), Some("a"));
        assert!(!s.groups.contains_key("b"));
    }

    #[test]
    fn leaving_drops_an_emptied_group() {
        let g = map(vec![
            group("a", &["1"], None, 1.0),
            group("b", &["2", "3"], None, 2.0),
        ]);
        let out = leave_groups(&g, &HashSet::from(["1".to_owned(), "2".to_owned()]), None);
        assert!(!out.contains_key("a"));
        assert_eq!(out["b"].tab_ids, ["3"]);
    }

    #[test]
    fn sections_put_pinned_groups_before_open_tabs() {
        let mut pinned = group("g", &["2"], None, 1.0);
        pinned.pinned = true;
        let s = browser(&["1", "2"], vec![pinned]);
        assert_eq!(
            order_sections(vec!["1".into(), "2".into()], &s.tabs, &s.groups),
            ["2", "1"]
        );
    }
}
