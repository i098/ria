// Ported from ardia apps/browser/src/state/bookmarks/bookmarks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The data, the requests and the view state of the bookmark dialogs.
//!
//! Changes from Ardia:
//! - The stores (`state/bookmarks`, `state/browser`, `state/settings`) are not ported yet. The dialogs read them
//!   through [`BookmarkDialogSource`] and post their changes as [`BookmarkDialogAction`]s. [`PlaceholderDialogs`]
//!   applies them to the bookmarks fixture of the bar (`crate::bookmarks::bar::source`), so a save shows in the bar.
//! - `bookmarkAncestors` and `folderChildren` (`bookmarks.ts:153-176`) are here, with the folder rows of
//!   `FolderTree.tsx:12-37`.
//! - The open dialog (`useBookmarkDialog`, `useBookmarkEditor`) and its fields are [`DialogUi`], one field of the
//!   window's `Ui`, because a Rune text field edits a `TextEdit` of the state.

use std::collections::BTreeSet;

use ria_core::omnibox::omnibox::{is_javascript_url, resolve_input};
use ria_core::search::engines::BUILT_IN_ENGINES;
use ria_state::browser::{BookmarkNode, Bookmarks};
use rune::TextEdit;

use crate::bookmarks::bar::source::{self as bar, OTHER_ROOT, Roots, node_id};
use crate::host::{STRIP_HEIGHT, TOOLBAR_HEIGHT};
use crate::ui::theme::layout;

/// `MAX_DEPTH` (`bookmarks.ts:67`).
const MAX_DEPTH: usize = 64;

/// A tab that the batch form saves (`BookmarkDialogState.tabs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabLink {
    pub title: String,
    pub url: String,
}

/// Which dialog shows: `BookmarkDialogState` (`kind` page or allTabs) or `EditorState` (`state/bookmarks/edit.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    /// Bookmark Added: the bookmark that Command-D made for the page.
    Page { bookmark: String },
    /// Bookmark N Tabs.
    AllTabs { tabs: Vec<TabLink> },
    /// Add Bookmark, Edit Bookmark, New Folder or Rename Folder. `bookmark` is `None` for an addition.
    Editor {
        bookmark: Option<String>,
        folder: bool,
        parent: Option<String>,
        index: Option<usize>,
    },
}

/// A change of the dialogs to the stores (`state/bookmarks/actions.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookmarkDialogAction {
    /// `updateBookmark(id, { title, url })`.
    Update {
        id: String,
        title: String,
        url: Option<String>,
    },
    /// `moveBookmark(id, parentId)`: to the end of the folder.
    Move { id: String, parent: String },
    /// `removeBookmark(id)`.
    Remove { id: String },
    /// `addBookmarkTree`: one folder of links.
    AddTree {
        title: String,
        links: Vec<TabLink>,
        parent: Option<String>,
    },
    /// `addBookmarkFolder`.
    AddFolder {
        title: String,
        parent: Option<String>,
        index: Option<usize>,
    },
    /// `addBookmark`.
    AddLink {
        title: String,
        url: String,
        parent: Option<String>,
        index: Option<usize>,
    },
}

/// What places the small dialog: the inputs of `BookmarkDialog.tsx:27-35`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogAnchor {
    /// `useSidebarField() === "top"`: the address field sits in the sidebar.
    pub address_bar: bool,
    pub sidebar_right: bool,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    /// `useSidebarControlsRowIn`: the height of the window controls row above a left sidebar.
    pub controls_row: f32,
    /// `frame.inset`: the top of the toolbar row and the space at the right of the card.
    pub toolbar_top: f32,
    pub card_inset: f32,
    pub dock_gap: f32,
    /// `useToolbarRow().height`.
    pub toolbar_height: f32,
}

/// The data and the changes of the bookmark dialogs. A store replaces [`PlaceholderDialogs`].
pub trait BookmarkDialogSource {
    /// The nodes of the window's profile (`useBookmarks`).
    fn bookmarks(&self) -> Bookmarks;
    /// `currentBookmarkRoots(profileId)`.
    fn roots(&self) -> Option<Roots>;
    /// Where the small dialog sits.
    fn anchor(&self) -> DialogAnchor;
    /// `searchUrlPrefix(currentSettings())`.
    fn search_url_prefix(&self) -> String;
    /// Run a change. An addition returns the id of the new node.
    fn act(&mut self, action: BookmarkDialogAction) -> Option<String>;
}

/// The in-memory store: the bookmarks of the bar fixture and the scaffold geometry of the window.
pub struct PlaceholderDialogs;

impl BookmarkDialogSource for PlaceholderDialogs {
    fn bookmarks(&self) -> Bookmarks {
        bar::with_source(|b| b.bookmarks.clone())
    }

    fn roots(&self) -> Option<Roots> {
        Some(Roots {
            bar: bar::BAR_ROOT.into(),
            other: OTHER_ROOT.into(),
        })
    }

    /// `RIA_BOOKMARK_DIALOG_ANCHOR` picks the sidebar: `left` or `right` puts the address field in it, else the
    /// dialog hangs under the toolbar of the scaffold.
    fn anchor(&self) -> DialogAnchor {
        let side = std::env::var("RIA_BOOKMARK_DIALOG_ANCHOR").unwrap_or_default();
        DialogAnchor {
            address_bar: matches!(side.as_str(), "left" | "right"),
            sidebar_right: side == "right",
            sidebar_open: true,
            sidebar_width: layout::SIDEBAR_WIDTH,
            controls_row: STRIP_HEIGHT,
            toolbar_top: STRIP_HEIGHT,
            card_inset: crate::host::PAD as f32,
            dock_gap: crate::host::GAP as f32,
            toolbar_height: TOOLBAR_HEIGHT,
        }
    }

    fn search_url_prefix(&self) -> String {
        BUILT_IN_ENGINES[0].url.clone()
    }

    fn act(&mut self, action: BookmarkDialogAction) -> Option<String> {
        bar::with_source(|b| apply(&mut b.bookmarks, action))
    }
}

/// Run `body` on the store of the dialogs.
// shortcut: the bar fixture is the store, replace with state/bookmarks when it lands.
pub fn with_source<R>(body: impl FnOnce(&mut dyn BookmarkDialogSource) -> R) -> R {
    body(&mut PlaceholderDialogs)
}

/// Apply `action` to `b` as the actions of `state/bookmarks/actions.ts` do, in memory.
pub fn apply(b: &mut Bookmarks, action: BookmarkDialogAction) -> Option<String> {
    match action {
        BookmarkDialogAction::Update { id, title, url } => update_bookmark(b, &id, title, url),
        BookmarkDialogAction::Move { id, parent } => move_bookmark(b, &id, &parent),
        BookmarkDialogAction::Remove { id } => remove_bookmark(b, id),
        BookmarkDialogAction::AddTree {
            title,
            links,
            parent,
        } => {
            let made = add(b, parent, None, |id, parent| folder(id, parent, title))?;
            for l in links {
                add(b, Some(made.clone()), None, |id, parent| {
                    link(id, parent, l.title, l.url)
                });
            }
            return Some(made);
        }
        BookmarkDialogAction::AddFolder {
            title,
            parent,
            index,
        } => return add(b, parent, index, |id, parent| folder(id, parent, title)),
        BookmarkDialogAction::AddLink {
            title,
            url,
            parent,
            index,
        } => return add(b, parent, index, |id, parent| link(id, parent, title, url)),
    }
    None
}

/// `updateBookmark`: a new title, and a new URL for a link.
fn update_bookmark(b: &mut Bookmarks, id: &str, title: String, url: Option<String>) {
    match b.nodes.get_mut(id) {
        Some(BookmarkNode::Url {
            title: t, url: u, ..
        }) => {
            *t = title;
            if let Some(url) = url {
                *u = url;
            }
        }
        Some(BookmarkNode::Folder { title: t, .. }) => *t = title,
        None => {}
    }
}

/// `moveBookmark` to the end of `parent`. A folder never moves into itself or below itself.
fn move_bookmark(b: &mut Bookmarks, id: &str, parent: &str) {
    if id == parent || ancestors(b, parent).iter().any(|a| a == id) {
        return;
    }
    match b.nodes.get_mut(id) {
        Some(BookmarkNode::Url { parent_id, .. }) => *parent_id = parent.to_owned(),
        Some(BookmarkNode::Folder { parent_id, .. }) => *parent_id = Some(parent.to_owned()),
        None => return,
    }
    detach(b, id);
    attach(b, id, parent, None);
}

/// `removeBookmark`: the node and, for a folder, every node below it.
fn remove_bookmark(b: &mut Bookmarks, id: String) {
    detach(b, &id);
    let mut gone = vec![id];
    while let Some(id) = gone.pop() {
        if let Some(BookmarkNode::Folder { children, .. }) = b.nodes.remove(&id) {
            gone.extend(children);
        }
    }
}

fn folder(id: String, parent: String, title: String) -> BookmarkNode {
    BookmarkNode::Folder {
        id,
        parent_id: Some(parent),
        title,
        children: Vec::new(),
        added_at: Default::default(),
        sync_key: None,
    }
}

fn link(id: String, parent: String, title: String, url: String) -> BookmarkNode {
    BookmarkNode::Url {
        id,
        parent_id: parent,
        title,
        url,
        favicon: None,
        added_at: Default::default(),
        sync_key: None,
    }
}

/// Add the node that `make` builds under `parent`, the bar root when `None`, and return its new id.
fn add(
    b: &mut Bookmarks,
    parent: Option<String>,
    index: Option<usize>,
    make: impl FnOnce(String, String) -> BookmarkNode,
) -> Option<String> {
    let parent = parent.unwrap_or_else(|| bar::BAR_ROOT.into());
    if !matches!(b.nodes.get(&parent), Some(BookmarkNode::Folder { .. })) {
        return None;
    }
    let id = (b.nodes.len()..)
        .map(|n| format!("added-{n}"))
        .find(|id| !b.nodes.contains_key(id))?;
    let node = make(id.clone(), parent.clone());
    b.nodes.insert(id.clone(), node);
    attach(b, &id, &parent, index);
    Some(id)
}

fn detach(b: &mut Bookmarks, id: &str) {
    for node in b.nodes.values_mut() {
        if let BookmarkNode::Folder { children, .. } = node {
            children.retain(|c| c != id);
        }
    }
}

fn attach(b: &mut Bookmarks, id: &str, parent: &str, index: Option<usize>) {
    if let Some(BookmarkNode::Folder { children, .. }) = b.nodes.get_mut(parent) {
        let at = index.unwrap_or(children.len()).min(children.len());
        children.insert(at, id.to_owned());
    }
}

/// The parent id of a node.
pub fn parent_of(b: &Bookmarks, id: &str) -> Option<String> {
    match b.nodes.get(id)? {
        BookmarkNode::Url { parent_id, .. } => Some(parent_id.clone()),
        BookmarkNode::Folder { parent_id, .. } => parent_id.clone(),
    }
}

/// The title of a node.
pub fn title_of(b: &Bookmarks, id: &str) -> Option<String> {
    match b.nodes.get(id)? {
        BookmarkNode::Url { title, .. } | BookmarkNode::Folder { title, .. } => Some(title.clone()),
    }
}

/// `bookmarkAncestors` (`bookmarks.ts:166-176`): the folders above `id`, the nearest first.
pub fn ancestors(b: &Bookmarks, id: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut node = id.to_owned();
    while out.len() < MAX_DEPTH {
        let Some(parent) = parent_of(b, &node) else {
            break;
        };
        if !matches!(b.nodes.get(&parent), Some(BookmarkNode::Folder { .. })) {
            break;
        }
        out.push(parent.clone());
        node = parent;
    }
    out
}

/// The child folders of `id` (`folderChildren` filtered to folders, `FolderTree.tsx:20`).
fn child_folders<'a>(b: &'a Bookmarks, id: &str) -> Vec<&'a str> {
    match b.nodes.get(id) {
        Some(BookmarkNode::Folder { children, .. }) => children
            .iter()
            .filter_map(|c| b.nodes.get(c))
            .filter(|n| matches!(n, BookmarkNode::Folder { .. }))
            .map(node_id)
            .collect(),
        _ => Vec::new(),
    }
}

/// `FolderRow` (`FolderTree.tsx:10`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderRow {
    pub id: String,
    pub title: String,
    pub depth: usize,
    pub has_children: bool,
}

/// `useFolderRows` (`FolderTree.tsx:12-37`): the bar root and the Other Bookmarks root, each with the folders of
/// its expanded folders below it.
pub fn folder_rows(b: &Bookmarks, roots: &Roots, expanded: &BTreeSet<String>) -> Vec<FolderRow> {
    fn walk(
        b: &Bookmarks,
        id: &str,
        depth: usize,
        expanded: &BTreeSet<String>,
        out: &mut Vec<FolderRow>,
    ) {
        let Some(BookmarkNode::Folder { title, .. }) = b.nodes.get(id) else {
            return;
        };
        let sub = child_folders(b, id);
        out.push(FolderRow {
            id: id.to_owned(),
            title: title.clone(),
            depth,
            has_children: !sub.is_empty(),
        });
        if expanded.contains(id) && depth < MAX_DEPTH {
            for c in sub {
                walk(b, c, depth + 1, expanded, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(b, &roots.bar, 0, expanded, &mut out);
    walk(b, &roots.other, 0, expanded, &mut out);
    out
}

/// The folders that open first (`FolderTree.tsx:47-53`): both roots and the ancestors of the selected folder.
pub fn first_expanded(b: &Bookmarks, roots: &Roots, selected: Option<&str>) -> BTreeSet<String> {
    let mut open: BTreeSet<String> = [roots.bar.clone(), roots.other.clone()].into();
    open.extend(selected.map(|id| ancestors(b, id)).unwrap_or_default());
    open
}

/// `bookmarkUrlFrom` (`bookmarklets.ts:10-13`): a bookmarklet stays as typed, other text resolves as the address
/// field resolves it.
pub fn bookmark_url_from(text: &str, search_url_prefix: &str) -> String {
    let typed = text.trim();
    if is_javascript_url(typed) {
        typed.to_owned()
    } else {
        resolve_input(typed, search_url_prefix)
    }
}

/// The open dialog and its fields: `BookmarkDialog.tsx:36-39` and `EditBookmarkDialog.tsx:21-25`.
#[derive(Clone)]
pub struct DialogUi {
    pub form: Option<Form>,
    /// The Name field, or the Folder name field of the batch form.
    pub name: TextEdit,
    pub url: TextEdit,
    /// The selected parent folder.
    pub folder: Option<String>,
    /// The open folders of the picker.
    pub expanded: BTreeSet<String>,
    /// The field of the New Folder prompt while it shows.
    pub prompt: Option<TextEdit>,
}

impl Default for DialogUi {
    /// The fixture form of `RIA_OPEN=bookmark-dialog`: `RIA_BOOKMARK_DIALOG` is `page` (the default), `tabs` or
    /// `edit` (the editor on a link in a nested folder).
    fn default() -> Self {
        let form = match std::env::var("RIA_BOOKMARK_DIALOG").as_deref() {
            Ok("tabs") => Form::AllTabs {
                tabs: crate::provider::Providers::default()
                    .tabs()
                    .tabs_of(1)
                    .into_iter()
                    .map(|t| TabLink {
                        title: t.row.title,
                        url: t.url,
                    })
                    .collect(),
            },
            Ok("edit") => Form::Editor {
                bookmark: Some("hn".into()),
                folder: false,
                parent: None,
                index: None,
            },
            _ => Form::Page {
                bookmark: "gh".into(),
            },
        };
        DialogUi::opened(form)
    }
}

impl DialogUi {
    /// The fields of `form` as it opens, from the store.
    pub fn opened(form: Form) -> DialogUi {
        let (b, roots) = with_source(|s| (s.bookmarks(), s.roots()));
        let node = match &form {
            Form::Page { bookmark } => Some(bookmark.as_str()),
            Form::Editor { bookmark, .. } => bookmark.as_deref(),
            Form::AllTabs { .. } => None,
        };
        let title = node.and_then(|id| title_of(&b, id)).unwrap_or_default();
        let url = match node.and_then(|id| b.nodes.get(id)) {
            Some(BookmarkNode::Url { url, .. }) => url.clone(),
            _ => String::new(),
        };
        let folder = match &form {
            Form::Page { bookmark } => parent_of(&b, bookmark),
            Form::AllTabs { .. } => roots.as_ref().map(|r| r.bar.clone()),
            Form::Editor { parent, .. } => node
                .and_then(|id| parent_of(&b, id))
                .or_else(|| parent.clone())
                .or_else(|| roots.as_ref().map(|r| r.bar.clone())),
        };
        let expanded = roots
            .as_ref()
            .map(|r| first_expanded(&b, r, folder.as_deref()))
            .unwrap_or_default();
        let mut name = TextEdit::new(title);
        // `selectOnFocus`: the whole name is selected as the field takes focus.
        name.anchor = 0;
        DialogUi {
            form: Some(form),
            name,
            url: TextEdit::new(url),
            folder,
            expanded,
            prompt: None,
        }
    }

    /// Select `id` and open its hidden ancestors (`FolderTree.tsx:55-59`).
    pub fn select(&mut self, b: &Bookmarks, id: String) {
        self.expanded.extend(ancestors(b, &id));
        self.folder = Some(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Bookmarks, Roots) {
        let b = bar::PlaceholderBar::filled().bookmarks;
        let roots = Roots {
            bar: bar::BAR_ROOT.into(),
            other: OTHER_ROOT.into(),
        };
        (b, roots)
    }

    #[test]
    fn rows_list_both_roots_and_open_only_expanded_folders() {
        let (b, roots) = fixture();
        let open = first_expanded(&b, &roots, Some("reading"));
        let rows = folder_rows(&b, &roots, &open);
        let shown: Vec<_> = rows.iter().map(|r| (r.id.as_str(), r.depth)).collect();
        assert_eq!(
            shown,
            [
                ("bar", 0),
                ("work", 1),
                ("reading", 2),
                ("news", 1),
                ("other", 0)
            ]
        );
        assert!(rows[1].has_children && !rows[2].has_children && !rows[4].has_children);
        let closed = folder_rows(&b, &roots, &BTreeSet::new());
        assert_eq!(closed.len(), 2);
    }

    #[test]
    fn a_folder_never_moves_below_itself_and_remove_drops_the_subtree() {
        let (mut b, _) = fixture();
        apply(
            &mut b,
            BookmarkDialogAction::Move {
                id: "work".into(),
                parent: "reading".into(),
            },
        );
        assert_eq!(parent_of(&b, "work").as_deref(), Some("bar"));
        apply(&mut b, BookmarkDialogAction::Remove { id: "work".into() });
        assert!(!b.nodes.contains_key("hn") && !b.nodes.contains_key("reading"));
    }

    #[test]
    fn add_tree_makes_one_folder_of_links() {
        let (mut b, _) = fixture();
        let links = vec![TabLink {
            title: "A".into(),
            url: "https://a.example".into(),
        }];
        let id = apply(
            &mut b,
            BookmarkDialogAction::AddTree {
                title: "Tabs".into(),
                links,
                parent: Some("other".into()),
            },
        )
        .unwrap();
        assert_eq!(ancestors(&b, &id), ["other"]);
        let Some(BookmarkNode::Folder { children, .. }) = b.nodes.get(&id) else {
            panic!("no folder");
        };
        assert_eq!(children.len(), 1);
    }

    #[test]
    fn bookmark_urls_resolve_except_bookmarklets() {
        let prefix = "https://www.google.com/search?q=%s";
        assert_eq!(
            bookmark_url_from(" javascript:alert(1) ", prefix),
            "javascript:alert(1)"
        );
        assert!(
            bookmark_url_from("rust book", prefix)
                .starts_with("https://www.google.com/search?q=rust")
        );
        assert_eq!(bookmark_url_from("", prefix), "");
    }
}
