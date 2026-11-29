// Ria original, no Ardia source.

//! `CommandSource`: what the menu and the dispatcher read from the browser, with the placeholder fixture.
//!
//! Ardia reads `BrowserState` (`state/browser`, `state/settings`, `state/bookmarks`, `state/windows`). Ria has no
//! browser store yet (captain order 2026-11-28: UI first), so the menu reads one [`Snapshot`] through
//! [`CommandSource`]. A store replaces [`Fixture`] with its own `snapshot`; nothing else changes.

use std::collections::BTreeMap;

/// The shortcut overrides of the settings: an item id and its recorded `[key, ...modifiers]`.
pub type Overrides = BTreeMap<String, Vec<String>>;

/// `PLATFORM_FEATURES` and `splitViewAvailable`: the features whose commands a build can hide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Features {
    pub split_view: bool,
    pub exports_bookmarks_and_passwords: bool,
    pub web_kit: bool,
    pub content_blocker: bool,
    pub mouse_shortcuts: bool,
    pub little_ardia_shortcut_from_any_app: bool,
}

/// `Window.kind`, and the settings or import window that `isUtilityWindowId` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowKind {
    Regular,
    Private,
    /// A Little Ardia window.
    Small,
    /// The settings or import window.
    Utility,
}

/// One window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub id: String,
    pub title: String,
    pub kind: WindowKind,
    pub profile: String,
    /// `tabLayoutOf`: the tabs are in the sidebar, not in the top strip.
    pub sidebar_tabs: bool,
    /// `tabsShownIn`: the tab list shows; `false` while it auto-hides.
    pub tabs_shown: bool,
    /// The tab of the peek that shows over the page, if one shows.
    pub peek: Option<String>,
    /// The tab that shows, if the window has one.
    pub tab: Option<Tab>,
}

/// The tab that shows in a window, with what the menu reads of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tab {
    pub id: String,
    pub title: String,
    /// Empty for a new tab that has no page yet.
    pub url: String,
    /// `isInternalTab`: an `ardia://` page.
    pub internal: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
    /// A pinned tab; `pinned_row` when it is in the pinned row, not a top-app tile.
    pub pinned: bool,
    pub pinned_row: bool,
    /// `awayFromPin`: a pinned tab that left its pinned URL.
    pub away_from_pin: bool,
    pub muted: bool,
    pub bookmarked: bool,
    pub reader_active: bool,
    pub reader_available: bool,
    pub in_split: bool,
    pub can_hide_elements: bool,
    pub on_web_kit: bool,
}

/// A bookmark or a folder of the menu (`MenuBookmark`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    /// `None` for a folder.
    pub url: Option<String>,
    pub children: Vec<Bookmark>,
}

impl Bookmark {
    pub fn link(id: &str, title: &str, url: &str) -> Bookmark {
        Bookmark {
            id: id.into(),
            title: title.into(),
            url: Some(url.into()),
            children: Vec::new(),
        }
    }

    pub fn folder(id: &str, title: &str, children: Vec<Bookmark>) -> Bookmark {
        Bookmark {
            id: id.into(),
            title: title.into(),
            url: None,
            children,
        }
    }
}

/// An id and a title: a profile, a closed tab or window, a closed group or an extension (`MenuEntry`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub title: String,
}

impl Entry {
    pub fn new(id: &str, title: &str) -> Entry {
        Entry {
            id: id.into(),
            title: title.into(),
        }
    }
}

/// What holds the keyboard focus. A text field and an engine tool get their keys before the menu
/// (`MenuTarget.validateMenuItem`, `MainMenu.editsText`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Responder {
    /// No view, or a view that edits nothing.
    Window,
    /// A page that does not edit text.
    Page,
    /// A native text field or a page field that edits text.
    EditingText,
    /// The developer tools or another engine tool.
    EngineTool,
}

/// Everything the menu state and the dispatcher read from the browser at one time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub features: Features,
    /// The ids and names of the profiles, in order.
    pub profiles: Vec<Entry>,
    /// Every window, in `windowOrder`.
    pub windows: Vec<Window>,
    /// The window that has the focus, if one has it.
    pub focused: Option<String>,
    pub responder: Responder,
    /// The boolean settings that the catalog toggles and the menu reads, by key.
    pub flags: BTreeMap<&'static str, bool>,
    /// The choice settings, by key: `appearance`, `bookmarksBar`, `addressBar`, `sidebarSide`.
    pub choices: BTreeMap<&'static str, String>,
    pub shortcuts: Overrides,
    pub mouse_shortcuts: Overrides,
    pub bookmark_folders: Vec<Entry>,
    pub recent_bookmarks: Vec<Bookmark>,
    pub bookmarks_bar: Vec<Bookmark>,
    pub other_bookmarks: Vec<Bookmark>,
    pub extensions: Vec<Entry>,
    pub downloads_in_progress: usize,
    /// The newest closed tabs and windows, newest first.
    pub recently_closed: Vec<Entry>,
    pub recently_closed_groups: Vec<Entry>,
    pub closed_windows: usize,
    /// The configured video tour and release notes URLs (`ACVideoTourURL`, `ACReleaseNotesURL`).
    pub video_tour_url: Option<String>,
    pub release_notes_url: Option<String>,
    /// A debug build: Help lists Show Onboarding.
    pub debug: bool,
}

impl Snapshot {
    /// A boolean setting; a missing key is off.
    pub fn flag(&self, key: &str) -> bool {
        self.flags.get(key).copied().unwrap_or(false)
    }

    /// A choice setting; a missing key is empty.
    pub fn choice(&self, key: &str) -> &str {
        self.choices.get(key).map_or("", String::as_str)
    }

    pub fn window(&self, id: &str) -> Option<&Window> {
        self.windows.iter().find(|w| w.id == id)
    }

    /// `focusedWindowOf`: the focused window, when it still exists.
    pub fn focused_window(&self) -> Option<&Window> {
        self.focused.as_deref().and_then(|id| self.window(id))
    }

    /// `resolveWindowId`: the requested window, else the focused one, else the first regular window.
    pub fn resolve_window(&self, requested: Option<&str>) -> Option<&Window> {
        requested
            .and_then(|id| self.window(id))
            .or_else(|| self.focused_window())
            .filter(|w| w.kind != WindowKind::Utility)
            .or_else(|| self.windows.iter().find(|w| w.kind == WindowKind::Regular))
    }

    /// `mainWindowFor`: the first regular window of a profile.
    pub fn main_window_for(&self, profile: &str) -> Option<&Window> {
        self.windows
            .iter()
            .find(|w| w.kind == WindowKind::Regular && w.profile == profile)
    }

    /// The profile ids, in order (`profileOrder`).
    pub fn profile_ids(&self) -> Vec<String> {
        self.profiles.iter().map(|p| p.id.clone()).collect()
    }
}

/// What the menu reads from the browser. A store implements it later; [`Fixture`] implements it now.
pub trait CommandSource {
    fn snapshot(&self) -> Snapshot;
}

/// The scope that a fixture puts the focused window in, so each dispatch path has one fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// A regular window on a web page.
    Page,
    /// A regular window on an internal page.
    Internal,
    /// A regular window whose tab has no page yet.
    Window,
    /// No window is open.
    App,
    /// A private window.
    Private,
    /// A Little Ardia window.
    Little,
    /// The settings window.
    Utility,
}

/// The placeholder source: two profiles, three windows, bookmarks, extensions and closed tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixture {
    pub scope: Scope,
}

impl Default for Fixture {
    fn default() -> Self {
        Fixture { scope: Scope::Page }
    }
}

impl CommandSource for Fixture {
    fn snapshot(&self) -> Snapshot {
        fixture(self.scope)
    }
}

fn page_tab() -> Tab {
    Tab {
        id: "tab-1".into(),
        title: "Rune: a native UI framework".into(),
        url: "https://example.com/rune".into(),
        can_go_back: true,
        reader_available: true,
        can_hide_elements: true,
        bookmarked: true,
        ..Tab::default()
    }
}

fn window(id: &str, title: &str, kind: WindowKind, tab: Option<Tab>) -> Window {
    Window {
        id: id.into(),
        title: title.into(),
        kind,
        profile: "personal".into(),
        sidebar_tabs: true,
        tabs_shown: true,
        peek: None,
        tab,
    }
}

fn focused_window(scope: Scope) -> Option<Window> {
    let (kind, tab) = match scope {
        Scope::App => return None,
        Scope::Page => (WindowKind::Regular, Some(page_tab())),
        Scope::Internal => (
            WindowKind::Regular,
            Some(Tab {
                url: "ardia://settings".into(),
                internal: true,
                bookmarked: false,
                ..page_tab()
            }),
        ),
        Scope::Window => (WindowKind::Regular, Some(Tab::default())),
        Scope::Private => (WindowKind::Private, Some(page_tab())),
        Scope::Little => (WindowKind::Small, Some(page_tab())),
        Scope::Utility => (WindowKind::Utility, None),
    };
    Some(window("focused", "Rune: a native UI framework", kind, tab))
}

fn fixture(scope: Scope) -> Snapshot {
    let mut windows = vec![
        window(
            "w-work",
            "Pull requests",
            WindowKind::Regular,
            Some(page_tab()),
        ),
        window(
            "w-news",
            "Hacker News",
            WindowKind::Regular,
            Some(page_tab()),
        ),
    ];
    let focused = focused_window(scope);
    let focused_id = focused.as_ref().map(|w| w.id.clone());
    windows.splice(0..0, focused);
    let flags = [
        ("showBookmarks", true),
        ("showFullUrl", false),
        ("minimalismMode", false),
        ("allowJavaScriptFromAppleEvents", false),
        ("openLinksInLittleArdia", true),
    ];
    let choices = [
        ("appearance", "auto"),
        ("bookmarksBar", "newTab"),
        ("addressBar", "toolbar"),
        ("sidebarSide", "left"),
    ];
    Snapshot {
        features: Features {
            split_view: true,
            exports_bookmarks_and_passwords: true,
            web_kit: false,
            content_blocker: true,
            mouse_shortcuts: true,
            little_ardia_shortcut_from_any_app: true,
        },
        profiles: vec![
            Entry::new("personal", "Personal"),
            Entry::new("work", "Work"),
        ],
        windows,
        focused: focused_id,
        responder: Responder::Page,
        flags: flags.into_iter().collect(),
        choices: choices
            .into_iter()
            .map(|(k, v)| (k, v.to_owned()))
            .collect(),
        shortcuts: Overrides::new(),
        mouse_shortcuts: [("back".to_owned(), vec!["mouse:4".to_owned()])].into(),
        bookmark_folders: vec![
            Entry::new("bar", "Bookmarks Bar"),
            Entry::new("other", "Other Bookmarks"),
            Entry::new("f-read", "Reading"),
        ],
        recent_bookmarks: vec![
            Bookmark::link("b-rune", "Rune", "https://github.com/anomalyco/rune"),
            Bookmark::link("b-docs", "Rust documentation", "https://doc.rust-lang.org"),
        ],
        bookmarks_bar: vec![
            Bookmark::link("b-rune", "Rune", "https://github.com/anomalyco/rune"),
            Bookmark::folder(
                "f-read",
                "Reading",
                vec![Bookmark::link(
                    "b-hn",
                    "Hacker News",
                    "https://news.ycombinator.com",
                )],
            ),
        ],
        other_bookmarks: Vec::new(),
        extensions: vec![
            Entry::new("ext-ublock", "uBlock Origin"),
            Entry::new("ext-1pass", "1Password"),
        ],
        downloads_in_progress: 1,
        recently_closed: vec![
            Entry::new("c-tab-1", "Release notes"),
            Entry::new("c-win-1", "Window with 3 tabs"),
        ],
        recently_closed_groups: vec![Entry::new("c-group-1", "Research (4 Tabs)")],
        closed_windows: 1,
        video_tour_url: Some("https://example.com/ria/video-tour".into()),
        release_notes_url: Some("https://example.com/ria/release-notes".into()),
        debug: cfg!(debug_assertions),
    }
}
