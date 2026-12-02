// Ported from ardia apps/browser/src/state/pins/placing.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placing tabs: pin or unpin them, move them into a group or before a tab, and keep sections in order.
//!
//! Changes from Ardia:
//! - `placing` changes the state in place, and leaves it as it was when Ardia returns `s` unchanged.
//! - `pinTabs` (the store method in `organize.ts`) is here too, beside the function it calls.
//! - `groupingOnto` waits for its callers in the drag slice.

use std::collections::{HashMap, HashSet};

use super::TabPlacement;
use super::choices::{Marks, mark_pinned};
use super::homes::pin_home;
use crate::browser::{
    BrowserState, TabPin, is_incognito_profile, is_pinned_row, pin_key_of, pinned_group_members,
    same_pin,
};
use crate::groups::groups::{insert_all, place_groups};
use crate::groups::nesting::{ancestor_ids, innermost_group_of, nest_groups, reparent};
use crate::groups::{leave_groups, order_sections, sync_group_order};
use crate::splits::splits::{split_of, split_row_head, split_row_panes, with_split_rows};

/// `placing`.
pub fn placing(s: &mut BrowserState, ids: &[String], p: &TabPlacement) {
    let Some(first) = ids.first().and_then(|id| s.tabs.get(id)) else {
        return;
    };
    let Some(w) = s.windows.get(&first.window_id).cloned() else {
        return;
    };
    let profile_id = first.profile_id.clone();
    let order: HashMap<&str, usize> = w
        .tab_ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut moving: Vec<String> = Vec::new();
    for id in with_split_rows(&s.tabs, &s.splits, ids) {
        let fits = s
            .tabs
            .get(&id)
            .is_some_and(|t| t.window_id == w.id && t.profile_id == profile_id);
        if fits && !moving.contains(&id) {
            moving.push(id);
        }
    }
    moving.sort_by_key(|id| order.get(id.as_str()).copied().unwrap_or(usize::MAX));
    if moving.is_empty() {
        return;
    }
    let paired: HashSet<&String> = moving
        .iter()
        .filter(|id| split_row_panes(&s.tabs, split_of(&s.splits, Some(id))).contains(id))
        .collect();
    let target = (!p.pinned)
        .then(|| p.group_id.as_ref().and_then(|g| s.groups.get(g)))
        .flatten()
        .cloned();
    if target
        .as_ref()
        .is_some_and(|g| g.window_id != w.id || g.profile_id != profile_id)
    {
        return;
    }
    let moving_set: HashSet<String> = moving.iter().cloned().collect();

    let mut tabs = s.tabs.clone();
    let pinned_group_of = |id: &str| {
        innermost_group_of(&s.groups, id)
            .filter(|g| g.pinned)
            .map(|g| g.id.clone())
    };
    let into_pinned_group = target.as_ref().filter(|g| g.pinned).map(|g| g.id.clone());
    for id in &moving {
        let t = s.tabs[id].clone();
        let flips = t.pin.is_some() != p.pinned;
        let row = p.pinned && (paired.contains(id) || p.row.unwrap_or(is_pinned_row(Some(&t))));
        let folder = if p.pinned && !row {
            match &p.tile_folder {
                None => match &t.pin {
                    Some(TabPin::Tile { folder }) => folder.clone(),
                    _ => None,
                },
                Some(f) => Some(f.clone()),
            }
        } else {
            None
        };
        let pin = match (p.pinned, row) {
            (false, _) => None,
            (true, true) => Some(TabPin::Row),
            (true, false) => Some(TabPin::Tile { folder }),
        };
        if flips || !same_pin(t.pin.as_ref(), pin.as_ref()) {
            let tab = tabs.get_mut(id).expect("moving tab");
            tab.pin = pin;
            if flips {
                tab.pinned_url = pin_home(
                    t.pinned_url.as_deref(),
                    &t.url,
                    p.pinned || into_pinned_group.is_some(),
                );
            }
        }
        let placed = flips || (!p.pinned && pinned_group_of(id) != into_pinned_group);
        if placed || is_pinned_row(Some(&t)) != row {
            let key = pin_key_of(&t.id, t.pin_key.as_deref()).to_owned();
            let entry = s.pin_sync.get(&t.profile_id).and_then(|m| m.get(&key));
            if placed && entry.is_some_and(|e| e.g.is_some()) {
                s.pin_sync
                    .get_mut(&t.profile_id)
                    .expect("entry seen")
                    .insert(key.clone(), Default::default());
            }
            if (p.pinned || into_pinned_group.is_some()) && !is_incognito_profile(&t.profile_id) {
                let keys = [key];
                let marks = Marks {
                    tabs: if p.pinned { &keys } else { &[] },
                    placed: if placed { &keys } else { &[] },
                    ..Marks::default()
                };
                mark_pinned(&mut s.pin_choices, &t.profile_id, marks);
            }
        }
    }
    let mut rest: Vec<String> = w
        .tab_ids
        .iter()
        .filter(|id| !moving_set.contains(*id))
        .cloned()
        .collect();
    let index_in = |rest: &[String], id: &str| rest.iter().position(|x| x == id);
    let at = if let Some(before) = p.before_id.as_ref().filter(|b| rest.contains(b)) {
        let head = split_row_head(&s.tabs, &s.splits, &rest, before);
        index_in(&rest, &head).unwrap_or(rest.len())
    } else if let Some(target) = &target {
        let kept: Vec<&String> = target
            .tab_ids
            .iter()
            .filter(|id| !moving_set.contains(*id))
            .collect();
        match kept.last() {
            Some(last) => index_in(&rest, last).map_or(0, |i| i + 1),
            None => target
                .tab_ids
                .first()
                .and_then(|id| order.get(id.as_str()))
                .map_or(rest.len(), |&i| i.min(rest.len())),
        }
    } else if p.pinned {
        let to_row = is_pinned_row(tabs.get(&moving[0]));
        let pinned_group =
            (to_row && p.last == Some(true)).then(|| pinned_group_members(&s.groups));
        rest.iter().enumerate().fold(0, |last, (i, id)| {
            let t = tabs.get(id);
            let pinned_here = t.is_some_and(|t| t.pin.is_some()) && (to_row || !is_pinned_row(t));
            if pinned_here
                || pinned_group
                    .as_ref()
                    .is_some_and(|m| m.contains(id.as_str()))
            {
                i + 1
            } else {
                last
            }
        })
    } else {
        rest.len()
    };
    insert_all(&mut rest, at, moving.clone());

    let mut groups = leave_groups(&s.groups, &moving_set, None);
    if let Some(target) = &target {
        let kept = groups
            .get(&target.id)
            .cloned()
            .unwrap_or_else(|| target.clone());
        let members: HashSet<&String> = kept.tab_ids.iter().chain(&moving).collect();
        let tab_ids = rest
            .iter()
            .filter(|id| members.contains(id))
            .cloned()
            .collect();
        groups.insert(
            target.id.clone(),
            crate::browser::TabGroup { tab_ids, ..kept },
        );
        for a in ancestor_ids(&s.groups, &target.id) {
            if let (false, Some(g)) = (groups.contains_key(&a), s.groups.get(&a)) {
                groups.insert(
                    a,
                    crate::browser::TabGroup {
                        tab_ids: vec![],
                        ..g.clone()
                    },
                );
            }
        }
        groups = reparent(groups, &s.groups);
    }
    let groups = nest_groups(&groups);
    let tab_ids = place_groups(rest, &groups, &w.id);
    let tab_ids = order_sections(tab_ids, &tabs, &groups);
    let window = crate::browser::BrowserWindow { tab_ids, ..w };
    s.groups = sync_group_order(&groups, &window);
    s.tabs = tabs;
    s.windows.insert(window.id.clone(), window);
}

/// `pinTabs` (`organize.ts`): pinned tabs go to the end of their section, unpinned tabs to the top of the list.
pub fn pin_tabs(s: &mut BrowserState, ids: &[String], pinned: bool, row: Option<bool>) {
    let Some(w) = ids
        .first()
        .and_then(|id| s.tabs.get(id))
        .and_then(|t| s.windows.get(&t.window_id))
    else {
        return;
    };
    let members = pinned_group_members(&s.groups);
    let before_id = if pinned {
        None
    } else {
        w.tab_ids
            .iter()
            .find(|id| {
                s.tabs.get(*id).is_some_and(|t| t.pin.is_none())
                    && !members.contains(id.as_str())
                    && !ids.contains(id)
            })
            .cloned()
    };
    let p = TabPlacement {
        pinned,
        row,
        before_id,
        ..TabPlacement::default()
    };
    placing(s, ids, &p);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{BrowserWindow, Tab};

    fn browser(ids: &[&str]) -> BrowserState {
        let mut s = BrowserState::default();
        for id in ids {
            let t = Tab {
                id: (*id).into(),
                window_id: "w".into(),
                profile_id: "p".into(),
                url: format!("https://{id}.test/"),
                ..Tab::default()
            };
            s.tabs.insert((*id).into(), t);
        }
        let tab_ids = ids.iter().map(|id| (*id).to_owned()).collect();
        let w = BrowserWindow {
            id: "w".into(),
            profile_id: "p".into(),
            tab_ids,
            ..BrowserWindow::default()
        };
        s.windows.insert("w".into(), w);
        s
    }

    #[test]
    fn pinning_moves_a_tab_to_the_end_of_the_pinned_section_and_marks_the_choice() {
        let mut s = browser(&["a", "b", "c"]);
        pin_tabs(&mut s, &["a".into()], true, None);
        pin_tabs(&mut s, &["c".into()], true, None);
        assert_eq!(s.windows["w"].tab_ids, ["a", "c", "b"]);
        assert_eq!(s.tabs["c"].pin, Some(TabPin::Tile { folder: None }));
        assert_eq!(s.tabs["c"].pinned_url.as_deref(), Some("https://c.test/"));
        assert!(s.pin_choices["p"].contains_key("c"));
        assert!(s.pin_choices["p"].contains_key("place:c"));
    }

    #[test]
    fn unpinning_puts_the_tab_first_among_the_unpinned_tabs() {
        let mut s = browser(&["a", "b", "c"]);
        pin_tabs(&mut s, &["a".into(), "b".into()], true, Some(true));
        assert_eq!(s.tabs["b"].pin, Some(TabPin::Row));
        pin_tabs(&mut s, &["b".into()], false, None);
        assert_eq!(s.windows["w"].tab_ids, ["a", "b", "c"]);
        assert_eq!(s.tabs["b"].pin, None);
        assert_eq!(s.tabs["b"].pinned_url, None);
    }
}
