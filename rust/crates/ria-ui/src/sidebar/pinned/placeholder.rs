// Ported from ardia apps/browser/src/state/pins/hooks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placeholder data for the pinned grid: the tiles, the tile folders, the open folder panel and the four settings
//! that the faces read. A later port of `state/pins/hooks`, `state/pins/tileFolders`, `state/sidebar/tileFolderUi`
//! and `state/browser/store` replaces each trait with its store.
//!
//! Changes from Ardia:
//! - Ardia reads each fact in a hook. Here a view takes the facts through [`PinnedSource`], [`FolderSource`],
//!   [`FolderPanelState`] and [`PinnedSettings`], and [`PinnedFixture`] gives all four.
//! - The fixture lives in a thread local, as the placeholder of the live cards does, so the handlers of a view
//!   change it with [`update`].

use std::cell::RefCell;

use ria_state::shared::unread::{Unread, unread_count};

use crate::sidebar::kit::hover::Rect;
use crate::sidebar::kit::placeholder::{PageEngine, TabFacts};
use crate::unread::source::UnreadSource;

/// The window of the fixtures.
pub const WINDOW: &str = "w1";

/// One cell of the grid: a pinned tab or a tile folder (`folderIdOfCell`, `state/pins/tileFolders.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileEntry {
    Tab(String),
    Folder { id: String },
}

/// What a tile shows of its tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileData {
    pub title: String,
    pub url: String,
    pub favicon: Option<String>,
    pub custom_icon: Option<String>,
    pub profile_id: String,
    /// The tab is the active tab of the window (`useIsActiveTab`).
    pub active: bool,
    /// The tab is in the selection of the window (`useIsSelected`).
    pub selected: bool,
    pub sleeping: bool,
    pub playing: bool,
    pub muted: bool,
    pub pip: bool,
    pub unread: usize,
    /// The top app has no page open (`isClosedTopApp`, `state/sidebar/rowState.ts`).
    pub closed: bool,
}

impl TabFacts for TileData {
    fn url(&self) -> &str {
        &self.url
    }
    fn sleeping(&self) -> bool {
        self.sleeping
    }
    fn faded(&self) -> bool {
        false
    }
    fn engine(&self) -> Option<PageEngine> {
        None
    }
    fn favicon(&self) -> Option<&str> {
        self.favicon.as_deref()
    }
    fn custom_icon(&self) -> Option<&str> {
        self.custom_icon.as_deref()
    }
    fn profile_id(&self) -> Option<&str> {
        Some(&self.profile_id)
    }
    fn playing_audio(&self) -> bool {
        self.playing
    }
    fn muted(&self) -> bool {
        self.muted
    }
    fn pip_open(&self) -> bool {
        self.pip
    }
    fn unread_count(&self) -> usize {
        self.unread
    }
}

/// The look of the selected top app (`Settings["selectedTopApp"]`, `state/settings/settings.ts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TopAppLook {
    #[default]
    Ring,
    Fill,
    Outline,
}

/// The open folder panel of a window (`Open`, `tileFolderUi.ts:10`).
#[derive(Clone, Debug, PartialEq)]
pub struct FolderPanel {
    pub window: String,
    pub folder: String,
    /// The tile of the folder in the window, as `measureRow` gives it.
    pub anchor: Rect,
}

/// The tiles of the grid (`state/pins/hooks`, `state/browser/hooks`).
pub trait PinnedSource {
    fn tiles(&self) -> Vec<TileEntry>;
    fn tile(&self, id: &str) -> Option<TileData>;
}

/// The tile folders (`useTileFolderMembers`, `useTileFolderLabel`, `useShownFolderTab`).
pub trait FolderSource {
    fn members(&self, window: &str, folder: &str) -> Vec<String>;
    fn label(&self, window: &str, folder: &str) -> String;
    /// The active tab of the window when it is in the folder (`pins/hooks.ts:18-24`).
    fn shown_tab(&self, window: &str, folder: &str) -> Option<String>;
}

/// The folder panel store (`useFolderPanel`, `tileFolderUi.ts:12-55`).
pub trait FolderPanelState {
    fn open(&self, window: &str) -> Option<FolderPanel>;
    fn open_at(&mut self, window: &str, folder: &str, anchor: Rect);
    fn close(&mut self);
}

/// The settings that the grid and the faces read.
pub trait PinnedSettings {
    fn balanced_top_apps(&self) -> bool;
    fn top_app_look(&self) -> TopAppLook;
    fn show_top_app_badges(&self) -> bool;
    fn quiet_rows(&self) -> bool;
}

/// A tile folder of the fixture.
#[derive(Clone, Debug, PartialEq)]
pub struct FixtureFolder {
    pub id: String,
    pub name: String,
    pub members: Vec<String>,
}

/// The placeholder of every trait of this module.
#[derive(Clone, Debug, PartialEq)]
pub struct PinnedFixture {
    pub cells: Vec<TileEntry>,
    pub tabs: Vec<(String, TileData)>,
    pub folders: Vec<FixtureFolder>,
    pub panel: Option<FolderPanel>,
    /// The folder whose menu shows, and the point of the press that opened it.
    pub menu: Option<(String, [f32; 2])>,
    /// The tile or the member row under the pointer.
    pub hovered: Option<String>,
    /// The frame of the sidebar root in the window (`controller.root.measureInWindow`).
    pub root: Option<Rect>,
    /// The frame of each folder tile in the window (`registerRow`).
    pub rows: Vec<(String, Rect)>,
    pub balanced: bool,
    pub look: TopAppLook,
    pub badges: bool,
    pub quiet: bool,
}

fn tab(id: &str, title: &str, url: &str, change: impl FnOnce(&mut TileData)) -> (String, TileData) {
    let mut data = TileData {
        title: title.to_owned(),
        url: url.to_owned(),
        profile_id: "default".to_owned(),
        ..TileData::default()
    };
    change(&mut data);
    (id.to_owned(), data)
}

/// The folder of the fixtures.
pub const FOLDER: &str = "f1";

/// The cells of the fixture: 4 tabs and 1 folder of 3 tabs.
pub fn fixture_tiles() -> Vec<TileEntry> {
    ["mail", "docs", "notes", "music"]
        .into_iter()
        .map(|id| TileEntry::Tab(id.to_owned()))
        .chain([TileEntry::Folder {
            id: FOLDER.to_owned(),
        }])
        .collect()
}

/// The members of the folder of the fixture, in order.
pub fn fixture_folder_members() -> Vec<String> {
    ["github", "linear", "figma"].map(str::to_owned).to_vec()
}

impl Default for PinnedFixture {
    /// The fixture: a selected tab, a sleeping tab, a muted tab with 2 unread, and a folder whose member is the
    /// active tab of the window, so the folder shows it.
    fn default() -> PinnedFixture {
        PinnedFixture {
            cells: fixture_tiles(),
            tabs: vec![
                tab("mail", "Inbox", "https://mail.google.com/mail/u/0/", |_| {}),
                tab("docs", "Docs", "https://docs.google.com/", |t| {
                    t.selected = true
                }),
                tab("notes", "Notes", "https://notion.so/", |t| {
                    t.sleeping = true
                }),
                tab("music", "Music", "https://music.apple.com/", |t| {
                    t.muted = true;
                    t.unread = 2;
                }),
                tab("github", "Pull requests", "https://github.com/pulls", |t| {
                    t.active = true
                }),
                tab("linear", "Linear", "https://linear.app/", |_| {}),
                tab("figma", "Figma", "https://figma.com/", |t| {
                    t.sleeping = true
                }),
            ],
            folders: vec![FixtureFolder {
                id: FOLDER.to_owned(),
                name: "Work".to_owned(),
                members: fixture_folder_members(),
            }],
            panel: None,
            menu: None,
            hovered: None,
            root: None,
            rows: Vec::new(),
            balanced: false,
            look: TopAppLook::Ring,
            badges: true,
            quiet: false,
        }
    }
}

impl PinnedFixture {
    fn folder(&self, folder: &str) -> Option<&FixtureFolder> {
        self.folders.iter().find(|f| f.id == folder)
    }

    /// `clickTab`: `id` becomes the active tab, and the selection clears.
    pub fn activate(&mut self, id: &str) {
        for (tab, data) in &mut self.tabs {
            data.active = tab == id;
            data.selected = false;
        }
    }

    /// `pinTabs(members, false)`: the members of the folder leave the grid with their folder.
    pub fn unpin_folder(&mut self, folder: &str) {
        self.cells
            .retain(|c| !matches!(c, TileEntry::Folder { id } if id == folder));
        self.folders.retain(|f| f.id != folder);
    }

    /// `dissolveTileFolder`: the members take the place of their folder as tiles.
    pub fn dissolve_folder(&mut self, folder: &str) {
        let members = self
            .folder(folder)
            .map(|f| f.members.clone())
            .unwrap_or_default();
        if let Some(at) = self
            .cells
            .iter()
            .position(|c| matches!(c, TileEntry::Folder { id } if id == folder))
        {
            self.cells
                .splice(at..=at, members.into_iter().map(TileEntry::Tab));
        }
        self.folders.retain(|f| f.id != folder);
    }

    /// The frame of the folder tile `folder`, as `measureRow` gives it.
    pub fn measure_row(&self, folder: &str) -> Option<Rect> {
        self.rows
            .iter()
            .find(|(id, _)| id == folder)
            .map(|(_, r)| *r)
    }

    /// `registerRow`: keep the frame of a folder tile.
    pub fn register_row(&mut self, folder: &str, frame: Rect) {
        match self.rows.iter_mut().find(|(id, _)| id == folder) {
            Some((_, r)) => *r = frame,
            None => self.rows.push((folder.to_owned(), frame)),
        }
    }
}

impl PinnedSource for PinnedFixture {
    fn tiles(&self) -> Vec<TileEntry> {
        self.cells.clone()
    }
    fn tile(&self, id: &str) -> Option<TileData> {
        self.tabs
            .iter()
            .find(|(t, _)| t == id)
            .map(|(_, d)| d.clone())
    }
}

impl FolderSource for PinnedFixture {
    fn members(&self, _window: &str, folder: &str) -> Vec<String> {
        self.folder(folder)
            .map(|f| f.members.clone())
            .unwrap_or_default()
    }
    fn label(&self, _window: &str, folder: &str) -> String {
        self.folder(folder)
            .map(|f| f.name.clone())
            .unwrap_or_default()
    }
    fn shown_tab(&self, window: &str, folder: &str) -> Option<String> {
        self.members(window, folder)
            .into_iter()
            .find(|id| self.tile(id).is_some_and(|t| t.active))
    }
}

impl FolderPanelState for PinnedFixture {
    fn open(&self, window: &str) -> Option<FolderPanel> {
        self.panel.clone().filter(|p| p.window == window)
    }
    fn open_at(&mut self, window: &str, folder: &str, anchor: Rect) {
        self.panel = Some(FolderPanel {
            window: window.to_owned(),
            folder: folder.to_owned(),
            anchor,
        });
    }
    fn close(&mut self) {
        self.panel = None;
    }
}

impl PinnedSettings for PinnedFixture {
    fn balanced_top_apps(&self) -> bool {
        self.balanced
    }
    fn top_app_look(&self) -> TopAppLook {
        self.look
    }
    fn show_top_app_badges(&self) -> bool {
        self.badges
    }
    fn quiet_rows(&self) -> bool {
        self.quiet
    }
}

/// The unread badge of a tile reads the count of its tab (`useTabUnread`).
pub struct TileUnread<'a> {
    pub fixture: &'a dyn PinnedSource,
    pub dark: bool,
}

impl UnreadSource for TileUnread<'_> {
    fn unread(&self, tab_id: &str) -> Option<Unread> {
        let count = self.fixture.tile(tab_id)?.unread;
        if count == 0 {
            None
        } else {
            unread_count(count as f64, false)
        }
    }
    fn dark(&self) -> bool {
        self.dark
    }
}

thread_local! {
    static FIXTURE: RefCell<PinnedFixture> = RefCell::new(PinnedFixture::default());
}

/// The fixture as it is now.
pub fn fixture() -> PinnedFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the fixture.
pub fn update(change: impl FnOnce(&mut PinnedFixture)) {
    FIXTURE.with(|f| change(&mut f.borrow_mut()));
}

/// Put the fixture back in its first state.
pub fn reset() {
    update(|f| *f = PinnedFixture::default());
}
