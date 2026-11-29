// Ported from ardia apps/browser/src/state/bookmarks/folderMenus.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The folder menus of a window (`folderMenus.ts`): the open panels, the panel a drag holds, and the data and the
//! actions of the menus.
//!
//! Changes from Ardia:
//! - The stores (`state/bookmarks`, `state/sidebar`, `state/browser`) are not ported yet. The menus read the tree
//!   of the bar fixture ([`PlaceholderBar`]) and post their requests as [`FolderMenuAction`]s through
//!   [`FolderMenuSource`]. [`Fixture`] is the in-memory placeholder: it moves bookmarks and opens links through the
//!   bar fixture, and keeps the other requests in a log.
//! - A window has one Rune state, so the store keeps no `windowId`.
//! - `toggleFolderMenu` has no `TOGGLE_CLOSE_MS` guard. In Ardia the outside press that closes a menu also reaches
//!   the chip under it, which would open the menu again; Rune gives a press to one target only.
//! - The view state of the menus is here too: the window rectangle of the layer, the scroll offset of each list,
//!   the menu that shows the drop line, the active tab, and how far the requests of the bar are read.
//! - `bookmarkDraft` and `hasLinks` (`draftGroups.ts:27-41`) are [`makes_group`]; `overSidebar` (`sidebarEdge.ts`)
//!   is [`over_sidebar`].

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::bookmarks::{OpenAllMode, OpenMode};
use ria_state::browser::{BookmarkNode, Bookmarks, SidebarSide};
use ria_state::shared::url::is_web_page_url;

use crate::bookmarks::bar::source::{
    BookmarkBarAction, BookmarkBarSource, PlaceholderBar, SidebarEdge, children_of, with_source,
};

/// `MenuRect`: `[x, y, width, height]` in window points.
pub type MenuRect = [f32; 4];

/// `FolderMenuPanel`: the children of `parent` from `from` on, below `anchor` at level 0, else beside it. A retained
/// panel is the panel a drag holds: it stays built, hidden and without input, until the drag ends.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderMenuPanel {
    pub key: String,
    pub parent: String,
    pub from: usize,
    pub anchor: MenuRect,
    pub level: usize,
    pub retained: bool,
}

/// `panelKey`: an overflow menu, which starts at a hidden bookmark, has its own key.
pub fn panel_key(parent: &str, from: usize) -> String {
    if from == 0 {
        parent.to_owned()
    } else {
        format!("{parent}+{from}")
    }
}

/// A request of the menus to the stores.
#[derive(Clone, Debug, PartialEq)]
pub enum FolderMenuAction {
    /// `openUrl(url, windowId, mode)`.
    Open { url: String, mode: OpenMode },
    /// `openFolder(parentId, windowId, mode)`: Open All of a folder.
    OpenAll { folder: String, mode: OpenAllMode },
    /// `addFolderToSidebar(parentId, windowId)`.
    AddToSidebar(String),
    /// `moveBookmark`.
    Move {
        id: String,
        parent: String,
        index: usize,
    },
    /// `closeFolderMenus`.
    Close,
}

/// The data and the actions of the folder menus. A store replaces [`Fixture`] with its own implementation.
pub trait FolderMenuSource {
    /// The nodes of the window's profile (`useBookmarks`).
    fn bookmarks(&self) -> &Bookmarks;
    /// `folderLinks(b, folder).length`: the links in the folder and in its subfolders.
    fn link_count(&self, folder: &str) -> usize;
    /// `makesGroup`: the folder can become a sidebar group.
    fn makes_group(&self, folder: &str) -> bool;
    /// Run a request.
    fn act(&mut self, action: FolderMenuAction);
}

/// `folderLinks(b, id).length`.
pub fn link_count(b: &Bookmarks, id: &str) -> usize {
    children_of(b, id)
        .iter()
        .map(|c| match b.nodes.get(c) {
            Some(BookmarkNode::Url { .. }) => 1,
            Some(BookmarkNode::Folder { .. }) => link_count(b, c),
            None => 0,
        })
        .sum()
}

/// `makesGroup` (`bookmarkGroups.ts:30-33`): a folder with a web page link in it or in a subfolder.
pub fn makes_group(b: &Bookmarks, id: &str) -> bool {
    matches!(b.nodes.get(id), Some(BookmarkNode::Folder { .. }))
        && children_of(b, id).iter().any(|c| match b.nodes.get(c) {
            Some(BookmarkNode::Url { url, .. }) => is_web_page_url(url),
            Some(BookmarkNode::Folder { .. }) => makes_group(b, c),
            None => false,
        })
}

/// `overSidebar` (`sidebarEdge.ts`): `x` is over the sidebar.
pub fn over_sidebar(edge: SidebarEdge, x: f32) -> bool {
    match edge.side {
        SidebarSide::Left => x < edge.x,
        SidebarSide::Right => x > edge.x,
    }
}

/// The folder menus of the window (`useFolderMenus`) and their view state.
#[derive(Clone, Debug, Default)]
pub struct FolderMenus {
    pub panels: Vec<FolderMenuPanel>,
    /// The level-0 panel opened under a drag (`sprung`).
    pub sprung: bool,
    /// The key of the panel a drag holds (`held`).
    pub held: Option<String>,
    /// The window rectangle of the layer (`layer`).
    pub layer: Option<MenuRect>,
    /// The scroll offset of each list, by zone key (`scrollY`).
    pub scroll: HashMap<String, f32>,
    /// The zone of the drop spot, when a menu found it: the menu that draws the drop line (`spot.zone`).
    pub spot_zone: Option<String>,
    /// The active tab when the menus last drew.
    pub active_tab: Option<String>,
    /// How many requests of the bar the menus have read.
    pub seen: usize,
    /// The proof scene of `RIA_OPEN=bookmarks-folder-menus` has opened.
    pub seeded: bool,
    /// The requests run so far, the first first.
    pub actions: Vec<FolderMenuAction>,
}

impl FolderMenus {
    /// `folderMenuOpen`.
    pub fn is_open(&self) -> bool {
        self.panels.iter().any(|p| !p.retained)
    }

    /// `openPanelKey`: the key of the shown panel at `level`.
    pub fn open_key(&self, level: usize) -> Option<&str> {
        self.live()
            .find(|p| p.level == level)
            .map(|p| p.key.as_str())
    }

    /// The panels that show.
    pub fn live(&self) -> impl Iterator<Item = &FolderMenuPanel> {
        self.panels.iter().filter(|p| !p.retained)
    }

    /// `keepHeld`: the held panel stays, retained, when the panels change under a drag.
    fn keep_held(&self, mut kept: Vec<FolderMenuPanel>) -> Vec<FolderMenuPanel> {
        let Some(held) = &self.held else {
            return kept;
        };
        if kept.iter().any(|p| &p.key == held) {
            return kept;
        }
        if let Some(p) = self.panels.iter().find(|p| &p.key == held) {
            kept.insert(
                0,
                FolderMenuPanel {
                    retained: true,
                    ..p.clone()
                },
            );
        }
        kept
    }

    /// `openFolderMenu`: open the panel at its level and close the deeper ones. An open panel stays as it is.
    pub fn open(
        &mut self,
        parent: &str,
        from: usize,
        anchor: MenuRect,
        level: usize,
        sprung: bool,
    ) {
        let key = panel_key(parent, from);
        if self.live().any(|p| p.level == level && p.key == key) {
            return;
        }
        let mut kept: Vec<FolderMenuPanel> =
            self.live().filter(|p| p.level < level).cloned().collect();
        kept.push(FolderMenuPanel {
            key,
            parent: parent.to_owned(),
            from,
            anchor,
            level,
            retained: false,
        });
        self.panels = self.keep_held(kept);
        self.sprung = if level == 0 {
            sprung
        } else {
            self.sprung || sprung
        };
    }

    /// `toggleFolderMenu`: a press on the chip of the open root closes the menus, else it opens the root.
    pub fn toggle(&mut self, parent: &str, from: usize, anchor: MenuRect) {
        if self.open_key(0) == Some(panel_key(parent, from).as_str()) {
            self.close();
        } else {
            self.open(parent, from, anchor, 0, false);
        }
    }

    /// `closeMenusAbove`: close the panels deeper than `level`.
    pub fn close_above(&mut self, level: usize) {
        if !self.live().any(|p| p.level > level) {
            return;
        }
        let kept = self.live().filter(|p| p.level <= level).cloned().collect();
        self.panels = self.keep_held(kept);
    }

    /// `closeFolderMenus`: close every panel but the held one.
    pub fn close(&mut self) {
        self.panels = self.keep_held(Vec::new());
        self.sprung = false;
    }

    /// `holdMenuPanel`: a drag holds the panel `key`, or the drag ends and the retained panels go.
    pub fn hold(&mut self, key: Option<String>) {
        if key.is_none() {
            self.panels.retain(|p| !p.retained);
        }
        self.held = key;
    }

    /// Read the requests of the bar that came since the last read: a press on a folder chip toggles its menu, a
    /// hover or a spring opens it, and a drop on the bar closes the menus.
    pub fn read_bar(&mut self, actions: &[BookmarkBarAction]) {
        for action in actions.iter().skip(self.seen) {
            match action {
                BookmarkBarAction::ToggleFolder {
                    parent,
                    from,
                    anchor,
                } => self.toggle(parent, *from, *anchor),
                BookmarkBarAction::OpenFolder {
                    parent,
                    from,
                    anchor,
                    sprung,
                } => self.open(parent, *from, *anchor, 0, *sprung),
                BookmarkBarAction::CloseFolders => self.close(),
                _ => {}
            }
        }
        self.seen = actions.len();
    }

    /// The folder whose menu shows at level 0, as the bar marks its chip.
    pub fn root_folder(&self) -> Option<String> {
        self.live().find(|p| p.level == 0).map(|p| p.parent.clone())
    }
}

/// The placeholder store of the menus: the bar fixture and the folder menus.
pub struct Fixture<'a> {
    pub bar: &'a mut PlaceholderBar,
    pub menus: &'a mut FolderMenus,
}

impl FolderMenuSource for Fixture<'_> {
    fn bookmarks(&self) -> &Bookmarks {
        &self.bar.bookmarks
    }

    fn link_count(&self, folder: &str) -> usize {
        link_count(&self.bar.bookmarks, folder)
    }

    fn makes_group(&self, folder: &str) -> bool {
        makes_group(&self.bar.bookmarks, folder)
    }

    fn act(&mut self, action: FolderMenuAction) {
        match &action {
            FolderMenuAction::Open { url, mode } => self.bar.act(BookmarkBarAction::Open {
                url: url.clone(),
                mode: *mode,
            }),
            FolderMenuAction::Move { id, parent, index } => self.bar.act(BookmarkBarAction::Move {
                id: id.clone(),
                parent: parent.clone(),
                index: *index,
            }),
            FolderMenuAction::Close => {
                self.menus.close();
                self.bar.open_folder = self.menus.root_folder();
            }
            FolderMenuAction::OpenAll { .. } | FolderMenuAction::AddToSidebar(_) => {}
        }
        self.menus.actions.push(action);
    }
}

thread_local! {
    static MENUS: RefCell<FolderMenus> = RefCell::new(FolderMenus::default());
}

/// Run `body` on the folder menus of the UI thread, inside a borrow of the bar fixture: the bar first, then the
/// menus, so the two borrows never cross.
// shortcut: one in-memory store per UI thread, replace with the stores when state/bookmarks lands.
pub fn with_fixture<R>(body: impl FnOnce(&mut Fixture<'_>) -> R) -> R {
    with_source(|bar| with_menus_of(bar, body))
}

/// [`with_fixture`] for a caller that already borrows the bar fixture.
pub fn with_menus_of<R>(bar: &mut PlaceholderBar, body: impl FnOnce(&mut Fixture<'_>) -> R) -> R {
    MENUS.with(|menus| {
        body(&mut Fixture {
            bar,
            menus: &mut menus.borrow_mut(),
        })
    })
}

/// Run `body` on the folder menus alone, for a handler that does not read the bar.
pub fn with_menus<R>(body: impl FnOnce(&mut FolderMenus) -> R) -> R {
    MENUS.with(|menus| body(&mut menus.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: MenuRect = [0.0, 0.0, 10.0, 10.0];

    fn keys(m: &FolderMenus) -> Vec<(usize, &str, bool)> {
        m.panels
            .iter()
            .map(|p| (p.level, p.key.as_str(), p.retained))
            .collect()
    }

    #[test]
    fn a_panel_closes_the_deeper_panels_and_a_toggle_closes_its_root() {
        let mut m = FolderMenus::default();
        m.toggle("work", 0, AT);
        m.open("reading", 0, AT, 1, false);
        m.open("deep", 0, AT, 2, false);
        m.open("other", 0, AT, 1, false);
        assert_eq!(keys(&m), [(0, "work", false), (1, "other", false)]);
        m.toggle("bar", 5, AT);
        assert_eq!(keys(&m), [(0, "bar+5", false)]);
        m.toggle("bar", 5, AT);
        assert!(!m.is_open());
    }

    #[test]
    fn a_held_panel_stays_retained_until_the_drag_ends() {
        let mut m = FolderMenus::default();
        m.open("work", 0, AT, 0, false);
        m.open("reading", 0, AT, 1, false);
        m.hold(Some("reading".into()));
        m.open("news", 0, AT, 0, true);
        assert_eq!(keys(&m), [(1, "reading", true), (0, "news", false)]);
        assert!(m.sprung);
        m.close();
        assert_eq!(keys(&m), [(1, "reading", true)]);
        assert!(!m.is_open());
        m.hold(None);
        assert!(m.panels.is_empty());
    }

    #[test]
    fn the_menus_follow_the_requests_of_the_bar_once() {
        let mut m = FolderMenus::default();
        let toggle = BookmarkBarAction::ToggleFolder {
            parent: "work".into(),
            from: 0,
            anchor: AT,
        };
        m.read_bar(std::slice::from_ref(&toggle));
        m.read_bar(std::slice::from_ref(&toggle));
        assert_eq!(m.root_folder().as_deref(), Some("work"));
        m.read_bar(&[toggle.clone(), BookmarkBarAction::CloseFolders]);
        assert!(!m.is_open());
    }

    #[test]
    fn a_folder_with_web_links_makes_a_group_and_counts_its_links() {
        let b = PlaceholderBar::filled().bookmarks;
        assert_eq!(link_count(&b, "work"), 3);
        assert!(makes_group(&b, "work"));
        assert!(!makes_group(&b, "news"));
        assert!(!makes_group(&b, "gh"));
    }
}
