// Ported from ardia apps/browser/src/state/bookmarks/barFit.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The data, the actions and the layout math of the bookmarks bar.
//!
//! Changes from Ardia:
//! - The stores (`state/bookmarks`, `state/settings`, `state/browser`, `state/sidebar`) are not ported yet. The bar
//!   reads them through [`BookmarkBarSource`] and posts its requests as [`BookmarkBarAction`]s. [`PlaceholderBar`]
//!   is the in-memory fixture; it applies moves and drops in memory and saves nothing. Its mode is
//!   `useBookmarksBarMode` (`hooks.ts:21-22`) over the settings of the Settings form, so the bar follows the
//!   Appearance pane and starts hidden (`bookmarksBar: "never"`, `settings.ts:142`). Ria has no private window yet.
//! - `barFit` (`barFit.ts:12-29`), `zoneHitAt`, `roomOffsets`, `moveTarget`, `insertTarget` and `linkTitle`
//!   `dropLineX` (`BookmarksBar.tsx:245-257`) are here, with the bar's view state ([`BarUi`]): the measured
//!   rectangles, the drag, the drop spot and the spring timer. Ardia keeps those in module maps, `useBarDrag` and refs.
//! - A rectangle is `[x, y, w, h]` in window points, as Rune's `on_layout` reports it, not a `MenuRect`.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::bookmarks::OpenMode;
use ria_state::browser::{BookmarkNode, Bookmarks, SidebarSide};
use ria_state::settings::SettingsBookmarksBar;
use rune::{Color, Mods};

use super::tokens::bookmarks_bar::SPRING_OPEN_MS;
use crate::settings::appearance::placeholder::{
    AppearanceSettingsSource, placeholder_appearance_settings,
};

/// The bookmark bar root and the Other Bookmarks root of a profile (`useBookmarkRoots`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roots {
    pub bar: String,
    pub other: String,
}

/// `SidebarEdge` (`sidebarEdge.ts`): the side of the sidebar and the x of its inner edge in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SidebarEdge {
    pub side: SidebarSide,
    pub x: f32,
}

/// What the context menu of the bar opens on (`openBarMenu(windowId, profileId, node)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    /// The bar background (`node` null).
    Bar,
    /// A chip: a link or a folder.
    Node(String),
    /// The Import bookmarks button (`openImportButtonMenu`).
    ImportButton,
}

/// `DropSpot` (`barDrop.ts:4`): a slot between the children of a folder, or into a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropSpot {
    Slot { parent: String, slot: usize },
    Into(String),
}

/// A link of an external drop: its URL and the text that came with it (`DropLinksAtLinksItem`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DroppedLink {
    pub url: String,
    pub text: Option<String>,
}

/// A request of the bar to the stores. The presenters of the folder overlay and of the context menu read the last
/// request of their kind through [`BookmarkBarSource::actions`].
#[derive(Clone, Debug, PartialEq)]
pub enum BookmarkBarAction {
    /// `openUrl(url, windowId, mode)`.
    Open { url: String, mode: OpenMode },
    /// `toggleFolderMenu`: a press on a folder chip, on Other Bookmarks or on More bookmarks.
    ToggleFolder {
        parent: String,
        from: usize,
        anchor: [f32; 4],
    },
    /// `openFolderMenu` at level 0: a hover while a menu is open, or a spring open under a drag (`sprung`).
    OpenFolder {
        parent: String,
        from: usize,
        anchor: [f32; 4],
        sprung: bool,
    },
    /// `openBarMenu` or `openImportButtonMenu`.
    ContextMenu(MenuTarget),
    /// `moveBookmark` at the end of a drag.
    Move {
        id: String,
        parent: String,
        index: usize,
    },
    /// `dropLinksAt`: links dropped from outside the app.
    DropLinks {
        links: Vec<DroppedLink>,
        spot: DropSpot,
    },
    /// `closeFolderMenus` (`barDrag.ts:124`): the folder menus hide, as after a drop on the bar.
    CloseFolders,
}

/// The data and the actions of the bookmarks bar. A store replaces [`PlaceholderBar`] with its own implementation.
pub trait BookmarkBarSource {
    /// The nodes of the window's profile (`useBookmarks`).
    fn bookmarks(&self) -> &Bookmarks;
    /// The roots of the window's profile (`useBookmarkRoots`).
    fn roots(&self) -> Option<Roots>;
    /// `settings.bookmarksBar`.
    fn mode(&self) -> SettingsBookmarksBar;
    /// The URL of the active tab, `None` without a tab; an empty URL is a new tab.
    fn tab_url(&self) -> Option<String>;
    /// `useSidebarEdge`.
    fn sidebar_edge(&self) -> SidebarEdge;
    /// `settings.bookmarksImportDismissed`.
    fn import_dismissed(&self) -> bool;
    /// `useSitePalette(tabId).background`: the site colour of the active tab, `None` for the window's theme.
    fn site_color(&self) -> Option<Color>;
    /// The level-0 folder panel that shows (`useFolderMenus` panels, level 0, not retained).
    fn open_folder(&self) -> Option<String>;
    /// The window asks for the layout placeholder (`BookmarksBar` prop `placeholder`): the bar keeps its height
    /// and draws nothing.
    fn placeholder(&self) -> bool;
    /// Run a request.
    fn act(&mut self, action: BookmarkBarAction);
    /// The requests run so far, the first first.
    fn actions(&self) -> &[BookmarkBarAction];
}

/// The bookmarks bar shows for Always, and for On New Tab Only when the URL of the tab is empty. It is hidden for
/// Never and without a tab (`bookmarksBarShown`, `BookmarksBar.tsx:41-44`).
pub fn bookmarks_bar_shown(mode: SettingsBookmarksBar, tab_url: Option<&str>) -> bool {
    match (mode, tab_url) {
        (_, None) | (SettingsBookmarksBar::Never, _) => false,
        (SettingsBookmarksBar::Always, _) => true,
        (SettingsBookmarksBar::NewTab, Some(url)) => url.is_empty(),
    }
}

/// `openModeFor` (`actions.ts:13-18`): Command or a middle click opens in the background (in front with Shift),
/// Option in a split, Shift in a window, else in the current tab.
pub fn open_mode_for(mods: Mods, middle: bool) -> OpenMode {
    if mods.cmd || middle {
        if mods.shift {
            OpenMode::Foreground
        } else {
            OpenMode::Background
        }
    } else if mods.alt {
        OpenMode::Split
    } else if mods.shift {
        OpenMode::Window
    } else {
        OpenMode::Current
    }
}

/// `BarFit` (`barFit.ts:10`): how many chips mount, how many show before the overflow control, and where each
/// mounted chip starts.
#[derive(Clone, Debug, PartialEq)]
pub struct BarFit {
    pub mounted: usize,
    pub shown: usize,
    pub starts: Vec<f32>,
}

/// `barFit` (`barFit.ts:12-29`). Unmeasured chips count at `min_width`, so a cold bar mounts a bounded number.
pub fn bar_fit(
    ids: &[String],
    width_of: impl Fn(&str) -> Option<f32>,
    room: f32,
    chevron: f32,
    gap: f32,
    min_width: f32,
) -> BarFit {
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    let mut x = 0.0;
    for id in ids {
        if x >= room {
            break;
        }
        let width = width_of(id).unwrap_or(min_width);
        starts.push(x);
        ends.push(x + width);
        x += width + gap;
    }
    let mounted = starts.len();
    if mounted == ids.len() && ends.iter().all(|&end| end <= room) {
        return BarFit {
            mounted,
            shown: mounted,
            starts,
        };
    }
    let limit = room - chevron;
    let shown = ends.iter().take_while(|&&end| end <= limit).count();
    BarFit {
        mounted,
        shown,
        starts,
    }
}

/// A chip as a drop zone sees it (`ZoneItem`, `barDrop.ts:6`).
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneItem {
    pub id: String,
    pub start: f32,
    pub size: f32,
    pub folder: bool,
}

/// `zoneHitAt` (`barDrop.ts:13-24`): the middle half of a folder drops into it, else the slot before the first chip
/// whose middle is past `at`. The dragged chip leaves its room.
pub fn zone_hit_at(items: &[ZoneItem], at: f32, dragged: Option<&str>, gap: f32) -> DropSpot {
    let from = dragged.and_then(|id| items.iter().position(|item| item.id == id));
    let removed = from.map_or(0.0, |f| items[f].size + gap);
    for (i, item) in items.iter().enumerate() {
        if Some(i) == from {
            continue;
        }
        let start = item.start
            - if from.is_some_and(|f| i > f) {
                removed
            } else {
                0.0
            };
        if item.folder && at > start + item.size * 0.25 && at < start + item.size * 0.75 {
            return DropSpot::Into(item.id.clone());
        }
        if at < start + item.size / 2.0 {
            return DropSpot::Slot {
                parent: String::new(),
                slot: i,
            };
        }
    }
    DropSpot::Slot {
        parent: String::new(),
        slot: items.len(),
    }
}

/// `roomOffsets` (`barDrop.ts:26-34`): the chips after the dragged one close its room, the chips from the slot on
/// open `width` for the drop.
pub fn room_offsets(
    ids: &[String],
    dragged: Option<&str>,
    slot: Option<usize>,
    width: f32,
) -> Vec<f32> {
    let from = dragged.and_then(|d| ids.iter().position(|id| id == d));
    (0..ids.len())
        .map(|i| {
            if Some(i) == from {
                return 0.0;
            }
            let pulled = if from.is_some_and(|f| i > f) {
                -width
            } else {
                0.0
            };
            let pushed = if slot.is_some_and(|s| i >= s) {
                width
            } else {
                0.0
            };
            pulled + pushed
        })
        .collect()
}

/// `dropLineX` (`BookmarksBar.tsx:240-252`): the x of the insertion line, half the room before the first chip at
/// or after the slot, else half the room after the last chip before it. `frames` holds each chip's start and width.
pub fn drop_line_x(
    ids: &[String],
    frames: &[(f32, f32)],
    offsets: &[f32],
    dragged: Option<&str>,
    slot: usize,
    room: f32,
) -> f32 {
    let skip = |i: usize| dragged == Some(ids[i].as_str());
    if let Some(i) = (slot..ids.len()).find(|&i| !skip(i)) {
        return frames[i].0 + offsets[i] - room / 2.0;
    }
    if let Some(i) = (0..slot.min(ids.len())).rev().find(|&i| !skip(i)) {
        return frames[i].0 + frames[i].1 + offsets[i] + room / 2.0;
    }
    room / 2.0
}

fn parent_of(node: &BookmarkNode) -> Option<&str> {
    match node {
        BookmarkNode::Url { parent_id, .. } => Some(parent_id.as_str()),
        BookmarkNode::Folder { parent_id, .. } => parent_id.as_deref(),
    }
}

/// The children of a folder node; empty for a link or a missing node.
pub fn children_of<'a>(b: &'a Bookmarks, id: &str) -> &'a [String] {
    match b.nodes.get(id) {
        Some(BookmarkNode::Folder { children, .. }) => children,
        _ => &[],
    }
}

/// `isWithin` (`bookmarks.ts`): `id` is `of` or below it. A drop never puts a node into itself or into its own
/// subtree.
pub fn is_within<'a>(b: &'a Bookmarks, mut id: &'a str, of: &str) -> bool {
    loop {
        if id == of {
            return true;
        }
        match b.nodes.get(id).and_then(parent_of) {
            Some(parent) => id = parent,
            None => return false,
        }
    }
}

/// `moveTarget` (`barDrop.ts:37-48`): where a dragged node lands, or `None` when the drop changes nothing.
pub fn move_target(b: &Bookmarks, id: &str, spot: &DropSpot) -> Option<(String, usize)> {
    let node_parent = parent_of(b.nodes.get(id)?)?;
    let parent = match spot {
        DropSpot::Into(p) | DropSpot::Slot { parent: p, .. } => p,
    };
    let Some(BookmarkNode::Folder { children, .. }) = b.nodes.get(parent) else {
        return None;
    };
    if is_within(b, parent, id) {
        return None;
    }
    match spot {
        DropSpot::Into(_) => (parent != node_parent).then(|| (parent.clone(), children.len())),
        DropSpot::Slot { slot, .. } => slot_target(children, id, node_parent == parent, *slot)
            .map(|index| (parent.clone(), index)),
    }
}

/// The index of a move to `slot` in `children`; `None` when the node is at that slot already (`barDrop.ts:43-47`).
fn slot_target(children: &[String], id: &str, same_parent: bool, slot: usize) -> Option<usize> {
    let from = if same_parent {
        children.iter().position(|c| c == id)
    } else {
        None
    };
    let slot = slot.min(children.len());
    match from {
        Some(f) if slot == f || slot == f + 1 => None,
        Some(f) if slot > f => Some(slot - 1),
        _ => Some(slot),
    }
}

/// `insertTarget` (`barDrop.ts:50-55`): where dropped links go.
pub fn insert_target(b: &Bookmarks, spot: &DropSpot) -> Option<(String, usize)> {
    let parent = match spot {
        DropSpot::Into(p) | DropSpot::Slot { parent: p, .. } => p,
    };
    let Some(BookmarkNode::Folder { children, .. }) = b.nodes.get(parent) else {
        return None;
    };
    Some(match spot {
        DropSpot::Into(_) => (parent.clone(), children.len()),
        DropSpot::Slot { slot, .. } => (parent.clone(), (*slot).min(children.len())),
    })
}

/// `linkTitle` (`barDrop.ts:57-62`): the dropped text when it says more than the URL, else the host without `www.`.
pub fn link_title(url: &str, text: Option<&str>) -> String {
    if let Some(title) = text.map(str::trim).filter(|t| !t.is_empty() && *t != url) {
        return title.to_owned();
    }
    let host = url
        .split_once("://")
        .filter(|(scheme, _)| {
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
        })
        .map(|(_, rest)| {
            let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
            let host = authority.split_once('@').map_or(authority, |(_, h)| h);
            host.split(':').next().unwrap_or("")
        })
        .filter(|host| !host.is_empty());
    match host {
        Some(host) => host.strip_prefix("www.").unwrap_or(host).to_owned(),
        None => url.to_owned(),
    }
}

/// A drag of a chip (`useBarDrag` `source` with the grab of `beginBookmarkDrag`).
#[derive(Clone, Debug, PartialEq)]
pub struct BarDrag {
    pub id: String,
    /// The pointer from the chip's top-left at the press, so a drop preview keeps the grab.
    pub grab: [f32; 2],
    /// The pointer in window points.
    pub at: [f32; 2],
    pub sidebar_edge: SidebarEdge,
}

/// The spring-open timer of the folder under a drag (`armSpring`, `barDrag.ts:69-74`).
#[derive(Clone, Debug, PartialEq)]
pub struct SpringOpen {
    pub folder: String,
    /// The clock when the drag reached the folder. `None` after the folder opened, until the drag reaches it again.
    pub since: Option<f64>,
}

/// The view state of the bar: the measured rectangles, the drag, the drop spot and the spring timer.
#[derive(Clone, Debug, Default)]
pub struct BarUi {
    /// The window rectangle (`[x, y, w, h]`) of each chip, of the bar (`bar`), of the item row (`items`), of More
    /// bookmarks (`overflow`) and of Other Bookmarks (`other`).
    pub rects: HashMap<String, [f32; 4]>,
    pub drag: Option<BarDrag>,
    pub spot: Option<DropSpot>,
    pub spring: Option<SpringOpen>,
    /// The chip whose drag ended in the last run of the handlers. Rune also sends that release as the press of
    /// the chip when the pointer is still on it; the chip ignores that press, and the next view clears this.
    pub drag_release: Option<String>,
    /// The clock of the last frame in seconds, as the owner's poll gives it.
    pub clock: f64,
}

impl BarUi {
    /// A part of the bar reports its window rectangle.
    pub fn report(&mut self, key: &str, rect: [f32; 4]) {
        self.rects.insert(key.to_owned(), rect);
    }

    /// The rectangle a part reported.
    pub fn rect(&self, key: &str) -> Option<[f32; 4]> {
        self.rects.get(key).copied()
    }

    /// The measured width of a chip (`itemWidths`).
    pub fn width_of(&self, id: &str) -> Option<f32> {
        self.rect(id).map(|[_, _, w, _]| w)
    }

    /// `setSpot` with `armSpring`: a drag that reaches a folder starts the timer of that folder.
    pub fn set_spot(&mut self, spot: Option<DropSpot>, now: f64) {
        let folder = match &spot {
            Some(DropSpot::Into(into)) => Some(into.as_str()),
            _ => None,
        };
        if self.spring.as_ref().map(|spring| spring.folder.as_str()) != folder {
            self.spring = folder.map(|folder| SpringOpen {
                folder: folder.to_owned(),
                since: Some(now),
            });
        }
        self.spot = spot;
    }

    /// The spring delay is over for the folder under the drag: the folder to open, once for each visit. The repeat
    /// of Rune lands on the deadline, and the clock of the frames rounds: less than a millisecond short is due.
    pub fn spring_due(&mut self, now: f64) -> Option<String> {
        let since = self.spring.as_ref()?.since?;
        if now - since < spring_open() - 0.001 {
            return None;
        }
        self.spring.as_mut()?.since = None;
        Some(self.spring.as_ref()?.folder.clone())
    }

    /// End a drag: no source, no spot and no spring timer (`finish`).
    pub fn end_drag(&mut self) {
        self.drag = None;
        self.spot = None;
        self.spring = None;
    }

    /// Whether the press of chip `id` opens it: not the press of the release that ended the drag of the chip.
    pub fn takes_press(&mut self, id: &str) -> bool {
        if self.drag_release.as_deref() != Some(id) {
            return true;
        }
        self.drag_release = None;
        false
    }
}

/// `bookmarksBar.springOpenMs`, in seconds on the clock of the UI.
pub fn spring_open() -> f64 {
    f64::from(SPRING_OPEN_MS) / 1000.0
}

/// The fixture of the bar: a profile with links, nested folders, a long title, an icon-only link and a full Other
/// Bookmarks folder. It changes in memory and saves nothing.
#[derive(Clone, Debug)]
pub struct PlaceholderBar {
    pub bookmarks: Bookmarks,
    pub tab_url: Option<String>,
    pub import_dismissed: bool,
    /// The window asks for the layout placeholder: the bar keeps its height and draws nothing.
    pub placeholder: bool,
    pub site_color: Option<Color>,
    pub open_folder: Option<String>,
    pub actions: Vec<BookmarkBarAction>,
    pub ui: BarUi,
}

pub const BAR_ROOT: &str = "bar";
pub const OTHER_ROOT: &str = "other";

fn link(id: &str, parent: &str, title: &str, url: &str) -> BookmarkNode {
    BookmarkNode::Url {
        id: id.into(),
        parent_id: parent.into(),
        title: title.into(),
        url: url.into(),
        favicon: None,
        added_at: Default::default(),
        sync_key: None,
    }
}

fn folder(id: &str, parent: Option<&str>, title: &str, children: &[&str]) -> BookmarkNode {
    BookmarkNode::Folder {
        id: id.into(),
        parent_id: parent.map(Into::into),
        title: title.into(),
        children: children.iter().map(|c| (*c).into()).collect(),
        added_at: Default::default(),
        sync_key: None,
    }
}

impl PlaceholderBar {
    /// The bar with its fixture bookmarks.
    pub fn filled() -> PlaceholderBar {
        let nodes = [
            folder(
                BAR_ROOT,
                None,
                "Bookmarks Bar",
                &[
                    "gh", "work", "yt", "docs", "fig", "news", "rust", "ddg", "spotify",
                ],
            ),
            link("gh", BAR_ROOT, "GitHub", "https://github.com"),
            folder("work", Some(BAR_ROOT), "Work", &["ria", "rune", "reading"]),
            link(
                "ria",
                "work",
                "Ria milestone",
                "https://github.com/i098/ria/milestone/1",
            ),
            link("rune", "work", "Rune", "https://github.com/anomalyco/rune"),
            folder("reading", Some("work"), "Reading", &["hn"]),
            link(
                "hn",
                "reading",
                "Hacker News",
                "https://news.ycombinator.com",
            ),
            link("yt", BAR_ROOT, "", "https://youtube.com"),
            link(
                "docs",
                BAR_ROOT,
                "  Design review notes for the bookmarks bar and the folder menus  ",
                "https://docs.google.com/document/d/1",
            ),
            link("fig", BAR_ROOT, "Figma", "https://figma.com"),
            folder("news", Some(BAR_ROOT), "News", &[]),
            link(
                "rust",
                BAR_ROOT,
                "The Rust Book",
                "https://doc.rust-lang.org/book/",
            ),
            link("ddg", BAR_ROOT, "DuckDuckGo", "https://duckduckgo.com"),
            link("spotify", BAR_ROOT, "Spotify", "https://open.spotify.com"),
            folder(OTHER_ROOT, None, "Other Bookmarks", &["notion"]),
            link("notion", OTHER_ROOT, "Notion", "https://notion.com"),
        ];
        PlaceholderBar {
            bookmarks: Bookmarks {
                nodes: nodes
                    .into_iter()
                    .map(|n| (node_id(&n).to_owned(), n))
                    .collect(),
            },
            tab_url: Some("https://github.com/i098/ria".into()),
            import_dismissed: false,
            placeholder: false,
            site_color: None,
            open_folder: None,
            actions: Vec::new(),
            ui: BarUi::default(),
        }
    }

    /// The same profile with an empty bar and an empty Other Bookmarks.
    pub fn empty() -> PlaceholderBar {
        let mut bar = PlaceholderBar::filled();
        bar.bookmarks
            .nodes
            .retain(|id, _| [BAR_ROOT, OTHER_ROOT].contains(&id.as_str()));
        for root in [BAR_ROOT, OTHER_ROOT] {
            if let Some(BookmarkNode::Folder { children, .. }) = bar.bookmarks.nodes.get_mut(root) {
                children.clear();
            }
        }
        bar
    }

    fn insert(&mut self, id: String, parent: &str, index: usize) {
        if let Some(BookmarkNode::Folder { children, .. }) = self.bookmarks.nodes.get_mut(parent) {
            children.insert(index.min(children.len()), id);
        }
    }
}

/// The id of a node.
pub fn node_id(node: &BookmarkNode) -> &str {
    match node {
        BookmarkNode::Url { id, .. } | BookmarkNode::Folder { id, .. } => id,
    }
}

impl BookmarkBarSource for PlaceholderBar {
    fn bookmarks(&self) -> &Bookmarks {
        &self.bookmarks
    }

    fn roots(&self) -> Option<Roots> {
        Some(Roots {
            bar: BAR_ROOT.into(),
            other: OTHER_ROOT.into(),
        })
    }

    /// `useBookmarksBarMode` (`hooks.ts:21-22`): "never" while bookmarks are hidden, else the setting.
    fn mode(&self) -> SettingsBookmarksBar {
        let settings = placeholder_appearance_settings().settings();
        if settings.show_bookmarks {
            settings.bookmarks_bar
        } else {
            SettingsBookmarksBar::Never
        }
    }

    fn tab_url(&self) -> Option<String> {
        self.tab_url.clone()
    }

    fn sidebar_edge(&self) -> SidebarEdge {
        SidebarEdge {
            side: SidebarSide::Left,
            x: 0.0,
        }
    }

    fn import_dismissed(&self) -> bool {
        self.import_dismissed
    }

    fn placeholder(&self) -> bool {
        self.placeholder
    }

    fn site_color(&self) -> Option<Color> {
        self.site_color
    }

    fn open_folder(&self) -> Option<String> {
        self.open_folder.clone()
    }

    fn act(&mut self, action: BookmarkBarAction) {
        match &action {
            BookmarkBarAction::ToggleFolder { parent, .. } => {
                self.open_folder =
                    (self.open_folder.as_ref() != Some(parent)).then(|| parent.clone());
            }
            BookmarkBarAction::OpenFolder { parent, .. } => self.open_folder = Some(parent.clone()),
            BookmarkBarAction::CloseFolders => self.open_folder = None,
            BookmarkBarAction::Move { id, parent, index } => {
                for node in self.bookmarks.nodes.values_mut() {
                    if let BookmarkNode::Folder { children, .. } = node {
                        children.retain(|c| c != id);
                    }
                }
                match self.bookmarks.nodes.get_mut(id) {
                    Some(BookmarkNode::Url { parent_id, .. }) => *parent_id = parent.clone(),
                    Some(BookmarkNode::Folder { parent_id, .. }) => {
                        *parent_id = Some(parent.clone())
                    }
                    None => {}
                }
                self.insert(id.clone(), parent, *index);
            }
            BookmarkBarAction::DropLinks { links, spot } => {
                if let Some((parent, index)) = insert_target(&self.bookmarks, spot) {
                    for (i, l) in links.iter().enumerate() {
                        let id = format!("dropped-{}", self.bookmarks.nodes.len());
                        let node =
                            link(&id, &parent, &link_title(&l.url, l.text.as_deref()), &l.url);
                        self.bookmarks.nodes.insert(id.clone(), node);
                        self.insert(id, &parent, index + i);
                    }
                }
            }
            BookmarkBarAction::ContextMenu(_) | BookmarkBarAction::Open { .. } => {}
        }
        self.actions.push(action);
    }

    fn actions(&self) -> &[BookmarkBarAction] {
        &self.actions
    }
}

thread_local! {
    static BAR: RefCell<PlaceholderBar> = RefCell::new(PlaceholderBar::filled());
}

/// Run `body` on the bar fixture of the UI thread and its view state.
// shortcut: one in-memory store per UI thread, replace with the stores when state/bookmarks and state/settings land.
pub fn with_source<R>(body: impl FnOnce(&mut PlaceholderBar) -> R) -> R {
    BAR.with(|bar| body(&mut bar.borrow_mut()))
}

/// Replace the bar of this thread: a store sets the bookmarks of its profile when it starts, as the History page's
/// `set_source` does. The bar, the bookmark dialogs, the folder menus and the Bookmarks page read it.
pub fn set_source(bar: PlaceholderBar) {
    BAR.with(|b| *b.borrow_mut() = bar);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("b{i}")).collect()
    }

    fn fit(n: usize, width: f32, room: f32, gap: f32) -> BarFit {
        bar_fit(&ids(n), |_| Some(width), room, 28.0, gap, 14.0)
    }

    // barFit.test.mjs
    #[test]
    fn a_bar_fits_or_hides_the_rest_behind_the_chevron() {
        assert_eq!(
            fit(3, 100.0, 300.0, 0.0),
            BarFit {
                mounted: 3,
                shown: 3,
                starts: vec![0.0, 100.0, 200.0]
            }
        );
        let many = fit(2500, 120.0, 1000.0, 0.0);
        assert_eq!((many.mounted, many.shown), (9, 8));
        let cold = bar_fit(&ids(2500), |_| None, 1000.0, 28.0, 0.0, 14.0);
        assert_eq!(cold.mounted, (1000.0f32 / 14.0).ceil() as usize);
        assert_eq!(
            fit(4, 100.0, 300.0, 0.0).shown,
            2,
            "the chevron's room comes off only on overflow"
        );
        assert_eq!(
            fit(3, 100.0, 300.0, 2.0),
            BarFit {
                mounted: 3,
                shown: 2,
                starts: vec![0.0, 102.0, 204.0]
            }
        );
        assert_eq!(
            fit(2, 190.0, 150.0, 0.0),
            BarFit {
                mounted: 1,
                shown: 0,
                starts: vec![0.0]
            }
        );
    }

    #[test]
    fn a_cold_bar_converges_once_measured() {
        let widths = [("b0", 190.0), ("b1", 40.0), ("b2", 60.0), ("b3", 120.0)];
        let list: Vec<String> = widths.iter().map(|(id, _)| (*id).into()).collect();
        for room in [
            120.0, 150.0, 189.0, 190.0, 230.0, 260.0, 290.0, 318.0, 410.0,
        ] {
            let mut measured: HashMap<String, f32> = HashMap::new();
            let run = |m: &HashMap<String, f32>| {
                bar_fit(&list, |id| m.get(id).copied(), room, 28.0, 0.0, 14.0)
            };
            let mut last = run(&measured);
            for pass in 0..4 {
                for (id, w) in widths.iter().take(last.mounted) {
                    measured.insert((*id).into(), *w);
                }
                let next = run(&measured);
                if pass > 1 {
                    assert_eq!(next, last, "room {room}");
                }
                last = next;
            }
            let ends: Vec<f32> = widths
                .iter()
                .scan(0.0, |x, (_, w)| {
                    *x += w;
                    Some(*x)
                })
                .collect();
            let expect = if ends.iter().all(|&e| e <= room) {
                4
            } else {
                ends.iter().filter(|&&e| e <= room - 28.0).count()
            };
            assert_eq!(last.shown, expect, "room {room}");
        }
    }

    // barDrop.test.mjs
    #[test]
    fn a_folder_takes_its_middle_half_and_the_dragged_chip_leaves_its_room() {
        let item = |id: &str, start, folder| ZoneItem {
            id: id.into(),
            start,
            size: 100.0,
            folder,
        };
        let items = [
            item("a", 0.0, false),
            item("f", 100.0, true),
            item("c", 200.0, false),
        ];
        let slot = |s| DropSpot::Slot {
            parent: String::new(),
            slot: s,
        };
        assert_eq!(zone_hit_at(&items, 40.0, None, 0.0), slot(0));
        assert_eq!(
            zone_hit_at(&items, 150.0, None, 0.0),
            DropSpot::Into("f".into())
        );
        assert_eq!(zone_hit_at(&items, 110.0, None, 0.0), slot(1));
        assert_eq!(zone_hit_at(&items, 400.0, None, 0.0), slot(3));
        // With `a` dragged, `f` starts at 0.
        assert_eq!(
            zone_hit_at(&items, 50.0, Some("a"), 0.0),
            DropSpot::Into("f".into())
        );
        let list: Vec<String> = ["a", "b", "c"].map(Into::into).to_vec();
        assert_eq!(
            room_offsets(&list, Some("a"), Some(2), 50.0),
            [0.0, -50.0, 0.0]
        );
        assert_eq!(room_offsets(&list, None, Some(1), 50.0), [0.0, 50.0, 50.0]);
    }

    #[test]
    fn the_drop_line_sits_between_chips_or_after_the_last() {
        let list: Vec<String> = ["a", "b"].map(Into::into).to_vec();
        let frames = [(0.0, 80.0), (80.0, 60.0)];
        assert_eq!(
            drop_line_x(&list, &frames, &[0.0, 48.0], None, 1, 48.0),
            80.0 + 48.0 - 24.0
        );
        assert_eq!(
            drop_line_x(&list, &frames, &[0.0, 0.0], None, 2, 48.0),
            140.0 + 24.0
        );
        assert_eq!(drop_line_x(&[], &[], &[], None, 0, 48.0), 24.0);
    }

    #[test]
    fn a_move_changes_something_or_is_none() {
        let bar = PlaceholderBar::filled();
        let b = &bar.bookmarks;
        let slot = |s| DropSpot::Slot {
            parent: BAR_ROOT.into(),
            slot: s,
        };
        assert_eq!(move_target(b, "gh", &slot(0)), None, "same place");
        assert_eq!(move_target(b, "gh", &slot(1)), None, "same place");
        assert_eq!(move_target(b, "gh", &slot(3)), Some((BAR_ROOT.into(), 2)));
        assert_eq!(
            move_target(b, "gh", &DropSpot::Into("work".into())),
            Some(("work".into(), 3))
        );
        assert_eq!(
            move_target(b, "work", &DropSpot::Into("reading".into())),
            None,
            "into itself"
        );
        assert_eq!(
            insert_target(b, &DropSpot::Into("news".into())),
            Some(("news".into(), 0))
        );
    }

    #[test]
    fn modes_titles_and_visibility_follow_ardia() {
        let m = |cmd, shift, alt| Mods {
            cmd,
            shift,
            alt,
            ..Mods::default()
        };
        assert_eq!(
            open_mode_for(m(false, false, false), false),
            OpenMode::Current
        );
        assert_eq!(
            open_mode_for(m(false, false, false), true),
            OpenMode::Background
        );
        assert_eq!(
            open_mode_for(m(true, true, false), false),
            OpenMode::Foreground
        );
        assert_eq!(open_mode_for(m(false, false, true), false), OpenMode::Split);
        assert_eq!(
            open_mode_for(m(false, true, false), false),
            OpenMode::Window
        );
        assert_eq!(
            link_title("https://www.example.com/a", Some(" Example ")),
            "Example"
        );
        assert_eq!(link_title("https://www.example.com/a", None), "example.com");
        assert_eq!(
            link_title("https://u@host.io:8080/x", Some("https://u@host.io:8080/x")),
            "host.io"
        );
        assert_eq!(
            link_title("https://a@b@host.io/", None),
            "b@host.io",
            "the first @ ends the user info"
        );
        assert_eq!(link_title("HTTPS://Example.com/", None), "Example.com");
        assert_eq!(link_title("not a url", None), "not a url");
        use SettingsBookmarksBar::*;
        assert!(bookmarks_bar_shown(Always, Some("https://a.com")));
        assert!(bookmarks_bar_shown(NewTab, Some("")));
        assert!(!bookmarks_bar_shown(NewTab, Some("https://a.com")));
        assert!(!bookmarks_bar_shown(Never, Some("")));
        assert!(!bookmarks_bar_shown(Always, None));
    }

    #[test]
    fn the_spring_opens_a_folder_once_for_each_visit() {
        let mut ui = BarUi::default();
        let work = || Some(DropSpot::Into("work".into()));
        ui.set_spot(work(), 0.0);
        assert_eq!(ui.spring_due(0.1), None, "the delay is not over");
        ui.set_spot(work(), 0.2);
        assert_eq!(
            ui.spring_due(spring_open()),
            Some("work".into()),
            "the same folder keeps its timer"
        );
        assert_eq!(ui.spring_due(spring_open() * 2.0), None, "it opens once");
        ui.set_spot(None, 3.0);
        ui.set_spot(work(), 3.0);
        assert_eq!(
            ui.spring_due(4.0),
            Some("work".into()),
            "a new visit starts the timer again"
        );
        ui.end_drag();
        assert!(
            ui.spot.is_none() && ui.spring.is_none(),
            "the end of a drag clears the timer"
        );
    }

    #[test]
    fn the_spring_is_due_on_the_first_repeat_of_rune() {
        let mut ui = BarUi::default();
        // The clock of the frames adds its steps: the first repeat lands a fraction short of the deadline.
        let mut since = 0.0;
        for _ in 0..48 {
            since += 1.0 / 60.0;
        }
        ui.set_spot(Some(DropSpot::Into("work".into())), since);
        assert_eq!(
            ui.spring_due(1.35),
            Some("work".into()),
            "the delay is over on the first repeat"
        );
    }

    #[test]
    fn the_release_of_a_drag_does_not_press_the_chip() {
        let mut ui = BarUi::default();
        assert!(ui.takes_press("gh"), "a press opens the chip");
        ui.drag_release = Some("gh".into());
        assert!(
            !ui.takes_press("gh"),
            "the release of its drag opens nothing"
        );
        assert!(ui.takes_press("gh"), "the next press opens the chip again");
        ui.drag_release = Some("gh".into());
        assert!(ui.takes_press("yt"), "the press of another chip opens it");
    }

    #[test]
    fn drops_and_moves_change_the_fixture_in_memory() {
        let mut bar = PlaceholderBar::filled();
        bar.act(BookmarkBarAction::Move {
            id: "gh".into(),
            parent: "work".into(),
            index: 0,
        });
        assert_eq!(children_of(&bar.bookmarks, "work")[0], "gh");
        assert!(!children_of(&bar.bookmarks, BAR_ROOT).contains(&"gh".to_owned()));
        let links = vec![
            DroppedLink {
                url: "https://a.com".into(),
                text: Some("A site".into()),
            },
            DroppedLink {
                url: "https://www.b.com".into(),
                text: None,
            },
        ];
        bar.act(BookmarkBarAction::DropLinks {
            links,
            spot: DropSpot::Into("news".into()),
        });
        let titles: Vec<String> = children_of(&bar.bookmarks, "news")
            .iter()
            .map(|id| match &bar.bookmarks.nodes[id] {
                BookmarkNode::Url { title, .. } | BookmarkNode::Folder { title, .. } => {
                    title.clone()
                }
            })
            .collect();
        assert_eq!(titles, ["A site", "b.com"]);
    }
}
