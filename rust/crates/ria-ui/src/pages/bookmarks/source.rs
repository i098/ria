// Ported from ardia apps/browser/src/state/bookmarks/bookmarks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the Bookmarks page reads from the stores and what it writes back: `moveBookmarks`, `removeBookmarks`,
//! `restoreBookmarks` and `folderLinks` (`bookmarks.ts:178-322`), with the requests of the page.
//!
//! Changes from Ardia:
//! - The stores (`state/bookmarks`, `state/browser`) are not ported yet. The page reads them through
//!   [`BookmarksPageSource`] and posts its changes as [`BookmarksPageAction`]s. [`PlaceholderBookmarksPage`]
//!   applies them to the bookmarks fixture of the bar (`crate::bookmarks::bar::source`), so the bar, the bookmark
//!   dialogs and the page show one set of bookmarks.
//! - The selection is view state of the page (`BookmarksPageUi`), and Add Page and New Folder open the bookmark
//!   dialogs (`crate::bookmarks::dialogs`), which add to the same fixture; neither is an action here.
//! - `noteBookmarksMoved` (telemetry) is not here: Ria has no telemetry.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};

use ria_state::bookmarks::{OpenMode, RemovedBookmarks, RemovedBookmarksPlacesItem};
use ria_state::browser::{BookmarkNode, Bookmarks};

use crate::bookmarks::bar::source::{self as bar, Roots, children_of};
use crate::bookmarks::dialogs::source::{ancestors, parent_of};

/// A change or a request of the page to the stores (`state/bookmarks/actions.ts`).
#[derive(Clone, Debug, PartialEq)]
pub enum BookmarksPageAction {
    /// `moveBookmarks(ids, parentId, index)`: to the end of the folder when `index` is `None`.
    Move {
        ids: Vec<String>,
        parent: String,
        index: Option<usize>,
    },
    /// `removeBookmarks(ids)`.
    Remove { ids: Vec<String> },
    /// `restoreBookmarks(removed)`: the Undo of the toast.
    Restore(RemovedBookmarks),
    /// `openUrl` / `openLinks` / `openFolder` from the page's window.
    Open { urls: Vec<String>, mode: OpenMode },
    /// A menu choice that the page leaves to a store: `addGroup`, `restoreArc` and `export`.
    Menu { choice: String, ids: Vec<String> },
}

/// The data and the changes of the Bookmarks page. A store replaces [`PlaceholderBookmarksPage`].
pub trait BookmarksPageSource {
    /// The nodes of the tab's profile (`useBookmarks`).
    fn bookmarks(&self) -> Bookmarks;
    /// `useBookmarkRoots(profileId)`.
    fn roots(&self) -> Option<Roots>;
    /// Run a change. A removal returns what it removed, for its Undo.
    fn act(&mut self, action: BookmarksPageAction) -> Option<RemovedBookmarks>;
    /// The requests that no store runs yet, the first first.
    fn log(&self) -> &[BookmarksPageAction];
}

/// The in-memory store: the bookmarks of the bar fixture, and a log of the requests that open or export.
#[derive(Default)]
pub struct PlaceholderBookmarksPage {
    pub log: Vec<BookmarksPageAction>,
}

impl BookmarksPageSource for PlaceholderBookmarksPage {
    fn bookmarks(&self) -> Bookmarks {
        bar::with_source(|b| b.bookmarks.clone())
    }

    fn roots(&self) -> Option<Roots> {
        Some(Roots {
            bar: bar::BAR_ROOT.into(),
            other: bar::OTHER_ROOT.into(),
        })
    }

    fn act(&mut self, action: BookmarksPageAction) -> Option<RemovedBookmarks> {
        match action {
            BookmarksPageAction::Move { ids, parent, index } => {
                bar::with_source(|b| move_bookmarks(&mut b.bookmarks, &ids, &parent, index));
            }
            BookmarksPageAction::Remove { ids } => {
                return Some(bar::with_source(|b| {
                    remove_bookmarks(&mut b.bookmarks, &ids)
                }));
            }
            BookmarksPageAction::Restore(removed) => {
                bar::with_source(|b| restore_bookmarks(&mut b.bookmarks, removed));
            }
            request => self.log.push(request),
        }
        None
    }

    fn log(&self) -> &[BookmarksPageAction] {
        &self.log
    }
}

thread_local! {
    static PAGE: RefCell<PlaceholderBookmarksPage> = RefCell::new(PlaceholderBookmarksPage::default());
}

/// Run `body` on the store of the page.
// shortcut: one in-memory store per UI thread over the bar fixture, replace with state/bookmarks when it lands.
pub fn with_source<R>(body: impl FnOnce(&mut dyn BookmarksPageSource) -> R) -> R {
    PAGE.with(|page| body(&mut *page.borrow_mut()))
}

fn is_folder(b: &Bookmarks, id: &str) -> bool {
    matches!(b.nodes.get(id), Some(BookmarkNode::Folder { .. }))
}

fn set_parent(node: &mut BookmarkNode, parent: &str) {
    match node {
        BookmarkNode::Url { parent_id, .. } => *parent_id = parent.to_owned(),
        BookmarkNode::Folder { parent_id, .. } => *parent_id = Some(parent.to_owned()),
    }
}

/// `subtree` (`bookmarks.ts`): `ids` and every node below them.
fn subtree(b: &Bookmarks, ids: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut stack: Vec<String> = ids.iter().rev().cloned().collect();
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        stack.extend(children_of(b, &id).iter().rev().cloned());
        out.push(id);
    }
    out
}

/// `folderLinks` (`bookmarks.ts:178-180`): the URLs of the links in `folder` and in the folders below it.
pub fn folder_links(b: &Bookmarks, folder: &str) -> Vec<String> {
    subtree(b, &[folder.to_owned()])
        .iter()
        .filter_map(|id| match b.nodes.get(id) {
            Some(BookmarkNode::Url { url, .. }) => Some(url.clone()),
            _ => None,
        })
        .collect()
}

/// `moveBookmarks` (`bookmarks.ts:213-242`): `ids` move together to `parent` at `index`, the end when `None`. A
/// root, a folder above `parent`, and a node whose folder also moves stay where they are.
pub fn move_bookmarks(b: &mut Bookmarks, ids: &[String], parent: &str, index: Option<usize>) {
    if !is_folder(b, parent) {
        return;
    }
    let mut above: HashSet<String> = ancestors(b, parent).into_iter().collect();
    above.insert(parent.to_owned());
    let mut picked: Vec<&String> = Vec::new();
    for id in ids {
        if parent_of(b, id).is_some() && !above.contains(id) && !picked.contains(&id) {
            picked.push(id);
        }
    }
    let moving: Vec<String> = picked
        .iter()
        .filter(|id| !ancestors(b, id).iter().any(|a| picked.contains(&a)))
        .map(|id| (*id).clone())
        .collect();
    if moving.is_empty() {
        return;
    }
    for node in b.nodes.values_mut() {
        if let BookmarkNode::Folder { children, .. } = node {
            children.retain(|c| !moving.contains(c));
        }
    }
    if let Some(BookmarkNode::Folder { children, .. }) = b.nodes.get_mut(parent) {
        let at = index.unwrap_or(children.len()).min(children.len());
        let tail = children.split_off(at);
        children.extend(moving.iter().cloned());
        children.extend(tail);
    }
    for id in &moving {
        if let Some(node) = b.nodes.get_mut(id) {
            set_parent(node, parent);
        }
    }
}

/// `removeBookmarks` (`bookmarks.ts:278-290`): the nodes of `ids` and below them go; the result holds them and
/// the place of each top node, for [`restore_bookmarks`].
pub fn remove_bookmarks(b: &mut Bookmarks, ids: &[String]) -> RemovedBookmarks {
    let removable: Vec<&String> = ids.iter().filter(|id| parent_of(b, id).is_some()).collect();
    let tops: Vec<String> = removable
        .iter()
        .filter(|id| !ancestors(b, id).iter().any(|a| removable.contains(&a)))
        .map(|id| (*id).clone())
        .collect();
    let places = tops
        .iter()
        .map(|id| {
            let parent = parent_of(b, id).unwrap_or_default();
            let index = children_of(b, &parent)
                .iter()
                .position(|c| c == id)
                .unwrap_or(0);
            RemovedBookmarksPlacesItem {
                id: id.clone(),
                parent_id: parent,
                index: (index as f64).into(),
            }
        })
        .collect();
    let gone = subtree(b, &tops);
    let nodes = gone.iter().filter_map(|id| b.nodes.remove(id)).collect();
    for node in b.nodes.values_mut() {
        if let BookmarkNode::Folder { children, .. } = node {
            children.retain(|c| !gone.contains(c));
        }
    }
    RemovedBookmarks { nodes, places }
}

/// `restoreBookmarks` (`bookmarks.ts:292-320`): the removed nodes come back at their places. A node whose folder
/// is gone stays out.
pub fn restore_bookmarks(b: &mut Bookmarks, removed: RemovedBookmarks) {
    for node in removed.nodes {
        let id = match &node {
            BookmarkNode::Url { id, .. } | BookmarkNode::Folder { id, .. } => id.clone(),
        };
        b.nodes.insert(id, node);
    }
    let mut by_parent: BTreeMap<String, Vec<RemovedBookmarksPlacesItem>> = BTreeMap::new();
    for place in removed.places {
        by_parent
            .entry(place.parent_id.clone())
            .or_default()
            .push(place);
    }
    for (parent, mut places) in by_parent {
        let Some(BookmarkNode::Folder { children, .. }) = b.nodes.get_mut(&parent) else {
            for place in &places {
                b.nodes.remove(&place.id);
            }
            continue;
        };
        let staying: Vec<String> = children
            .iter()
            .filter(|c| !places.iter().any(|p| &p.id == *c))
            .cloned()
            .collect();
        places.sort_by(|a, b| a.index.0.total_cmp(&b.index.0));
        let mut next = Vec::with_capacity(staying.len() + places.len());
        let mut kept = staying.into_iter().peekable();
        for place in places {
            while next.len() < place.index.0 as usize && kept.peek().is_some() {
                next.extend(kept.next());
            }
            next.push(place.id);
        }
        next.extend(kept);
        *children = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::bar::source::{BAR_ROOT, PlaceholderBar};

    fn fixture() -> Bookmarks {
        PlaceholderBar::filled().bookmarks
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_group_moves_together_and_never_into_itself() {
        let mut b = fixture();
        move_bookmarks(&mut b, &ids(&["yt", "gh"]), "work", Some(1));
        assert_eq!(
            children_of(&b, "work"),
            ids(&["ria", "yt", "gh", "rune", "reading"])
        );
        assert_eq!(parent_of(&b, "gh").as_deref(), Some("work"));
        let before = b.clone();
        move_bookmarks(&mut b, &ids(&["work"]), "reading", None);
        assert_eq!(b, before, "a folder never moves below itself");
        move_bookmarks(&mut b, &ids(&["work", "ria"]), BAR_ROOT, Some(0));
        assert_eq!(children_of(&b, BAR_ROOT)[0], "work");
        assert_eq!(
            parent_of(&b, "ria").as_deref(),
            Some("work"),
            "it moves with its folder"
        );
    }

    #[test]
    fn undo_puts_removed_rows_back_in_place() {
        let mut b = fixture();
        let before = b.clone();
        let removed = remove_bookmarks(&mut b, &ids(&["spotify", "work", "hn", "gh"]));
        assert_eq!(removed.places.len(), 3, "hn goes with its folder");
        assert!(!b.nodes.contains_key("hn"));
        assert!(!children_of(&b, BAR_ROOT).contains(&"gh".to_owned()));
        restore_bookmarks(&mut b, removed);
        assert_eq!(b, before);
    }

    #[test]
    fn folder_links_reach_nested_folders() {
        let b = fixture();
        assert_eq!(folder_links(&b, "work").len(), 3);
        assert!(folder_links(&b, "news").is_empty());
    }
}
