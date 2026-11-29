// Ported from ardia packages/shell/ios/MenusModule.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The data of the context menus: the menu item model (`MenuItem` of `packages/shell/src/menus.ts`), the
//! placeholder store [`ContextMenuSource`] the menus read, and [`MenuAction`], which opens, moves through, picks
//! from and cancels the open menu.
//!
//! Changes from Ardia:
//! - The menu is drawn by Rune (`popup.rs`) and not by `NSMenu`, so the open menu, its open submenus, the
//!   highlighted rows and the held Option key are state of the store.
//! - A Share row lists a fixed set of destinations; `NSSharingService` is not asked.
//! - The store is a fixture: a pick changes the fixture and records what it did, and opens or moves nothing.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::Color;

use crate::sidebar::kit::tokens::GroupColor;

/// One row of a menu, or a separator (`MenuItem`, `packages/shell/src/menus.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub id: String,
    pub title: String,
    pub symbol: Option<String>,
    /// A colour dot in the icon slot, light and dark (`swatch`, `swatchDark`).
    pub swatch: Option<(Color, Color)>,
    /// The key hint, as macOS writes it (`⇧⌘T`).
    pub key: Option<String>,
    pub enabled: bool,
    pub checked: bool,
    /// Shown in place of the row above it while Option is held (`isAlternate`).
    pub alternate: bool,
    /// A pick changes the row in place and the menu stays open (`KeepOpenMenuRow`).
    pub keep_open: bool,
    /// The row opens the Share submenu.
    pub share: bool,
    pub separator: bool,
    pub children: Option<Vec<MenuItem>>,
}

impl MenuItem {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> MenuItem {
        MenuItem {
            id: id.into(),
            title: title.into(),
            symbol: None,
            swatch: None,
            key: None,
            enabled: true,
            checked: false,
            alternate: false,
            keep_open: false,
            share: false,
            separator: false,
            children: None,
        }
    }
    pub fn separator() -> MenuItem {
        MenuItem {
            separator: true,
            ..MenuItem::new("", "")
        }
    }
    pub fn symbol(mut self, name: &str) -> MenuItem {
        self.symbol = Some(name.to_owned());
        self
    }
    pub fn key(mut self, hint: Option<&str>) -> MenuItem {
        self.key = hint.map(str::to_owned);
        self
    }
    pub fn enabled(mut self, on: bool) -> MenuItem {
        self.enabled = on;
        self
    }
    pub fn checked(mut self, on: bool) -> MenuItem {
        self.checked = on;
        self
    }
    pub fn alternate(mut self) -> MenuItem {
        self.alternate = true;
        self
    }
    pub fn keep_open(mut self) -> MenuItem {
        self.keep_open = true;
        self
    }
    pub fn share(mut self) -> MenuItem {
        self.share = true;
        self
    }
    pub fn children(mut self, children: Vec<MenuItem>) -> MenuItem {
        self.children = Some(children);
        self
    }
    pub fn swatch(mut self, light: Color, dark: Color) -> MenuItem {
        self.swatch = Some((light, dark));
        self
    }
    /// Whether a pick opens a submenu instead of choosing the row.
    pub fn is_parent(&self) -> bool {
        self.children.is_some() || self.share
    }
    /// Whether the keyboard can stop on the row and a pick can choose it.
    pub fn selectable(&self) -> bool {
        !self.separator && self.enabled
    }
}

/// `menuSections` (`menuSections.ts:10-16`): the non-empty sections, a separator between each two.
pub fn sections(parts: Vec<Vec<MenuItem>>) -> Vec<MenuItem> {
    let mut out = Vec::new();
    for part in parts.into_iter().filter(|p| !p.is_empty()) {
        if !out.is_empty() {
            out.push(MenuItem::separator());
        }
        out.extend(part);
    }
    out
}

/// The default key of a command (`commandCatalog.ts`), for the hints of the menus.
pub fn shortcut(command: &str) -> Option<&'static str> {
    Some(match command {
        "newTab" => "⌘T",
        "reopenClosedTab" => "⇧⌘T",
        "bookmarkAllTabs" => "⇧⌘D",
        "toggleTabLayout" => "⇧⌘S",
        "toggleSidebar" => "⌘S",
        "closeAllTabs" => "⇧⌘K",
        "closeTab" => "⌘W",
        "copyUrl" => "⇧⌘C",
        "copyUrlAsMarkdown" => "⌥⇧⌘C",
        "bookmarkPage" => "⌘D",
        "togglePinnedRow" => "⌥⇧⌘D",
        "returnToPinnedUrl" => "⌘↩",
        "openSplitPane" => "⌃⇧=",
        "newGroupWithTabs" => "⌃⌘N",
        "newTabInGroup" => "⌥⌘T",
        "closeTabGroup" => "⌃⌘W",
        "manageBookmarks" => "⌥⌘B",
        "toggleBookmarksBar" => "⇧⌘B",
        "searchTabs" => "⌘K",
        _ => return None,
    })
}

/// `hintWhen` (`menuParts.ts:27`): the key of `command` when `on`.
pub fn hint_when(on: bool, command: &str) -> Option<&'static str> {
    if on { shortcut(command) } else { None }
}

/// `withAlternate` (`menuParts.ts:31-41`): `alternate` replaces `primary` while Option is held. The two keep their
/// command keys only when the alternate's key is the primary's key with Option; else neither shows a key.
pub fn with_alternate(
    primary: MenuItem,
    alternate: MenuItem,
    commands: Option<(&str, &str)>,
) -> Vec<MenuItem> {
    if let Some((a, b)) = commands
        && let (Some(ka), Some(kb)) = (shortcut(a), shortcut(b))
        && kb.strip_prefix('⌥') == Some(ka)
    {
        return vec![primary.key(Some(ka)), alternate.key(Some(kb)).alternate()];
    }
    vec![primary.key(None), alternate.key(None).alternate()]
}

/// The destinations of a Share submenu. A pick returns `<row id>:via:<destination>`, not the Share row
/// (`MenusModule.swift:129-136`).
pub const SHARE_DESTINATIONS: [(&str, &str); 5] = [
    ("mail", "Mail"),
    ("messages", "Messages"),
    ("airdrop", "AirDrop"),
    ("notes", "Notes"),
    ("reminders", "Reminders"),
];

/// The rows under `item`: its children, or the Share destinations of a Share row.
pub fn submenu(item: &MenuItem) -> Option<Vec<MenuItem>> {
    if item.share {
        return Some(
            SHARE_DESTINATIONS
                .iter()
                .map(|(id, title)| MenuItem::new(format!("{}:via:{id}", item.id), *title))
                .collect(),
        );
    }
    item.children.clone()
}

/// The rows of the menu at the end of `path`: `path[0]` is the open row of the root, and so on.
pub fn level_items(root: &[MenuItem], path: &[usize]) -> Vec<MenuItem> {
    let mut items = root.to_vec();
    for &i in path {
        match items.get(i).and_then(submenu) {
            Some(next) => items = next,
            None => return Vec::new(),
        }
    }
    items
}

/// The rows that show (`MenusModule.swift:140`): an alternate shows in place of the row above it while Option is
/// held, and is hidden otherwise. A hidden row can't be picked.
pub fn shown(items: &[MenuItem], alt: bool) -> Vec<usize> {
    (0..items.len())
        .filter(|&i| {
            if items[i].alternate {
                alt
            } else {
                !(alt && items.get(i + 1).is_some_and(|next| next.alternate))
            }
        })
        .collect()
}

/// `itemsById` (`MenusModule.swift:103-108`): every row of the cascade by its id; the first wins.
pub fn items_by_id(items: &[MenuItem]) -> HashMap<String, MenuItem> {
    let mut out = HashMap::new();
    fn walk(items: &[MenuItem], out: &mut HashMap<String, MenuItem>) {
        for item in items {
            if !item.separator {
                out.entry(item.id.clone()).or_insert_with(|| item.clone());
            }
            if let Some(children) = &item.children {
                walk(children, out);
            }
        }
    }
    walk(items, &mut out);
    out
}

/// `update` (`MenusModule.swift:110-115`): the keep-open rows of the open menu take the title, state and check of
/// the row with their id in `fresh`, at every level of the cascade.
pub fn update_by_id(items: &mut [MenuItem], fresh: &HashMap<String, MenuItem>) {
    for item in items.iter_mut() {
        if item.keep_open
            && let Some(new) = fresh.get(&item.id)
        {
            item.title = new.title.clone();
            item.enabled = new.enabled;
            item.checked = new.checked;
        }
        if let Some(children) = item.children.as_mut() {
            update_by_id(children, fresh);
        }
    }
}

/// Where a pinned tab is (`PinSection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    None,
    Row,
    Tile,
}

/// `MuteState`: unmuted, the tab muted, or its site muted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mute {
    None,
    Tab,
    Site,
}

/// A tab as its menu needs it (`Tab` and the facts of `tabMenuFacts`).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuTab {
    pub id: String,
    pub title: String,
    pub url: String,
    pub profile: String,
    pub pin: Pin,
    /// A pinned tab that left its pinned URL (`awayFromPin`).
    pub away: bool,
    /// Shown inside the pinned container: a Top App, a pinned row or a member of a pinned group.
    pub housed: bool,
    pub group: Option<String>,
    pub split: bool,
    pub mute: Mute,
    pub custom_title: bool,
    pub custom_icon: bool,
    pub pip: bool,
    pub unread: bool,
    pub can_sleep: bool,
    pub in_folder: bool,
    /// The engine `Open in …` switches to, when the page can switch.
    pub other_engine: Option<String>,
    pub incognito: bool,
}

/// A tab group (`Group`).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuGroup {
    pub id: String,
    pub name: String,
    pub pinned: bool,
    pub nested: bool,
    pub color: Option<GroupColor>,
    pub site_color: Option<GroupColor>,
    pub own_icon: bool,
    pub tabs: Vec<String>,
}

/// What the page menu was opened on (`WebKitMenuTarget`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PageHit {
    pub link: Option<String>,
    pub image: Option<String>,
    /// `Some(true)` for a video, `Some(false)` for audio.
    pub video: Option<bool>,
    pub selection: String,
    pub editable: bool,
}

/// A download row (`DownloadMenuState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    /// Waits for Keep or Discard.
    Held,
    Active,
    Paused,
    Done,
    /// Finished, but the file is gone.
    Missing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuDownload {
    pub id: String,
    pub name: String,
    pub state: DownloadState,
    pub opens_when_done: bool,
}

/// A bookmark: a link, or a folder with the links under it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBookmark {
    pub id: String,
    pub title: String,
    pub url: Option<String>,
    pub links: usize,
    pub makes_group: bool,
    pub restores_arc: bool,
}

/// A live folder of pull requests (`liveMenus.ts`), for the keep-open rows.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveFolder {
    pub repos: Vec<String>,
    pub hidden: Vec<String>,
    pub show_new: bool,
    pub authored: bool,
    pub review_requests: bool,
}

/// The settings the menus read.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuSettings {
    pub bookmarks_shown: bool,
    pub bar_shown: bool,
    pub tabs_in_sidebar: bool,
    pub sidebar_right: bool,
    pub auto_hide: bool,
    pub top_app_folders: bool,
    pub show_unread_counts: bool,
    pub split_view: bool,
}

/// What a menu opens on.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuKind {
    Page(PageHit),
    Tab(String),
    /// The selected tabs, when the pressed tab is one of them (`openMultiMenu`).
    Tabs(Vec<String>),
    Group(String),
    Sidebar,
    LiveFolder,
    BarBackground,
    BarNode(String),
    ImportButton,
    Organize,
    /// Rows of the bookmarks page; `show_path` for a search result.
    BookmarkRows {
        ids: Vec<String>,
        show_path: bool,
    },
    Download(String),
    History(Vec<usize>),
}

/// The open menu: its rows, where it opened, the open submenus and the highlighted row of each level.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenMenu {
    pub kind: MenuKind,
    pub items: Vec<MenuItem>,
    pub at: [f32; 2],
    /// The row of each level whose submenu is open.
    pub path: Vec<usize>,
    /// The highlighted row of each level, `path.len() + 1` long. Hover and the keyboard move it.
    pub highlight: Vec<Option<usize>>,
    /// Option is held: alternates show.
    pub alt: bool,
}

/// A keyboard move in the open menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    First,
    Last,
    /// Right: open the highlighted row's submenu.
    Enter,
    /// Left: close the deepest submenu.
    Leave,
    /// Return or Space: pick the highlighted row.
    Choose,
    /// Escape: close the deepest submenu, or the menu.
    Escape,
}

/// What a context menu does: opens, moves, picks, refreshes keep-open rows, or cancels.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    Open {
        kind: MenuKind,
        at: [f32; 2],
    },
    /// The pointer is on a row: it highlights, and a parent row opens its submenu.
    Hover {
        level: usize,
        index: usize,
    },
    Key(Nav),
    /// Whether Option is held.
    Modifiers {
        alt: bool,
    },
    /// A press on a row. `alt` picks the row's alternate when it has one.
    Pick {
        level: usize,
        index: usize,
        alt: bool,
    },
    /// A press outside, or Escape at the root: the menu closes and nothing is chosen.
    Cancel,
    /// The history confirmation of a bulk removal answers.
    Confirm(bool),
}

/// The placeholder data of the context menus and the open menu (`ContextMenuSource`).
#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuSource {
    pub window: String,
    pub profile: String,
    pub profiles: Vec<(String, String)>,
    pub windows: Vec<(String, String)>,
    pub tabs: Vec<MenuTab>,
    pub selection: Vec<String>,
    pub active: String,
    pub groups: Vec<MenuGroup>,
    pub folders: Vec<(String, String)>,
    pub bookmarked: Vec<String>,
    pub bar: Vec<MenuBookmark>,
    pub rows: Vec<MenuBookmark>,
    pub downloads: Vec<MenuDownload>,
    pub history: Vec<(String, String)>,
    pub live: LiveFolder,
    pub settings: MenuSettings,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub open: Option<OpenMenu>,
    /// History rows waiting for the bulk removal confirmation.
    pub confirm: Option<Vec<usize>>,
    /// What the last pick, cancel or keep-open update did.
    pub last: String,
}

fn tab(id: &str, title: &str, url: &str) -> MenuTab {
    MenuTab {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        profile: "personal".into(),
        pin: Pin::None,
        away: false,
        housed: false,
        group: None,
        split: false,
        mute: Mute::None,
        custom_title: false,
        custom_icon: false,
        pip: false,
        unread: false,
        can_sleep: true,
        in_folder: false,
        other_engine: None,
        incognito: false,
    }
}

fn bookmark(id: &str, title: &str, url: Option<&str>, links: usize) -> MenuBookmark {
    MenuBookmark {
        id: id.into(),
        title: title.into(),
        url: url.map(str::to_owned),
        links,
        makes_group: links > 0,
        restores_arc: false,
    }
}

fn download(id: &str, name: &str, state: DownloadState) -> MenuDownload {
    MenuDownload {
        id: id.into(),
        name: name.into(),
        state,
        opens_when_done: false,
    }
}

/// The fixture: tabs in each pin place, a group, a selection of two tabs, bookmarks, downloads in each state,
/// history and a live folder.
pub fn context_menus_fixture() -> ContextMenuSource {
    let mut tabs = vec![
        MenuTab {
            pin: Pin::Tile,
            housed: true,
            unread: true,
            ..tab("mail", "Inbox (3)", "https://mail.example.com/")
        },
        MenuTab {
            pin: Pin::Row,
            housed: true,
            away: true,
            ..tab("docs", "Design notes", "https://docs.example.com/notes")
        },
        MenuTab {
            mute: Mute::Tab,
            custom_title: true,
            other_engine: Some("WebKit".into()),
            ..tab("news", "Morning news", "https://news.example.com/")
        },
        MenuTab {
            group: Some("trip".into()),
            pip: true,
            ..tab("video", "Travel video", "https://video.example.com/watch")
        },
        MenuTab {
            group: Some("trip".into()),
            ..tab("map", "Lisbon map", "https://maps.example.com/lisbon")
        },
        tab("shop", "Shop", "https://shop.example.com/"),
        MenuTab {
            split: true,
            ..tab("code", "Pull request 42", "https://git.example.com/pr/42")
        },
    ];
    tabs.push(MenuTab {
        can_sleep: false,
        ..tab("blank", "New Tab", "")
    });
    ContextMenuSource {
        window: "w1".into(),
        profile: "personal".into(),
        profiles: vec![
            ("personal".into(), "Personal".into()),
            ("work".into(), "Work".into()),
        ],
        windows: vec![
            ("w1".into(), "Morning news".into()),
            ("w2".into(), "Recipes".into()),
        ],
        tabs,
        selection: vec!["shop".into(), "code".into()],
        active: "news".into(),
        groups: vec![
            MenuGroup {
                id: "trip".into(),
                name: "Trip".into(),
                pinned: false,
                nested: false,
                color: Some(GroupColor::Blue),
                site_color: Some(GroupColor::Red),
                own_icon: false,
                tabs: vec!["video".into(), "map".into()],
            },
            MenuGroup {
                id: "work".into(),
                name: "Work".into(),
                pinned: true,
                nested: false,
                color: None,
                site_color: None,
                own_icon: true,
                tabs: Vec::new(),
            },
        ],
        folders: vec![
            ("reading".into(), "Reading".into()),
            ("recipes".into(), "Recipes".into()),
        ],
        bookmarked: vec!["https://news.example.com/".into()],
        bar: vec![
            bookmark("b-news", "News", Some("https://news.example.com/"), 0),
            MenuBookmark {
                restores_arc: true,
                ..bookmark("b-reading", "Reading", None, 3)
            },
            bookmark("b-empty", "Empty folder", None, 0),
        ],
        rows: vec![
            bookmark(
                "r-link",
                "Lisbon guide",
                Some("https://guide.example.com/lisbon"),
                0,
            ),
            bookmark("r-folder", "Recipes", None, 5),
            bookmark(
                "r-other",
                "Weather",
                Some("https://weather.example.com/"),
                0,
            ),
        ],
        downloads: vec![
            download("d-held", "setup.dmg", DownloadState::Held),
            MenuDownload {
                opens_when_done: true,
                ..download("d-active", "photos.zip", DownloadState::Active)
            },
            download("d-paused", "movie.mp4", DownloadState::Paused),
            download("d-done", "report.pdf", DownloadState::Done),
            download("d-missing", "old-notes.txt", DownloadState::Missing),
        ],
        history: vec![
            (
                "Lisbon guide".into(),
                "https://guide.example.com/lisbon".into(),
            ),
            ("Tram 28".into(), "https://guide.example.com/tram-28".into()),
            ("Weather".into(), "https://weather.example.com/".into()),
        ],
        live: LiveFolder {
            repos: vec!["i098/ria".into(), "i098/site".into(), "rune/rune".into()],
            hidden: vec!["rune/rune".into()],
            show_new: true,
            authored: true,
            review_requests: false,
        },
        settings: MenuSettings {
            bookmarks_shown: true,
            bar_shown: true,
            tabs_in_sidebar: true,
            sidebar_right: false,
            auto_hide: false,
            top_app_folders: true,
            show_unread_counts: true,
            split_view: true,
        },
        can_go_back: true,
        can_go_forward: false,
        open: None,
        confirm: None,
        last: "Right-click or Control-click a target.".into(),
    }
}

impl ContextMenuSource {
    pub fn tab(&self, id: &str) -> Option<&MenuTab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn group(&self, id: &str) -> Option<&MenuGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// The rows of a menu, from the current data.
    pub fn items_for(&self, kind: &MenuKind) -> Vec<MenuItem> {
        match kind {
            MenuKind::Page(hit) => {
                super::page::page_menu_items(hit, self.can_go_back, self.can_go_forward)
            }
            MenuKind::Tab(id) => super::tabs::tab_menu_items(self, id),
            MenuKind::Tabs(ids) => super::tabs::multi_tab_menu_items(self, ids),
            MenuKind::Group(id) => super::tabs::group_menu_items(self, id),
            MenuKind::Sidebar => super::sidebar::sidebar_menu_items(self),
            MenuKind::LiveFolder => super::sidebar::live_folder_menu_items(&self.live),
            MenuKind::BarBackground => {
                super::bookmarks::bar_menu_items(None, self.settings.bar_shown)
            }
            MenuKind::BarNode(id) => super::bookmarks::bar_menu_items(
                self.bar.iter().find(|b| &b.id == id),
                self.settings.bar_shown,
            ),
            MenuKind::ImportButton => super::bookmarks::import_button_menu_items(),
            MenuKind::Organize => super::bookmarks::organize_menu_items(),
            MenuKind::BookmarkRows { ids, show_path } => {
                let nodes: Vec<&MenuBookmark> = ids
                    .iter()
                    .filter_map(|id| self.rows.iter().find(|r| &r.id == id))
                    .collect();
                super::bookmarks::bookmark_row_menu_items(&nodes, *show_path)
            }
            MenuKind::Download(id) => self
                .downloads
                .iter()
                .find(|d| &d.id == id)
                .map_or_else(Vec::new, super::downloads::download_menu_items),
            MenuKind::History(rows) => super::history::history_row_menu_items(rows.len()),
        }
    }

    /// Run `action`. Returns the chosen row's id and the menu's target when a pick closes the menu, so the caller
    /// can route it to the window.
    pub fn apply(&mut self, action: MenuAction) -> Option<(MenuKind, String)> {
        match action {
            MenuAction::Open { kind, at } => {
                self.open_menu(kind, at);
                None
            }
            MenuAction::Hover { level, index } => {
                self.hover(level, index);
                None
            }
            MenuAction::Modifiers { alt } => {
                self.set_alt(alt);
                None
            }
            MenuAction::Key(nav) => self.key(nav),
            MenuAction::Pick { level, index, alt } => {
                self.set_alt(alt);
                let index = self.alternate_of(level, index, alt);
                self.pick(level, index)
            }
            MenuAction::Cancel => {
                if self.open.take().is_some() {
                    self.last = "Dismissed: nothing chosen".into();
                }
                None
            }
            MenuAction::Confirm(yes) => {
                if let Some(rows) = self.confirm.take() {
                    self.last = if yes {
                        super::history::remove(self, &rows)
                    } else {
                        "Kept the pages in History".into()
                    };
                }
                None
            }
        }
    }

    fn open_menu(&mut self, kind: MenuKind, at: [f32; 2]) {
        // `openTabMenu`: a tab in a selection of two or more opens the menu of the selection; any other tab
        // clears the selection.
        let kind = match kind {
            MenuKind::Tab(id) if self.selection.len() > 1 && self.selection.contains(&id) => {
                MenuKind::Tabs(self.selection.clone())
            }
            MenuKind::Tab(id) => {
                self.selection.clear();
                MenuKind::Tab(id)
            }
            other => other,
        };
        let items = self.items_for(&kind);
        if items.is_empty() {
            return;
        }
        self.open = Some(OpenMenu {
            kind,
            items,
            at,
            path: Vec::new(),
            highlight: vec![None],
            alt: false,
        });
    }

    /// The pointer on a row closes the submenus deeper than its menu, and a parent row opens its own. Hover draws
    /// its own fill and leaves the keyboard highlight, except on the parent of the submenu it opens.
    fn hover(&mut self, level: usize, index: usize) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if level > open.path.len() || open.path.get(level) == Some(&index) {
            return;
        }
        let items = level_items(&open.items, &open.path[..level]);
        let Some(item) = items.get(index) else { return };
        open.path.truncate(level);
        open.highlight.truncate(level + 1);
        if item.selectable() && item.is_parent() {
            open.highlight[level] = Some(index);
            open.path.push(index);
            open.highlight.push(None);
        }
    }

    fn set_alt(&mut self, alt: bool) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if open.alt == alt {
            return;
        }
        open.alt = alt;
        // A highlighted row stays highlighted as its alternate, and back.
        for level in 0..open.highlight.len() {
            let items = level_items(&open.items, &open.path[..level]);
            if let Some(i) = open.highlight[level] {
                open.highlight[level] =
                    Some(if alt && items.get(i + 1).is_some_and(|n| n.alternate) {
                        i + 1
                    } else if !alt && items[i].alternate {
                        i - 1
                    } else {
                        i
                    });
            }
        }
    }

    /// The row a press at `index` picks: its alternate while Option is held.
    fn alternate_of(&self, level: usize, index: usize, alt: bool) -> usize {
        let Some(open) = &self.open else { return index };
        let items = level_items(&open.items, &open.path[..level.min(open.path.len())]);
        if alt && items.get(index + 1).is_some_and(|n| n.alternate) {
            index + 1
        } else {
            index
        }
    }

    fn key(&mut self, nav: Nav) -> Option<(MenuKind, String)> {
        let open = self.open.as_mut()?;
        let level = open.path.len();
        let items = level_items(&open.items, &open.path);
        let visible = shown(&items, open.alt);
        let current = open.highlight[level];
        match nav {
            Nav::Up | Nav::Down | Nav::First | Nav::Last => {
                open.highlight[level] = super::keyboard::step(&items, &visible, current, nav);
                None
            }
            Nav::Enter => {
                let i = current?;
                let item = &items[i];
                if item.selectable() && item.is_parent() {
                    let sub = submenu(item).unwrap_or_default();
                    let first =
                        super::keyboard::step(&sub, &shown(&sub, open.alt), None, Nav::First);
                    open.path.push(i);
                    open.highlight.push(first);
                }
                None
            }
            Nav::Leave => {
                if level > 0 {
                    open.path.pop();
                    open.highlight.pop();
                }
                None
            }
            Nav::Escape => {
                if level > 0 {
                    open.path.pop();
                    open.highlight.pop();
                    None
                } else {
                    self.apply(MenuAction::Cancel)
                }
            }
            Nav::Choose => {
                let i = current?;
                if items[i].is_parent() {
                    return self.key(Nav::Enter);
                }
                self.pick(level, i)
            }
        }
    }

    /// `MenuChoice.choose`: a parent row opens its submenu; a keep-open row runs in place and the menu refreshes
    /// by id; any other row closes the menu and returns its id.
    fn pick(&mut self, level: usize, index: usize) -> Option<(MenuKind, String)> {
        let open = self.open.as_ref()?;
        if level > open.path.len() {
            return None;
        }
        let items = level_items(&open.items, &open.path[..level]);
        let item = items.get(index)?.clone();
        if !item.selectable() || (item.alternate && !open.alt) {
            return None;
        }
        if item.is_parent() {
            let open = self.open.as_mut()?;
            open.path.truncate(level);
            open.highlight.truncate(level + 1);
            open.highlight[level] = Some(index);
            open.path.push(index);
            open.highlight.push(None);
            return None;
        }
        let kind = open.kind.clone();
        if item.keep_open {
            self.last = self.run(&kind, &item.id);
            let fresh = items_by_id(&self.items_for(&kind));
            if let Some(open) = self.open.as_mut() {
                update_by_id(&mut open.items, &fresh);
            }
            return None;
        }
        self.open = None;
        self.last = self.run(&kind, &item.id);
        Some((kind, item.id))
    }

    /// Run a choice on the fixture. Returns what it did.
    pub fn run(&mut self, kind: &MenuKind, id: &str) -> String {
        match kind {
            MenuKind::Page(hit) => super::page::run(hit, id),
            MenuKind::Tab(tab) => super::tabs::run_tab(self, tab, id),
            MenuKind::Tabs(ids) => super::tabs::run_tabs(self, ids, id),
            MenuKind::Group(group) => super::tabs::run_group(self, group, id),
            MenuKind::Sidebar => super::sidebar::run(self, id),
            MenuKind::LiveFolder => super::sidebar::run_live(&mut self.live, id),
            MenuKind::BarBackground
            | MenuKind::BarNode(_)
            | MenuKind::ImportButton
            | MenuKind::Organize
            | MenuKind::BookmarkRows { .. } => super::bookmarks::run(self, kind, id),
            MenuKind::Download(download) => super::downloads::run(self, download, id),
            MenuKind::History(rows) => super::history::run(self, rows, id),
        }
    }
}

thread_local! {
    static SOURCE: RefCell<Option<ContextMenuSource>> = const { RefCell::new(None) };
}

/// Read the store; the first read builds the fixture.
pub fn read<R>(f: impl FnOnce(&ContextMenuSource) -> R) -> R {
    SOURCE.with_borrow_mut(|s| f(s.get_or_insert_with(context_menus_fixture)))
}

/// Change the store.
pub fn write<R>(f: impl FnOnce(&mut ContextMenuSource) -> R) -> R {
    SOURCE.with_borrow_mut(|s| f(s.get_or_insert_with(context_menus_fixture)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(items: &[MenuItem]) -> Vec<&str> {
        items
            .iter()
            .map(|i| if i.separator { "-" } else { i.id.as_str() })
            .collect()
    }

    #[test]
    fn sections_drop_empty_parts_and_join_with_one_separator() {
        let items = sections(vec![
            vec![MenuItem::new("a", "A")],
            vec![],
            vec![MenuItem::new("b", "B")],
        ]);
        assert_eq!(ids(&items), ["a", "-", "b"]);
    }

    #[test]
    fn an_alternate_shows_only_with_option_and_keeps_paired_keys() {
        let items = with_alternate(
            MenuItem::new("copy", "Copy"),
            MenuItem::new("copyMd", "Copy MD"),
            Some(("copyUrl", "copyUrlAsMarkdown")),
        );
        assert_eq!(items[0].key.as_deref(), Some("⇧⌘C"));
        assert_eq!(items[1].key.as_deref(), Some("⌥⇧⌘C"));
        assert_eq!(shown(&items, false), [0]);
        assert_eq!(shown(&items, true), [1]);
        let bare = with_alternate(MenuItem::new("a", "A"), MenuItem::new("b", "B"), None);
        assert_eq!(
            (bare[0].key.as_deref(), bare[1].key.as_deref()),
            (None, None)
        );
    }

    #[test]
    fn a_hidden_alternate_is_never_picked() {
        let mut s = context_menus_fixture();
        s.apply(MenuAction::Open {
            kind: MenuKind::History(vec![0]),
            at: [0.0, 0.0],
        });
        let items = s.open.as_ref().unwrap().items.clone();
        let md = items.iter().position(|i| i.id == "copyMarkdown").unwrap();
        // A press on the hidden alternate without Option does nothing.
        assert_eq!(
            s.apply(MenuAction::Pick {
                level: 0,
                index: md,
                alt: false
            }),
            None
        );
        assert!(s.open.is_some());
        // Option-press on the primary picks the alternate.
        let picked = s.apply(MenuAction::Pick {
            level: 0,
            index: md - 1,
            alt: true,
        });
        assert_eq!(picked.map(|p| p.1), Some("copyMarkdown".to_owned()));
    }

    #[test]
    fn share_returns_the_destination_not_the_row() {
        let mut s = context_menus_fixture();
        let hit = PageHit {
            link: Some("https://a.example/".into()),
            ..PageHit::default()
        };
        s.apply(MenuAction::Open {
            kind: MenuKind::Page(hit),
            at: [0.0, 0.0],
        });
        let share = s
            .open
            .as_ref()
            .unwrap()
            .items
            .iter()
            .position(|i| i.share)
            .unwrap();
        assert_eq!(
            s.apply(MenuAction::Pick {
                level: 0,
                index: share,
                alt: false
            }),
            None
        );
        let picked = s.apply(MenuAction::Pick {
            level: 1,
            index: 0,
            alt: false,
        });
        assert_eq!(picked.map(|p| p.1), Some("shareLink:via:mail".to_owned()));
    }

    #[test]
    fn keep_open_rows_change_in_place_and_the_menu_stays() {
        let mut s = context_menus_fixture();
        s.apply(MenuAction::Open {
            kind: MenuKind::LiveFolder,
            at: [0.0, 0.0],
        });
        let repos = s
            .open
            .as_ref()
            .unwrap()
            .items
            .iter()
            .position(|i| i.id == "repos")
            .unwrap();
        s.apply(MenuAction::Pick {
            level: 0,
            index: repos,
            alt: false,
        });
        let level = level_items(&s.open.as_ref().unwrap().items, &[repos]);
        let rune = level.iter().position(|i| i.id == "repo:rune/rune").unwrap();
        assert!(!level[rune].checked);
        assert_eq!(
            s.apply(MenuAction::Pick {
                level: 1,
                index: rune,
                alt: false
            }),
            None
        );
        let level = level_items(&s.open.as_ref().unwrap().items, &[repos]);
        assert!(level[rune].checked, "the row refreshed by id");
        assert!(
            level.iter().any(|i| i.id == "repos:all" && !i.enabled),
            "its sibling refreshed too"
        );
    }

    #[test]
    fn keyboard_skips_separators_and_disabled_rows_and_enters_submenus() {
        let mut s = context_menus_fixture();
        s.apply(MenuAction::Open {
            kind: MenuKind::Tab("news".into()),
            at: [0.0, 0.0],
        });
        for _ in 0..40 {
            s.apply(MenuAction::Key(Nav::Down));
            let open = s.open.as_ref().unwrap();
            let i = open.highlight[0].unwrap();
            assert!(open.items[i].selectable());
        }
        let profile = s
            .open
            .as_ref()
            .unwrap()
            .items
            .iter()
            .position(|i| i.id == "moveToProfile")
            .unwrap();
        s.apply(MenuAction::Hover {
            level: 0,
            index: profile,
        });
        assert_eq!(s.open.as_ref().unwrap().path, [profile]);
        s.apply(MenuAction::Key(Nav::Leave));
        assert!(s.open.as_ref().unwrap().path.is_empty());
        s.apply(MenuAction::Key(Nav::Enter));
        assert_eq!(s.open.as_ref().unwrap().path, [profile]);
        // Escape closes the submenu, then the menu, choosing nothing.
        assert_eq!(s.apply(MenuAction::Key(Nav::Escape)), None);
        assert!(s.open.is_some());
        assert_eq!(s.apply(MenuAction::Key(Nav::Escape)), None);
        assert!(s.open.is_none());
    }

    #[test]
    fn a_selected_tab_opens_the_selection_menu() {
        let mut s = context_menus_fixture();
        s.apply(MenuAction::Open {
            kind: MenuKind::Tab("shop".into()),
            at: [0.0, 0.0],
        });
        assert!(matches!(s.open.as_ref().unwrap().kind, MenuKind::Tabs(_)));
        s.apply(MenuAction::Cancel);
        s.apply(MenuAction::Open {
            kind: MenuKind::Tab("news".into()),
            at: [0.0, 0.0],
        });
        assert!(s.selection.is_empty(), "another tab clears the selection");
    }

    #[test]
    fn update_by_id_reaches_every_level() {
        let mut items =
            vec![MenuItem::new("p", "P").children(vec![MenuItem::new("k", "Old").keep_open()])];
        let fresh = items_by_id(&[MenuItem::new("k", "New").checked(true)]);
        update_by_id(&mut items, &fresh);
        let child = &items[0].children.as_ref().unwrap()[0];
        assert_eq!((child.title.as_str(), child.checked), ("New", true));
    }
}
