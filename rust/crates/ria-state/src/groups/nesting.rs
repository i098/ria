// Ported from ardia apps/browser/src/state/groups/groupNesting.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Nested groups: a group's `parentId` names the group that holds it.
//!
//! Changes from Ardia:
//! - A `HashMap` has no insertion order, so [`ordered`] lists groups by `createdAt`, then id, where Ardia walks
//!   `Object.values`.
//! - `depthsIn` and `rootsIn` cache the climb for a render; here [`depth_of`] and [`root_of`] climb each time.
//! - `nestGroups` keeps no `WeakMap` cache: a Rust map has no identity to key it by.

use std::collections::{HashMap, HashSet};

use crate::browser::TabGroup;

pub type Groups = HashMap<String, TabGroup>;

/// The groups in creation order, the order in which Ardia added them to its record.
pub fn ordered(groups: &Groups) -> Vec<&TabGroup> {
    let mut all: Vec<&TabGroup> = groups.values().collect();
    all.sort_by(|a, z| {
        a.created_at
            .0
            .total_cmp(&z.created_at.0)
            .then_with(|| a.id.cmp(&z.id))
    });
    all
}

/// `reparent`: a group whose parent is gone moves up to the nearest ancestor that `next` still has.
pub fn reparent(mut next: Groups, was: &Groups) -> Groups {
    let orphans: Vec<(String, String)> = next
        .values()
        .filter_map(|g| {
            g.parent_id
                .as_ref()
                .filter(|p| !next.contains_key(*p))
                .map(|p| (g.id.clone(), p.clone()))
        })
        .collect();
    for (id, parent) in orphans {
        let mut seen = HashSet::new();
        let mut up = was.get(&parent).and_then(|g| g.parent_id.clone());
        while let Some(u) = up
            .clone()
            .filter(|u| !next.contains_key(u) && seen.insert(u.clone()))
        {
            up = was.get(&u).and_then(|g| g.parent_id.clone());
        }
        next.get_mut(&id).expect("orphan is in next").parent_id =
            up.filter(|u| next.contains_key(u));
    }
    next
}

/// `ancestorIds`: the parent, its parent, and so on, nearest first.
pub fn ancestor_ids(groups: &Groups, id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut g = groups.get(id);
    while let Some(p) = g
        .and_then(|g| g.parent_id.as_ref())
        .filter(|p| groups.contains_key(*p) && !out.contains(p))
    {
        out.push(p.clone());
        g = groups.get(p);
    }
    out
}

/// `depthOf`.
pub fn depth_of(groups: &Groups, id: &str) -> usize {
    ancestor_ids(groups, id).len()
}

/// `rootOf`.
pub fn root_of<'a>(groups: &'a Groups, id: &str) -> Option<&'a TabGroup> {
    let top = ancestor_ids(groups, id).pop();
    groups.get(top.as_deref().unwrap_or(id))
}

/// `descendantIds`: every group below `id`, depth first.
pub fn descendant_ids(groups: &Groups, id: &str) -> Vec<String> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for g in ordered(groups) {
        if let Some(p) = &g.parent_id {
            children.entry(p).or_default().push(&g.id);
        }
    }
    let mut seen: HashSet<&str> = HashSet::from([id]);
    let mut out = Vec::new();
    let mut stack: Vec<&str> = children
        .get(id)
        .into_iter()
        .flatten()
        .rev()
        .copied()
        .collect();
    while let Some(child) = stack.pop() {
        if !seen.insert(child) {
            continue;
        }
        out.push(child.to_owned());
        stack.extend(children.get(child).into_iter().flatten().rev().copied());
    }
    out
}

/// `commonGroup`: the deepest group that holds every tab of `ids`.
pub fn common_group<'a>(groups: &'a Groups, ids: &[&str]) -> Option<&'a TabGroup> {
    let mut best = None;
    let mut best_depth = -1;
    for g in ordered(groups) {
        if !ids.iter().all(|id| g.tab_ids.iter().any(|t| t == id)) {
            continue;
        }
        let depth = if g.parent_id.is_some() {
            depth_of(groups, &g.id) as i64
        } else {
            0
        };
        if depth > best_depth {
            best = Some(g);
            best_depth = depth;
        }
    }
    best
}

/// `innermostGroupOf`.
pub fn innermost_group_of<'a>(groups: &'a Groups, tab_id: &str) -> Option<&'a TabGroup> {
    common_group(groups, &[tab_id])
}

/// `groupPath`: the root first, `id` last.
pub fn group_path(groups: &Groups, id: &str) -> Vec<String> {
    let mut path = ancestor_ids(groups, id);
    path.reverse();
    path.push(id.to_owned());
    path
}

/// `canNest`.
pub fn can_nest(groups: &Groups, group_id: &str, parent_id: &str) -> bool {
    let (Some(g), Some(p)) = (groups.get(group_id), groups.get(parent_id)) else {
        return false;
    };
    if group_id == parent_id || g.window_id != p.window_id || g.profile_id != p.profile_id {
        return false;
    }
    !ancestor_ids(groups, parent_id)
        .iter()
        .any(|a| a == group_id)
}

/// `lineage` of groupNesting.ts: the depth of each group, and whether a parent link closes a loop.
struct Lineage<'a> {
    groups: &'a Groups,
    walk_of: HashMap<String, u32>,
    index_of: HashMap<String, usize>,
    size_of: HashMap<String, usize>,
    walks: u32,
}

impl<'a> Lineage<'a> {
    fn new(groups: &'a Groups) -> Self {
        Lineage {
            groups,
            walk_of: HashMap::new(),
            index_of: HashMap::new(),
            size_of: HashMap::new(),
            walks: 0,
        }
    }

    fn visit(&mut self, id: &str) {
        if self.size_of.contains_key(id) {
            return;
        }
        self.walks += 1;
        let walk = self.walks;
        let mut chain: Vec<String> = Vec::new();
        let mut at = Some(id.to_owned());
        while let Some(a) = at.clone() {
            let Some(g) = self.groups.get(&a) else { break };
            if self.size_of.contains_key(&a) || self.walk_of.get(&a) == Some(&walk) {
                break;
            }
            self.walk_of.insert(a.clone(), walk);
            self.index_of.insert(a.clone(), chain.len());
            chain.push(a);
            at = g.parent_id.clone();
        }
        let base = at
            .and_then(|a| self.size_of.get(&a).map(|n| n + 1))
            .unwrap_or(0);
        for (i, a) in chain.into_iter().rev().enumerate() {
            self.size_of.insert(a, base + i);
        }
    }

    fn depth(&mut self, id: &str) -> usize {
        self.visit(id);
        self.size_of.get(id).copied().unwrap_or(0)
    }

    fn closes_loop(&mut self, id: &str, parent_id: &str) -> bool {
        self.visit(parent_id);
        let same =
            self.walk_of.contains_key(id) && self.walk_of.get(id) == self.walk_of.get(parent_id);
        same && self.index_of[id] > self.index_of[parent_id]
    }

    fn above(&self, id: &str) -> HashSet<String> {
        let mut out = HashSet::new();
        let mut at = self.groups.get(id).and_then(|g| g.parent_id.clone());
        while let Some(a) =
            at.filter(|a| self.groups.contains_key(a) && a != id && !out.contains(a))
        {
            at = self.groups[&a].parent_id.clone();
            out.insert(a);
        }
        out
    }
}

/// `nestGroups`: drops broken parent links, gives each parent its children's tabs and its pinned mark, keeps a tab
/// in one branch only, and removes the groups that this emptied.
pub fn nest_groups(groups: &Groups) -> Groups {
    if !groups.values().any(|g| g.parent_id.is_some()) {
        return groups.clone();
    }
    let mut next = groups.clone();
    let mut before = Lineage::new(groups);
    for g in ordered(groups) {
        let Some(pid) = &g.parent_id else { continue };
        let broken = groups.get(pid).is_none_or(|p| {
            p.window_id != g.window_id
                || p.profile_id != g.profile_id
                || before.closes_loop(&g.id, pid)
        });
        if broken {
            next.get_mut(&g.id).expect("listed").parent_id = None;
        }
    }
    let linked = next.clone();
    let mut ancestors = Lineage::new(&linked);
    let mut by_depth: Vec<(String, usize)> = ordered(&linked)
        .into_iter()
        .filter(|g| g.parent_id.is_some())
        .map(|g| (g.id.clone(), 0))
        .collect();
    for entry in &mut by_depth {
        entry.1 = ancestors.depth(&entry.0);
    }
    by_depth.sort_by_key(|e| std::cmp::Reverse(e.1));
    for (id, _) in &by_depth {
        let g = next[id].clone();
        let p = next
            .get_mut(g.parent_id.as_ref().expect("filtered"))
            .expect("link kept");
        let has: HashSet<String> = p.tab_ids.iter().cloned().collect();
        p.tab_ids
            .extend(g.tab_ids.into_iter().filter(|t| !has.contains(t)));
    }
    for (id, _) in by_depth.iter().rev() {
        let pinned = next[next[id].parent_id.as_ref().expect("filtered")].pinned;
        next.get_mut(id).expect("listed").pinned = pinned;
    }
    let mut holders: Vec<(String, Vec<String>)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for g in ordered(&next) {
        for t in &g.tab_ids {
            let i = *at.entry(t.clone()).or_insert_with(|| {
                holders.push((t.clone(), Vec::new()));
                holders.len() - 1
            });
            holders[i].1.push(g.id.clone());
        }
    }
    let mut leaving: HashMap<String, HashSet<String>> = HashMap::new();
    for (t, ids) in holders.into_iter().filter(|(_, ids)| ids.len() > 1) {
        let deepest = ids
            .iter()
            .fold(&ids[0], |a, z| {
                if ancestors.depth(z) > ancestors.depth(a) {
                    z
                } else {
                    a
                }
            })
            .clone();
        let chain = ancestors.above(&deepest);
        for id in ids
            .into_iter()
            .filter(|id| *id != deepest && !chain.contains(id))
        {
            leaving.entry(id).or_default().insert(t.clone());
        }
    }
    for (id, gone) in leaving {
        next.get_mut(&id)
            .expect("holder")
            .tab_ids
            .retain(|x| !gone.contains(x));
    }
    let emptied: Vec<String> = next
        .values()
        .filter(|g| {
            g.tab_ids.is_empty() && groups.get(&g.id).is_some_and(|was| !was.tab_ids.is_empty())
        })
        .map(|g| g.id.clone())
        .collect();
    if emptied.is_empty() {
        return next;
    }
    let settled = next.clone();
    for id in emptied {
        next.remove(&id);
    }
    reparent(next, &settled)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::kernel::Number;

    pub fn group(id: &str, tabs: &[&str], parent: Option<&str>, at: f64) -> TabGroup {
        TabGroup {
            id: id.into(),
            window_id: "w".into(),
            profile_id: "p".into(),
            tab_ids: tabs.iter().map(|t| (*t).into()).collect(),
            parent_id: parent.map(Into::into),
            created_at: Number(at),
            ..Default::default()
        }
    }

    pub fn map(groups: Vec<TabGroup>) -> Groups {
        groups.into_iter().map(|g| (g.id.clone(), g)).collect()
    }

    #[test]
    fn nesting_gives_the_parent_its_childs_tabs_and_breaks_loops() {
        let mut parent = group("a", &["1"], None, 1.0);
        parent.pinned = true;
        let out = nest_groups(&map(vec![parent, group("b", &["2"], Some("a"), 2.0)]));
        assert_eq!(out["a"].tab_ids, ["1", "2"]);
        assert!(out["b"].pinned);
        let looped = nest_groups(&map(vec![
            group("x", &["1"], Some("y"), 1.0),
            group("y", &["2"], Some("x"), 2.0),
        ]));
        assert_eq!(looped.values().filter(|g| g.parent_id.is_none()).count(), 1);
    }

    #[test]
    fn a_tab_stays_in_one_branch() {
        let g = map(vec![
            group("a", &["1", "2"], None, 1.0),
            group("b", &["1"], Some("a"), 2.0),
            group("c", &["1", "3"], Some("a"), 3.0),
        ]);
        let out = nest_groups(&g);
        assert_eq!(out["b"].tab_ids, ["1"]);
        assert_eq!(out["c"].tab_ids, ["3"]);
        assert_eq!(
            innermost_group_of(&out, "1").map(|g| g.id.as_str()),
            Some("b")
        );
        assert_eq!(descendant_ids(&out, "a"), ["b", "c"]);
    }

    #[test]
    fn reparent_climbs_past_removed_groups() {
        let was = map(vec![
            group("a", &[], None, 1.0),
            group("b", &[], Some("a"), 2.0),
            group("c", &[], Some("b"), 3.0),
        ]);
        let mut next = was.clone();
        next.remove("b");
        assert_eq!(reparent(next, &was)["c"].parent_id.as_deref(), Some("a"));
    }
}
