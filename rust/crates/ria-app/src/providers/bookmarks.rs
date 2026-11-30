// Ported from ardia apps/browser/src/state/bookmarks/engineSync.ts and flatBookmarks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of those files, with changes.

//! The bookmarks store behind the bookmarks bar, the bookmark dialogs, the folder menus and the Bookmarks page
//! (issue #466): the engine's bookmarks of the profile, which Chromium saves in the profile folder, so they stay after
//! a relaunch.
//!
//! The screens edit one tree, the bar fixture of `ria_ui::bookmarks::bar::source`. This store reads the engine tree
//! into it (`bookmarks.tree`), and sends each edit of the screens to the engine as ops (`bookmarks.apply`): it compares
//! the tree with the last tree that the engine gave (the shadow, as `pushTree` does) every [`POLL`].
//!
//! Changes from Ardia:
//! - The screens give no change callback, so the store polls the tree instead of subscribing to the store.
//! - Ardia merges the edits that arrive during a read into the read tree (`applyOps`). Ria keeps the edited tree and
//!   sends it on the next poll; the user's edit wins over an engine change at the same moment.
//! - The ops move each child that is out of place, not the fewest children (`childPlaces`, `longestRising`).
//! - A new node of the screens has an id such as `added-3`; the engine needs a UUID, so the store gives it one
//!   (`bookmarkUuidFor`) and the next read puts the UUID in the tree.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::rc::Rc;
use std::time::Duration;

use ria_host_mac::launch::app_data::AppData;
use ria_host_mac::launch::host_launch;
use ria_state::browser::{BookmarkNode, Bookmarks};
use ria_state::kernel::Number;
use ria_ui::bookmarks::bar::source::{self as bar, BAR_ROOT, OTHER_ROOT, PlaceholderBar};
use ria_ui::provider::{self, Bookmark, Providers, Row};
use serde_json::{Value, json};

/// How often the store compares the screens' tree with the engine's.
const POLL: Duration = Duration::from_millis(500);

/// `ROOT_TITLES` (`bookmarks.ts:65`).
const BAR_TITLE: &str = "Bookmarks Bar";
const OTHER_TITLE: &str = "Other Bookmarks";

pub fn register(data: &AppData, providers: &mut Providers) {
    providers.set_bookmarks(Rc::new(BarRows));
    // shortcut: one bar per UI thread, so every window shows the first window's profile; key the bar by profile
    // when a second profile opens a window.
    if STARTED.replace(true) {
        return;
    }
    bar::set_source(PlaceholderBar::empty());
    let store = Rc::new(Store {
        data: data.clone(),
        shadow: RefCell::default(),
        uuids: RefCell::default(),
        busy: Cell::new(false),
        need_read: Cell::new(true),
    });
    let (changed, profile_dir) = (store.clone(), data.profile_dir().to_owned());
    data.engine().on_event("bookmarks.changed", move |payload| {
        if payload["profile"].as_str() == Some(&profile_dir) {
            changed.need_read.set(true);
            changed.work();
        }
    });
    let watched = store.clone();
    store.call("ac_bookmarks_watch", json!({}), move |_| {
        watched.work();
        poll(watched);
    });
}

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

fn poll(store: Rc<Store>) {
    host_launch::after(POLL, move || {
        store.work();
        poll(store);
    });
}

struct Store {
    data: AppData,
    /// The tree that the engine last gave or took, in engine ids; `None` before the first read.
    shadow: RefCell<Option<Bookmarks>>,
    /// The UUID of each new node of the screens.
    uuids: RefCell<HashMap<String, String>>,
    /// A call is out; the next one waits for its reply.
    busy: Cell<bool>,
    need_read: Cell<bool>,
}

impl Store {
    /// `work`: send the edits of the screens, else read the engine tree when it changed.
    fn work(self: &Rc<Self>) {
        if self.busy.get() {
            return;
        }
        let ops = {
            let shadow = self.shadow.borrow();
            let Some(shadow) = shadow.as_ref() else {
                return self.read();
            };
            let current = bar::with_source(|b| b.bookmarks.clone());
            if current == *shadow {
                Vec::new()
            } else {
                bookmark_ops(shadow, &rekey(&current, &mut self.uuids.borrow_mut()))
            }
        };
        if !ops.is_empty() {
            return self.push(ops);
        }
        if self.need_read.get() {
            self.read();
        }
    }

    /// `pushTree`: send the ops, then read the tree back, which carries the UUIDs of the new nodes.
    fn push(self: &Rc<Self>, ops: Vec<Value>) {
        self.busy.set(true);
        let store = self.clone();
        self.call("ac_bookmarks_apply", json!({ "ops": ops }), move |reply| {
            if let Some(reply) = &reply
                && (reply["skipped"].as_f64() != Some(0.0)
                    || reply["invalid"].as_array().is_some_and(|i| !i.is_empty()))
            {
                eprintln!("[ria] bookmarks.apply: {reply}");
            }
            store.busy.set(false);
            store.need_read.set(true);
            store.work();
        });
    }

    /// `readTree`: put the engine tree in the screens, unless the user edited the tree since the read started.
    fn read(self: &Rc<Self>) {
        self.busy.set(true);
        self.need_read.set(false);
        let before = bar::with_source(|b| b.bookmarks.clone());
        let store = self.clone();
        self.call("ac_bookmarks_tree", json!({}), move |reply| {
            store.busy.set(false);
            let Some(tree) = reply.as_ref().and_then(from_engine) else {
                return;
            };
            if bar::with_source(|b| {
                let same = b.bookmarks == before;
                if same {
                    b.bookmarks = tree.clone();
                }
                same
            }) {
                store.data.redraw();
            }
            *store.shadow.borrow_mut() = Some(tree);
            store.work();
        });
    }

    fn call(&self, name: &str, mut args: Value, done: impl FnOnce(Option<Value>) + 'static) {
        args["profile"] = json!(self.data.profile());
        let label = name.to_owned();
        self.data
            .engine()
            .call(name, self.data.profile_dir(), false, args, move |reply| {
                done(
                    reply
                        .inspect_err(|error| eprintln!("[ria] {label}: {error:?}"))
                        .ok(),
                )
            });
    }
}

/// The `bookmarks.tree` reply as the tree of the screens: the roots are `bar` and `other`, as the engine names them
/// in an op (`flatFromEngine`).
fn from_engine(reply: &Value) -> Option<Bookmarks> {
    let mut b = Bookmarks::default();
    add_engine_node(&mut b, &reply["bar"], BAR_ROOT, None)?;
    add_engine_node(&mut b, &reply["other"], OTHER_ROOT, None)?;
    if let Some(BookmarkNode::Folder { title, .. }) = b.nodes.get_mut(BAR_ROOT) {
        *title = BAR_TITLE.into();
    }
    if let Some(BookmarkNode::Folder { title, .. }) = b.nodes.get_mut(OTHER_ROOT) {
        *title = OTHER_TITLE.into();
    }
    Some(b)
}

fn add_engine_node(b: &mut Bookmarks, node: &Value, id: &str, parent: Option<&str>) -> Option<()> {
    let title = node["t"].as_str().unwrap_or_default().to_owned();
    let added_at = Number(node["a"].as_f64().unwrap_or_default());
    let sync_key = node["key"].as_str().map(str::to_owned);
    let made = if node["k"] == "u" {
        BookmarkNode::Url {
            id: id.into(),
            parent_id: parent?.into(),
            title,
            url: node["u"].as_str().unwrap_or_default().into(),
            favicon: None,
            added_at,
            sync_key,
        }
    } else {
        let kids: Vec<&Value> = node["c"].as_array().into_iter().flatten().collect();
        let children = kids
            .iter()
            .filter_map(|c| c["id"].as_str().map(str::to_owned))
            .collect();
        for kid in kids {
            add_engine_node(b, kid, kid["id"].as_str()?, Some(id))?;
        }
        BookmarkNode::Folder {
            id: id.into(),
            parent_id: parent.map(str::to_owned),
            title,
            children,
            added_at,
            sync_key,
        }
    };
    b.nodes.insert(id.into(), made);
    Some(())
}

fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => matches!(c, '0'..='9' | 'a'..='f'),
        })
}

/// A random version 4 UUID, lowercase as the engine parses it.
fn new_uuid() -> String {
    let (a, b) = (
        RandomState::new().hash_one(0u8),
        RandomState::new().hash_one(1u8),
    );
    let hex = format!("{a:016x}{b:016x}");
    let variant = ["8", "9", "a", "b"][usize::from(hex.as_bytes()[16]) % 4];
    format!(
        "{}-{}-4{}-{variant}{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
}

/// The tree with an engine id on each node: the roots and UUIDs stay, every other id gets its UUID.
fn rekey(b: &Bookmarks, uuids: &mut HashMap<String, String>) -> Bookmarks {
    let mut key = |id: &String| -> String {
        if id == BAR_ROOT || id == OTHER_ROOT || is_uuid(id) {
            id.clone()
        } else {
            uuids.entry(id.clone()).or_insert_with(new_uuid).clone()
        }
    };
    let nodes = b
        .nodes
        .iter()
        .map(|(id, node)| {
            let mut node = node.clone();
            match &mut node {
                BookmarkNode::Url { id, parent_id, .. } => {
                    *id = key(id);
                    *parent_id = key(parent_id);
                }
                BookmarkNode::Folder {
                    id,
                    parent_id,
                    children,
                    ..
                } => {
                    *id = key(id);
                    if let Some(p) = parent_id {
                        *p = key(p);
                    }
                    for c in children {
                        *c = key(c);
                    }
                }
            }
            (key(id), node)
        })
        .collect();
    Bookmarks { nodes }
}

fn children<'a>(b: &'a Bookmarks, id: &str) -> &'a [String] {
    match b.nodes.get(id) {
        Some(BookmarkNode::Folder { children, .. }) => children,
        _ => &[],
    }
}

/// `bookmarkOps`: the ops that turn the engine tree `from` into `to`, both in engine ids. Each op's index is the place
/// among the children after the node leaves its old place, as the engine's `MoveTo` takes it.
fn bookmark_ops(from: &Bookmarks, to: &Bookmarks) -> Vec<Value> {
    // The children of each folder as the engine has them after the ops so far.
    let mut have: HashMap<String, Vec<String>> = HashMap::new();
    let mut parent_of: HashMap<String, String> = HashMap::new();
    for (id, node) in &from.nodes {
        if let BookmarkNode::Folder { children, .. } = node {
            have.insert(id.clone(), children.clone());
            for c in children {
                parent_of.insert(c.clone(), id.clone());
            }
        }
    }
    let mut ops = Vec::new();
    let mut queue = vec![BAR_ROOT.to_owned(), OTHER_ROOT.to_owned()];
    while let Some(folder) = queue.pop() {
        let want = children(to, &folder)
            .iter()
            .filter(|c| to.nodes.contains_key(*c));
        for (index, id) in want.enumerate() {
            let node = &to.nodes[id];
            let (url, title) = match node {
                BookmarkNode::Url { url, title, .. } => (Some(url), title),
                BookmarkNode::Folder { title, .. } => (None, title),
            };
            match parent_of.get(id).cloned() {
                None => {
                    let added_at = match node {
                        BookmarkNode::Url { added_at, .. }
                        | BookmarkNode::Folder { added_at, .. } => added_at.0,
                    };
                    let mut op = json!({
                        "op": "add", "id": id, "k": if url.is_some() { "u" } else { "f" }, "t": title, "a": added_at,
                        "parent": folder, "index": index,
                    });
                    if let Some(url) = url {
                        op["u"] = json!(url);
                    }
                    ops.push(op);
                    if url.is_none() {
                        have.insert(id.clone(), Vec::new());
                    }
                }
                Some(old) => {
                    if old != folder || have[&folder].get(index) != Some(id) {
                        ops.push(
                            json!({ "op": "move", "id": id, "parent": folder, "index": index }),
                        );
                        have.get_mut(&old).unwrap().retain(|c| c != id);
                    } else {
                        // In place.
                        if let Some(op) = update_op(from, id, title, url) {
                            ops.push(op);
                        }
                        if url.is_none() {
                            queue.push(id.clone());
                        }
                        continue;
                    }
                    if let Some(op) = update_op(from, id, title, url) {
                        ops.push(op);
                    }
                }
            }
            let list = have.get_mut(&folder).unwrap();
            list.insert(index.min(list.len()), id.clone());
            parent_of.insert(id.clone(), folder.clone());
            if url.is_none() {
                queue.push(id.clone());
            }
        }
    }
    // A node that `to` drops, unless a dropped folder above it takes it along.
    for id in from.nodes.keys() {
        if to.nodes.contains_key(id) || id == BAR_ROOT || id == OTHER_ROOT {
            continue;
        }
        let mut at = parent_of.get(id);
        let mut under = false;
        while let Some(p) = at {
            if !to.nodes.contains_key(p) {
                under = true;
                break;
            }
            at = parent_of.get(p);
        }
        if !under {
            ops.push(json!({ "op": "remove", "id": id }));
        }
    }
    ops
}

fn update_op(from: &Bookmarks, id: &str, title: &str, url: Option<&String>) -> Option<Value> {
    let (was_title, was_url) = match from.nodes.get(id)? {
        BookmarkNode::Url { title, url, .. } => (title, Some(url)),
        BookmarkNode::Folder { title, .. } => (title, None),
    };
    (was_title != title || (url.is_some() && was_url != url)).then(|| {
        let mut op = json!({ "op": "update", "id": id, "t": title });
        if let Some(url) = url {
            op["u"] = json!(url);
        }
        op
    })
}

/// The `Bookmarks` provider of the window: the bar's tree as a list in display order.
struct BarRows;

impl provider::Bookmarks for BarRows {
    fn bookmarks(&self) -> Vec<Bookmark> {
        let b = bar::with_source(|b| b.bookmarks.clone());
        let mut rows = Vec::new();
        let mut stack: Vec<(String, Option<String>)> = [OTHER_ROOT, BAR_ROOT]
            .iter()
            .flat_map(|root| children(&b, root).iter().rev().map(|c| (c.clone(), None)))
            .collect();
        while let Some((id, folder)) = stack.pop() {
            let Some(node) = b.nodes.get(&id) else {
                continue;
            };
            let (title, url) = match node {
                BookmarkNode::Url { title, url, .. } => (title, url.clone()),
                BookmarkNode::Folder { title, .. } => (title, String::new()),
            };
            rows.push(Bookmark {
                row: Row {
                    id: id.clone(),
                    title: title.clone(),
                    detail: url.clone(),
                },
                url,
                folder,
            });
            stack.extend(
                children(&b, &id)
                    .iter()
                    .rev()
                    .map(|c| (c.clone(), Some(id.clone()))),
            );
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(id: &str, parent: &str, title: &str) -> BookmarkNode {
        BookmarkNode::Url {
            id: id.into(),
            parent_id: parent.into(),
            title: title.into(),
            url: format!("https://{id}.example/"),
            favicon: None,
            added_at: Number(0.0),
            sync_key: None,
        }
    }

    fn folder(id: &str, parent: Option<&str>, children: &[&str]) -> BookmarkNode {
        BookmarkNode::Folder {
            id: id.into(),
            parent_id: parent.map(Into::into),
            title: id.into(),
            children: children.iter().map(|c| (*c).into()).collect(),
            added_at: Number(0.0),
            sync_key: None,
        }
    }

    fn tree(nodes: Vec<BookmarkNode>) -> Bookmarks {
        Bookmarks {
            nodes: nodes
                .into_iter()
                .map(|n| match &n {
                    BookmarkNode::Url { id, .. } | BookmarkNode::Folder { id, .. } => {
                        (id.clone(), n)
                    }
                })
                .collect(),
        }
    }

    /// Apply `ops` as the engine does (`applyOps`), to check that they reach `to`.
    fn apply(b: &Bookmarks, ops: &[Value]) -> Bookmarks {
        let mut kids: HashMap<String, Vec<String>> = b
            .nodes
            .keys()
            .map(|id| (id.clone(), children(b, id).to_vec()))
            .collect();
        let mut out = b.clone();
        let detach = |kids: &mut HashMap<String, Vec<String>>, id: &str| {
            for list in kids.values_mut() {
                list.retain(|c| c != id);
            }
        };
        for op in ops {
            let id = op["id"].as_str().unwrap();
            match op["op"].as_str().unwrap() {
                "remove" => {
                    // The engine removes the whole subtree.
                    detach(&mut kids, id);
                    let mut gone = vec![id.to_owned()];
                    while let Some(g) = gone.pop() {
                        out.nodes.remove(&g);
                        gone.extend(kids.remove(&g).unwrap_or_default());
                    }
                }
                "update" => {
                    if let Some(
                        BookmarkNode::Url { title, .. } | BookmarkNode::Folder { title, .. },
                    ) = out.nodes.get_mut(id)
                    {
                        *title = op["t"].as_str().unwrap().into();
                    }
                }
                kind => {
                    let parent = op["parent"].as_str().unwrap();
                    if kind == "add" {
                        let node = if op["k"] == "u" {
                            link(id, parent, op["t"].as_str().unwrap())
                        } else {
                            folder(id, Some(parent), &[])
                        };
                        out.nodes.insert(id.into(), node);
                        kids.insert(id.into(), Vec::new());
                    } else {
                        detach(&mut kids, id);
                    }
                    let list = kids.get_mut(parent).unwrap();
                    let at = (op["index"].as_u64().unwrap() as usize).min(list.len());
                    list.insert(at, id.into());
                }
            }
        }
        for (id, list) in kids {
            if let Some(BookmarkNode::Folder { children, .. }) = out.nodes.get_mut(&id) {
                *children = list;
            }
        }
        out
    }

    fn shape(b: &Bookmarks, id: &str) -> String {
        let kids = children(b, id);
        if kids.is_empty() && matches!(b.nodes.get(id), Some(BookmarkNode::Url { .. })) {
            return id.into();
        }
        let inner: Vec<String> = kids.iter().map(|c| shape(b, c)).collect();
        format!("{id}[{}]", inner.join(","))
    }

    #[test]
    fn ops_move_add_rename_and_remove_to_reach_the_edited_tree() {
        let from = tree(vec![
            folder("bar", None, &["a", "f", "b"]),
            folder("other", None, &["c"]),
            link("a", "bar", "A"),
            folder("f", Some("bar"), &["d", "e"]),
            link("b", "bar", "B"),
            link("c", "other", "C"),
            link("d", "f", "D"),
            link("e", "f", "E"),
        ]);
        let to = tree(vec![
            folder("bar", None, &["b", "n", "a", "e"]),
            folder("other", None, &[]),
            link("a", "bar", "A2"),
            link("b", "bar", "B"),
            folder("n", Some("bar"), &["c"]),
            link("c", "n", "C"),
            link("e", "bar", "E"),
        ]);
        let ops = bookmark_ops(&from, &to);
        let got = apply(&from, &ops);
        assert_eq!(shape(&got, "bar"), shape(&to, "bar"));
        assert_eq!(shape(&got, "other"), "other[]");
        assert!(matches!(&got.nodes["a"], BookmarkNode::Url { title, .. } if title == "A2"));
        assert!(!got.nodes.contains_key("f") && !got.nodes.contains_key("d"));
        // Removing `f` takes `d` along: one remove op, not two.
        assert_eq!(ops.iter().filter(|o| o["op"] == "remove").count(), 1);
        assert!(bookmark_ops(&to, &to).is_empty());
    }

    #[test]
    fn rekey_gives_new_nodes_one_stable_uuid() {
        let b = tree(vec![
            folder("bar", None, &["added-3"]),
            folder("added-3", Some("bar"), &["dropped-4"]),
            link("dropped-4", "added-3", "D"),
            folder("other", None, &[]),
        ]);
        let mut uuids = HashMap::new();
        let first = rekey(&b, &mut uuids);
        assert_eq!(first, rekey(&b, &mut uuids));
        let new = &children(&first, "bar")[0];
        assert!(is_uuid(new));
        assert!(is_uuid(&children(&first, new)[0]));
        assert!(first.nodes.contains_key("bar") && first.nodes.contains_key("other"));
    }

    #[test]
    fn engine_tree_reads_with_bar_and_other_roots() {
        let reply = json!({
            "bar": { "id": "r1", "k": "f", "t": "x", "a": 1, "c": [
                { "id": "u1", "k": "u", "t": "Ria", "u": "https://ria.example/", "a": 2 },
            ]},
            "other": { "id": "r2", "k": "f", "t": "y", "a": 1, "c": [] },
        });
        let b = from_engine(&reply).unwrap();
        assert_eq!(shape(&b, BAR_ROOT), "bar[u1]");
        assert!(
            matches!(&b.nodes["u1"], BookmarkNode::Url { parent_id, .. } if parent_id == BAR_ROOT)
        );
        assert!(
            matches!(&b.nodes[OTHER_ROOT], BookmarkNode::Folder { title, .. } if title == OTHER_TITLE)
        );
    }
}
