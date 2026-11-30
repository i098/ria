// Ported from ardia apps/browser/src/state/pins/tabGrouping.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Grouping a tab: the group of a tab, the group that a pin's new tabs gather in, and new groups.
//!
//! Changes from Ardia:
//! - Only `groupOf`, `pinnedChildGroup`, `groupWithOpener`, `joinGroup` and `withGroup` are here; `groupLabel`,
//!   `withRowsGrouped` and the move functions come with the group actions that call them.
//! - `withGroup` returns the group id and changes `s` in place.

use std::collections::HashSet;

use crate::browser::{BrowserState, TabGroup, in_pinned_container, new_id};
use crate::groups::groups::place_block;
use crate::groups::nesting::{ancestor_ids, common_group, innermost_group_of, nest_groups};
use crate::groups::{leave_groups, order_sections, sync_group_order, with_shown_tab};
use crate::kernel::Number;
use crate::splits::splits::{split_of, split_tab_ids_of, with_split_rows};
use crate::tabs::tabs::now;

/// `groupOf`: the innermost group of a tab.
pub fn group_of(s: &BrowserState, tab_id: &str) -> Option<TabGroup> {
    innermost_group_of(&s.groups, tab_id).cloned()
}

/// `pinnedChildGroup`: the group that gathers the tabs opened from pin `opener_id`.
pub fn pinned_child_group(s: &BrowserState, opener_id: &str, profile_id: &str) -> Option<TabGroup> {
    s.groups
        .values()
        .find(|g| {
            g.pinned_opener_id.as_deref() == Some(opener_id)
                && g.profile_id == profile_id
                && !g.tab_ids.is_empty()
        })
        .cloned()
}

/// `groupWithOpener`: puts a new tab in the group of the tab that opened it.
pub fn group_with_opener(
    mut s: BrowserState,
    tab_id: &str,
    opener_id: &str,
    background: bool,
) -> BrowserState {
    let (Some(tab), Some(opener)) = (s.tabs.get(tab_id), s.tabs.get(opener_id)) else {
        return s;
    };
    if opener.window_id != tab.window_id || opener.profile_id != tab.profile_id {
        return s;
    }
    let profile_id = tab.profile_id.clone();
    let creates = background && s.settings.cmd_click_creates_tab_group;
    if in_pinned_container(&s.tabs, &s.groups, opener_id) {
        if let Some(gathered) = pinned_child_group(&s, opener_id, &profile_id) {
            join_group(&mut s, &gathered, tab_id);
        } else if creates {
            with_group(
                &mut s,
                &[tab_id.to_owned()],
                GroupOptions {
                    auto_ungroup: true,
                    pinned_opener_id: Some(opener_id.to_owned()),
                    ..Default::default()
                },
            );
        }
        return s;
    }
    if let Some(existing) = group_of(&s, opener_id) {
        join_group(&mut s, &existing, tab_id);
    } else if creates {
        let mut ids = split_tab_ids_of(split_of(&s.splits, Some(opener_id)))
            .unwrap_or_else(|| vec![opener_id.to_owned()]);
        ids.push(tab_id.to_owned());
        with_group(
            &mut s,
            &ids,
            GroupOptions {
                auto_ungroup: true,
                ..Default::default()
            },
        );
    }
    s
}

fn join_group(s: &mut BrowserState, group: &TabGroup, tab_id: &str) {
    let Some(w) = s.windows.get_mut(&group.window_id) else {
        return;
    };
    let members: HashSet<&str> = group
        .tab_ids
        .iter()
        .map(String::as_str)
        .chain([tab_id])
        .collect();
    let block = w
        .tab_ids
        .iter()
        .filter(|id| members.contains(id.as_str()))
        .cloned()
        .collect();
    w.tab_ids = place_block(&w.tab_ids, block);
    let tab_ids = w
        .tab_ids
        .iter()
        .filter(|id| members.contains(id.as_str()))
        .cloned()
        .collect();
    s.groups.insert(
        group.id.clone(),
        TabGroup {
            tab_ids,
            ..group.clone()
        },
    );
    s.groups = with_shown_tab(&s.groups, tab_id);
}

/// The options of `withGroup`. `parent_id: None` asks for the common group of the tabs, `Some(None)` for no parent.
#[derive(Default)]
pub struct GroupOptions {
    pub name: Option<String>,
    pub pinned: bool,
    pub auto_ungroup: bool,
    pub pinned_opener_id: Option<String>,
    pub parent_id: Option<Option<String>>,
}

/// `withGroup`: makes a new group of `ids` and returns its id, or an empty string when the tabs cannot share one.
pub fn with_group(s: &mut BrowserState, ids: &[String], o: GroupOptions) -> String {
    let tabs: Vec<_> = with_split_rows(&s.tabs, &s.splits, ids)
        .into_iter()
        .filter_map(|id| s.tabs.get(&id))
        .filter(|t| t.pin.is_none())
        .collect();
    let Some(first) = tabs.first() else {
        return String::new();
    };
    if tabs
        .iter()
        .any(|t| t.window_id != first.window_id || t.profile_id != first.profile_id)
    {
        return String::new();
    }
    let (window_id, profile_id) = (first.window_id.clone(), first.profile_id.clone());
    let Some(w) = s.windows.get(&window_id).cloned() else {
        return String::new();
    };
    let members: HashSet<String> = tabs.iter().map(|t| t.id.clone()).collect();
    let container = match &o.parent_id {
        None => {
            let ids: Vec<&str> = members.iter().map(String::as_str).collect();
            common_group(&s.groups, &ids).cloned()
        }
        Some(asked) => asked
            .as_ref()
            .and_then(|a| s.groups.get(a))
            .filter(|a| a.window_id == w.id && a.profile_id == profile_id)
            .cloned(),
    };
    let keep: HashSet<String> = container
        .iter()
        .flat_map(|c| std::iter::once(c.id.clone()).chain(ancestor_ids(&s.groups, &c.id)))
        .collect();
    let block = w
        .tab_ids
        .iter()
        .filter(|id| members.contains(*id))
        .cloned()
        .collect();
    let tab_ids = place_block(&w.tab_ids, block);
    let group = TabGroup {
        id: new_id("g"),
        window_id: w.id.clone(),
        profile_id,
        name: o.name.unwrap_or_default(),
        icon: None,
        color: None,
        collapsed: false,
        pinned: container.as_ref().map_or(o.pinned, |c| c.pinned),
        tab_ids: tab_ids
            .iter()
            .filter(|id| members.contains(*id))
            .cloned()
            .collect(),
        created_at: Number(now()),
        auto_ungroup: o.auto_ungroup.then_some(true),
        pinned_opener_id: o.pinned_opener_id,
        parent_id: container.map(|c| c.id),
        ..Default::default()
    };
    let id = group.id.clone();
    let keep = (!keep.is_empty()).then_some(&keep);
    let mut groups = leave_groups(&s.groups, &members, keep);
    groups.insert(id.clone(), group);
    let groups = nest_groups(&groups);
    let tab_ids = order_sections(
        crate::groups::groups::place_groups(tab_ids, &groups, &w.id),
        &s.tabs,
        &groups,
    );
    let window = crate::browser::BrowserWindow { tab_ids, ..w };
    s.groups = sync_group_order(&groups, &window);
    s.windows.insert(window.id.clone(), window);
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{BrowserWindow, Tab};

    fn browser(ids: &[&str]) -> BrowserState {
        let mut s = BrowserState::default();
        for id in ids {
            s.tabs.insert(
                (*id).into(),
                Tab {
                    id: (*id).into(),
                    window_id: "w".into(),
                    profile_id: "p".into(),
                    ..Default::default()
                },
            );
        }
        s.windows.insert(
            "w".into(),
            BrowserWindow {
                id: "w".into(),
                tab_ids: ids.iter().map(|id| (*id).into()).collect(),
                ..Default::default()
            },
        );
        s
    }

    #[test]
    fn a_background_tab_joins_the_group_of_its_opener() {
        let mut s = browser(&["a", "b", "c"]);
        let g = with_group(&mut s, &["a".into()], GroupOptions::default());
        assert_eq!(s.groups[&g].tab_ids, ["a"]);
        let s = group_with_opener(s, "c", "a", true);
        assert_eq!(s.groups[&g].tab_ids, ["a", "c"]);
        assert_eq!(s.windows["w"].tab_ids, ["a", "c", "b"]);
    }

    #[test]
    fn a_tab_without_a_group_stays_alone_unless_the_setting_asks() {
        let mut s = browser(&["a", "b"]);
        s.settings.cmd_click_creates_tab_group = false;
        let s = group_with_opener(s, "b", "a", true);
        assert!(s.groups.is_empty());
        let mut s = browser(&["a", "b"]);
        s.settings.cmd_click_creates_tab_group = true;
        let s = group_with_opener(s, "b", "a", true);
        let g = s.groups.values().next().expect("a new group");
        assert_eq!(g.tab_ids, ["a", "b"]);
        assert_eq!(g.auto_ungroup, Some(true));
    }
}
