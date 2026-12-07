// Ria original, no Ardia source.

//! The placeholder providers of the screens (captain order 2026-11-28: UI first, stores later).
//!
//! One trait per data family that a screen needs now and a `ria-state` store replaces later. [`Seed`] is the one
//! in-memory implementation: fixed, realistic rows, with every state a screen must draw (two windows, a pinned tab, a
//! long title, an empty list, an error row). A screen reads only through [`Providers`] (`ui.tabs()`, `ui.bookmarks()`,
//! ...). A store slice swaps one family's implementation and deletes nothing in a screen.
//!
//! A screen issue may add fields to the rows of its own family. It does not change a trait's method list without
//! every screen that reads it.

use std::cell::RefCell;
use std::rc::Rc;

use crate::find::find_bar::{FindHost, RecordingHost};

/// A row of a list: the one shape every family's rows share, so a screen lists rows before its own fields exist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub detail: String,
}
impl Row {
    fn new(id: &str, title: &str, detail: &str) -> Row {
        Row {
            id: id.to_owned(),
            title: title.to_owned(),
            detail: detail.to_owned(),
        }
    }
}

/// A tab of a window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub row: Row,
    pub window: usize,
    pub url: String,
    pub pinned: bool,
    pub active: bool,
}

/// A bookmark, a folder or a separator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub row: Row,
    pub url: String,
    pub folder: Option<String>,
}

/// One download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub row: Row,
    pub url: String,
    pub state: DownloadState,
    /// Bytes done and bytes total; the total is 0 while it is unknown.
    pub progress: (u64, u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    InProgress,
    Done,
    Cancelled,
    Failed,
}

/// One visited page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub row: Row,
    pub url: String,
    /// Unix seconds.
    pub at: i64,
}

/// A profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub row: Row,
    pub color: usize,
    pub incognito: bool,
}

/// One setting: a key, its value as text and its section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub row: Row,
    pub section: String,
}

/// One step of the first-run flow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnboardingStep {
    pub row: Row,
    pub index: usize,
}

/// A plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plugin {
    pub row: Row,
    pub version: String,
    pub enabled: bool,
}

/// An extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extension {
    pub row: Row,
    pub version: String,
    pub enabled: bool,
}

/// A live item (a calendar event or a live folder entry).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveItem {
    pub row: Row,
    /// Unix seconds.
    pub at: i64,
    pub done: bool,
}

/// A media session of a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaSession {
    pub row: Row,
    pub playing: bool,
    pub muted: bool,
}

/// One site and its permissions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub row: Row,
    pub origin: String,
    pub blocked: u32,
}

/// One suggestion of the omnibox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub row: Row,
    pub url: String,
    pub kind: SuggestionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestionKind {
    History,
    Bookmark,
    Search,
    Tab,
}

/// A tab list of every window.
pub trait Tabs {
    fn tabs(&self) -> Vec<Tab>;
    /// The tabs of one window.
    fn tabs_of(&self, window: usize) -> Vec<Tab> {
        self.tabs()
            .into_iter()
            .filter(|tab| tab.window == window)
            .collect()
    }
    /// The recently closed tabs, the last closed first (`closedTabs`). A list with no store has none.
    fn closed(&self) -> Vec<Tab> {
        Vec::new()
    }
}

/// The bookmarks tree as a flat list in display order.
pub trait Bookmarks {
    fn bookmarks(&self) -> Vec<Bookmark>;
}

pub trait Downloads {
    fn downloads(&self) -> Vec<Download>;
}

pub trait History {
    fn visits(&self) -> Vec<Visit>;
}

pub trait Profiles {
    fn profiles(&self) -> Vec<Profile>;
}

pub trait Settings {
    fn settings(&self) -> Vec<Setting>;
    fn setting(&self, key: &str) -> Option<Setting> {
        self.settings()
            .into_iter()
            .find(|setting| setting.row.id == key)
    }
}

pub trait Onboarding {
    fn steps(&self) -> Vec<OnboardingStep>;
}

pub trait Plugins {
    fn plugins(&self) -> Vec<Plugin>;
}

pub trait Extensions {
    fn extensions(&self) -> Vec<Extension>;
}

pub trait Live {
    fn live_items(&self) -> Vec<LiveItem>;
}

pub trait Media {
    fn sessions(&self) -> Vec<MediaSession>;
}

pub trait Sites {
    fn sites(&self) -> Vec<Site>;
}

pub trait OmniboxSuggest {
    fn suggest(&self, _input: &str) -> Vec<Suggestion> {
        self.suggestions()
    }
    fn suggestions(&self) -> Vec<Suggestion>;
}

/// The families of [`Providers`], for a route argument that names a family (`provider::first`).
pub const TABS: &str = "tabs";
pub const BOOKMARKS: &str = "bookmarks";
pub const DOWNLOADS: &str = "downloads";
pub const HISTORY: &str = "history";
pub const PROFILES: &str = "profiles";
pub const SETTINGS: &str = "settings";
pub const ONBOARDING: &str = "onboarding";
pub const PLUGINS: &str = "plugins";
pub const EXTENSIONS: &str = "extensions";
pub const LIVE: &str = "live";
pub const MEDIA: &str = "media";
pub const SITES: &str = "sites";
pub const SUGGESTIONS: &str = "suggestions";

/// The in-memory placeholder data of every family.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seed;

/// The providers of one window: one implementation per family.
#[derive(Clone)]
pub struct Providers {
    tabs: Rc<dyn Tabs>,
    bookmarks: Rc<dyn Bookmarks>,
    downloads: Rc<dyn Downloads>,
    history: Rc<dyn History>,
    profiles: Rc<dyn Profiles>,
    settings: Rc<dyn Settings>,
    onboarding: Rc<dyn Onboarding>,
    plugins: Rc<dyn Plugins>,
    extensions: Rc<dyn Extensions>,
    live: Rc<dyn Live>,
    media: Rc<dyn Media>,
    sites: Rc<dyn Sites>,
    /// The page search of the find bar; it keeps the page's later answer for `FindHost::result`.
    find: Rc<RefCell<dyn FindHost>>,
    suggestions: Rc<dyn OmniboxSuggest>,
}

impl Default for Providers {
    fn default() -> Self {
        Providers {
            tabs: Rc::new(Seed),
            bookmarks: Rc::new(Seed),
            downloads: Rc::new(Seed),
            history: Rc::new(Seed),
            profiles: Rc::new(Seed),
            settings: Rc::new(Seed),
            onboarding: Rc::new(Seed),
            plugins: Rc::new(Seed),
            extensions: Rc::new(Seed),
            live: Rc::new(Seed),
            media: Rc::new(Seed),
            sites: Rc::new(Seed),
            find: Rc::new(RefCell::new(RecordingHost::default())),
            suggestions: Rc::new(Seed),
        }
    }
}

impl Providers {
    /// The value of the first row of a family: what a route argument with no value opens
    /// (`settings-site` opens the first site). The empty string for an empty or unknown family.
    pub fn first(&self, family: &str) -> String {
        let id = |row: &Row| row.id.clone();
        match family {
            TABS => self
                .tabs()
                .tabs()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            BOOKMARKS => self
                .bookmarks()
                .bookmarks()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            DOWNLOADS => self
                .downloads()
                .downloads()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            HISTORY => self
                .history()
                .visits()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            PROFILES => self
                .profiles()
                .profiles()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            SETTINGS => self
                .settings()
                .settings()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            ONBOARDING => self
                .onboarding()
                .steps()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            PLUGINS => self
                .plugins()
                .plugins()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            EXTENSIONS => self
                .extensions()
                .extensions()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            LIVE => self
                .live()
                .live_items()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            MEDIA => self
                .media()
                .sessions()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            SITES => self
                .sites()
                .sites()
                .first()
                .map_or_else(String::new, |row| row.origin.clone()),
            SUGGESTIONS => self
                .suggestions()
                .suggestions()
                .first()
                .map_or_else(String::new, |row| id(&row.row)),
            _ => String::new(),
        }
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn tabs(&self) -> &dyn Tabs {
        &*self.tabs
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_tabs(&mut self, provider: Rc<dyn Tabs>) {
        self.tabs = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn bookmarks(&self) -> &dyn Bookmarks {
        &*self.bookmarks
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_bookmarks(&mut self, provider: Rc<dyn Bookmarks>) {
        self.bookmarks = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn downloads(&self) -> &dyn Downloads {
        &*self.downloads
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_downloads(&mut self, provider: Rc<dyn Downloads>) {
        self.downloads = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn history(&self) -> &dyn History {
        &*self.history
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_history(&mut self, provider: Rc<dyn History>) {
        self.history = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn profiles(&self) -> &dyn Profiles {
        &*self.profiles
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_profiles(&mut self, provider: Rc<dyn Profiles>) {
        self.profiles = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn settings(&self) -> &dyn Settings {
        &*self.settings
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_settings(&mut self, provider: Rc<dyn Settings>) {
        self.settings = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn onboarding(&self) -> &dyn Onboarding {
        &*self.onboarding
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_onboarding(&mut self, provider: Rc<dyn Onboarding>) {
        self.onboarding = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn plugins(&self) -> &dyn Plugins {
        &*self.plugins
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_plugins(&mut self, provider: Rc<dyn Plugins>) {
        self.plugins = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn extensions(&self) -> &dyn Extensions {
        &*self.extensions
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_extensions(&mut self, provider: Rc<dyn Extensions>) {
        self.extensions = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn live(&self) -> &dyn Live {
        &*self.live
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_live(&mut self, provider: Rc<dyn Live>) {
        self.live = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn media(&self) -> &dyn Media {
        &*self.media
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_media(&mut self, provider: Rc<dyn Media>) {
        self.media = provider;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn sites(&self) -> &dyn Sites {
        &*self.sites
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_sites(&mut self, provider: Rc<dyn Sites>) {
        self.sites = provider;
    }

    /// The page search of the find bar.
    pub fn find(&self) -> &RefCell<dyn FindHost> {
        &self.find
    }

    /// Put the page search of the engine in place of the recording placeholder.
    pub fn set_find(&mut self, host: Rc<RefCell<dyn FindHost>>) {
        self.find = host;
    }

    /// The provider of the family. A screen reads through this, never through `Seed`.
    pub fn suggestions(&self) -> &dyn OmniboxSuggest {
        &*self.suggestions
    }

    /// Put a store implementation in place of the seed of one family. No screen changes.
    pub fn set_suggestions(&mut self, provider: Rc<dyn OmniboxSuggest>) {
        self.suggestions = provider;
    }
}

/// The value of the first seed row of a family: what a route argument with no value opens.
pub fn first(family: &str) -> String {
    Providers::default().first(family)
}

impl Tabs for Seed {
    fn tabs(&self) -> Vec<Tab> {
        vec![
            Tab {
                row: Row::new("tab-1", "Ria", "The Rust and Rune port of Ardia"),
                window: 1,
                url: "https://github.com/i098/ria".into(),
                pinned: true,
                active: true,
            },
            Tab {
                row: Row::new(
                    "tab-2",
                    "A very long tab title that the strip must cut with an ellipsis, and then some more words",
                    "",
                ),
                window: 1,
                url: "https://example.com/a/very/long/address/that/does/not/fit/in/the/toolbar"
                    .into(),
                pinned: false,
                active: false,
            },
            Tab {
                row: Row::new("tab-3", "Example Domain", ""),
                window: 2,
                url: "https://example.com/".into(),
                pinned: false,
                active: true,
            },
        ]
    }
}

impl Bookmarks for Seed {
    fn bookmarks(&self) -> Vec<Bookmark> {
        vec![
            Bookmark {
                row: Row::new("bm-1", "Ria", ""),
                url: "https://github.com/i098/ria".into(),
                folder: None,
            },
            Bookmark {
                row: Row::new("bm-2", "Rust", ""),
                url: "https://www.rust-lang.org/".into(),
                folder: Some("bm-folder".into()),
            },
        ]
    }
}

impl Downloads for Seed {
    fn downloads(&self) -> Vec<Download> {
        vec![
            Download {
                row: Row::new("dl-1", "ria-0.1.dmg", "from github.com"),
                url: "https://github.com/i098/ria/releases/ria-0.1.dmg".into(),
                state: DownloadState::InProgress,
                progress: (4_194_304, 16_777_216),
            },
            Download {
                row: Row::new("dl-2", "notes.pdf", "from example.com"),
                url: "https://example.com/notes.pdf".into(),
                state: DownloadState::Done,
                progress: (204_800, 204_800),
            },
            // The error row: the popover shows it with its retry action.
            Download {
                row: Row::new("dl-3", "archive.zip", "Network error"),
                url: "https://example.com/archive.zip".into(),
                state: DownloadState::Failed,
                progress: (0, 0),
            },
        ]
    }
}

impl History for Seed {
    fn visits(&self) -> Vec<Visit> {
        // An empty list: the History page shows its empty state.
        Vec::new()
    }
}

impl Profiles for Seed {
    fn profiles(&self) -> Vec<Profile> {
        vec![
            Profile {
                row: Row::new("p-1", "Work", ""),
                color: 0,
                incognito: false,
            },
            Profile {
                row: Row::new("p-2", "Personal", ""),
                color: 3,
                incognito: false,
            },
            Profile {
                row: Row::new("p-3", "Private", ""),
                color: 5,
                incognito: true,
            },
        ]
    }
}

impl Settings for Seed {
    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting {
                row: Row::new("general.home", "Home page", "new-tab"),
                section: "general".into(),
            },
            Setting {
                row: Row::new("general.search", "Search engine", "Google"),
                section: "general".into(),
            },
            Setting {
                row: Row::new("tabs.layout", "Tab layout", "sidebar"),
                section: "tabs".into(),
            },
            Setting {
                row: Row::new("appearance.theme", "Theme", "system"),
                section: "appearance".into(),
            },
        ]
    }
}

impl Onboarding for Seed {
    fn steps(&self) -> Vec<OnboardingStep> {
        vec![
            OnboardingStep {
                row: Row::new("intro", "Welcome", ""),
                index: 0,
            },
            OnboardingStep {
                row: Row::new("home", "Default browser", ""),
                index: 1,
            },
            OnboardingStep {
                row: Row::new("layout", "Tabs", ""),
                index: 2,
            },
            OnboardingStep {
                row: Row::new("outro", "All set", ""),
                index: 3,
            },
        ]
    }
}

impl Plugins for Seed {
    fn plugins(&self) -> Vec<Plugin> {
        vec![
            Plugin {
                row: Row::new("notes", "Notes", "Take a note in the side panel"),
                version: "1.2.0".into(),
                enabled: true,
            },
            Plugin {
                row: Row::new("reader", "Reader", "Read a page without its clutter"),
                version: "0.4.1".into(),
                enabled: false,
            },
        ]
    }
}

impl Extensions for Seed {
    fn extensions(&self) -> Vec<Extension> {
        vec![
            Extension {
                row: Row::new("abc", "Block ads", "Blocks ad requests"),
                version: "2.0.0".into(),
                enabled: true,
            },
            Extension {
                row: Row::new("def", "Dark mode", "A dark theme for every page"),
                version: "1.0.3".into(),
                enabled: false,
            },
        ]
    }
}

impl Live for Seed {
    fn live_items(&self) -> Vec<LiveItem> {
        vec![
            LiveItem {
                row: Row::new("live-1", "Stand-up", "in 10 minutes"),
                at: 1_700_000_000,
                done: false,
            },
            LiveItem {
                row: Row::new("live-2", "Review", "done"),
                at: 1_699_999_000,
                done: true,
            },
        ]
    }
}

impl Media for Seed {
    fn sessions(&self) -> Vec<MediaSession> {
        vec![
            MediaSession {
                row: Row::new("m-1", "Song", ""),
                playing: true,
                muted: false,
            },
            MediaSession {
                row: Row::new("m-2", "Meeting", ""),
                playing: false,
                muted: true,
            },
        ]
    }
}

impl Sites for Seed {
    fn sites(&self) -> Vec<Site> {
        vec![
            Site {
                row: Row::new("example.com", "Example Domain", ""),
                origin: "https://example.com".into(),
                blocked: 0,
            },
            Site {
                row: Row::new("github.com", "GitHub", "3 blocked"),
                origin: "https://github.com".into(),
                blocked: 3,
            },
        ]
    }
}

impl OmniboxSuggest for Seed {
    fn suggestions(&self) -> Vec<Suggestion> {
        vec![
            Suggestion {
                row: Row::new("s-1", "Ria", ""),
                url: "https://github.com/i098/ria".into(),
                kind: SuggestionKind::Bookmark,
            },
            Suggestion {
                row: Row::new("s-2", "Rust", ""),
                url: "https://www.rust-lang.org/".into(),
                kind: SuggestionKind::History,
            },
            Suggestion {
                row: Row::new("s-3", "rust book", "Search"),
                url: "https://www.google.com/search?q=rust+book".into(),
                kind: SuggestionKind::Search,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_rows_cover_every_state_a_screen_draws() {
        let tabs = Seed.tabs();
        // Two windows.
        assert_eq!(
            tabs.iter()
                .map(|tab| tab.window)
                .collect::<std::collections::BTreeSet<_>>(),
            [1, 2].into()
        );
        // A pinned tab and a long title.
        assert!(tabs.iter().any(|tab| tab.pinned));
        assert!(tabs.iter().any(|tab| tab.row.title.chars().count() > 40));
        // An empty list.
        assert!(Seed.visits().is_empty());
        // An error row.
        assert!(
            Seed.downloads()
                .iter()
                .any(|download| download.state == DownloadState::Failed)
        );
    }

    #[test]
    fn every_family_has_a_first_row_for_a_route_argument() {
        for family in [
            TABS,
            BOOKMARKS,
            DOWNLOADS,
            PROFILES,
            SETTINGS,
            ONBOARDING,
            PLUGINS,
            EXTENSIONS,
            LIVE,
            MEDIA,
            SITES,
            SUGGESTIONS,
        ] {
            assert!(!first(family).is_empty(), "{family}");
        }
        // History is the empty family, so its routes never take an argument.
        assert!(first(HISTORY).is_empty());
        assert_eq!(first("no-such-family"), "");
    }

    #[test]
    fn a_store_can_swap_one_family() {
        struct Empty;
        impl Bookmarks for Empty {
            fn bookmarks(&self) -> Vec<Bookmark> {
                Vec::new()
            }
        }
        let mut providers = Providers::default();
        assert!(!providers.bookmarks().bookmarks().is_empty());
        providers.set_bookmarks(Rc::new(Empty));
        // The reader did not change and the other families did not either.
        assert!(providers.bookmarks().bookmarks().is_empty());
        assert!(!providers.tabs().tabs().is_empty());
    }

    #[test]
    fn helpers_read_the_family() {
        assert_eq!(Seed.tabs_of(1).len(), 2);
        assert_eq!(
            Seed.setting("tabs.layout")
                .map(|setting| setting.row.detail),
            Some("sidebar".into())
        );
        assert_eq!(Seed.setting("no.such"), None);
        assert_eq!(Seed.suggest("ri").len(), 3);
    }
}
