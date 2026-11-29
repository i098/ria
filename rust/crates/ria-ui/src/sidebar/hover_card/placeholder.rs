// Ria original, no Ardia source.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placeholder data for the hover card: the facts and actions that the stores give the card, and the fixtures
//! that show it. A later port of `state/sidebar/sidebarUi`, `state/sidebar/hooks`, `state/sidebar/tileFolderUi`,
//! `state/sidebar/groupPanelRows`, `state/browser/store`, `state/pins/*`, `state/splits/*`, `state/media/media`,
//! `state/bookmarks/hooks` and `state/windows/nativeWindow` replaces each trait with its store.
//!
//! Changes from the issue's list:
//! - The hover itself (`hover`, `set_hover_space`, `dismiss_hover`, `hold_hover`) is the kit's [`HoverStore`],
//!   which already ports `state/sidebar/hover.ts`, so the traits here do not repeat it.
//! - The orphan check is [`super::card::hover_orphaned`] over these facts, as `useHoverOrphaned` reads the store.
//! - One [`CardFixture`] holds every fixture; [`fixture_card`] picks the row that a scene hovers.

use std::collections::BTreeSet;

use ria_state::browser::SidebarSide;
use ria_state::sidebar::{Target, TargetKind};

use crate::sidebar::kit::hover::{HoverCardFrame, HoverStore, Rect, hover_card_at};
use crate::sidebar::kit::placeholder::{HoverFeed, HoverTiming, RowAnchors, anchor};

/// The window of the route.
pub const WINDOW: &str = "w1";

/// A tab as the card reads it (`Tab` of `state/browser/types`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardTab {
    pub id: String,
    pub title: String,
    pub custom_title: Option<String>,
    pub url: String,
    pub favicon: Option<String>,
    pub custom_icon: Option<String>,
    pub profile_id: String,
    pub pinned: bool,
    pub pinned_url: Option<String>,
    pub sleeping: bool,
    /// `lastActiveAt`, in milliseconds.
    pub last_active_at: f64,
}

/// A key responder that the panel saved (`saveKeyResponder`, `state/windows/nativeWindow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedResponder(pub u32);

/// The window that the card opens in (`sidebarUi`, `settings`, `dockMotion`).
pub trait CardWindow {
    /// `showTabHoverMenu`.
    fn hover_cards(&self) -> bool;
    /// The tab shows the mini player with media controls (`usePinnedWithMediaControls` and a playing session).
    fn media_controls(&self, tab: &str) -> bool;
    fn sidebar_side(&self) -> SidebarSide;
    fn sidebar_width(&self) -> f32;
    /// The `[left, right]` of the peek panel, when the sidebar peeks (`usePeekSpan`).
    fn peek_span(&self) -> Option<[f32; 2]>;
}

/// The facts of a tab card.
pub trait CardFacts {
    fn tab(&self, id: &str) -> Option<CardTab>;
    /// `useIsShownTab`.
    fn active(&self, window: &str, tab: &str) -> bool;
    fn bookmarked(&self, url: &str) -> bool;
    fn bookmarks_shown(&self) -> bool;
    /// `splitViewAvailable`.
    fn split_available(&self) -> bool;
    /// The tab plays a video, or its picture in picture is open.
    fn video(&self, tab: &str) -> bool;
    fn pip(&self, tab: &str) -> bool;
    /// `showFullUrlInTabHoverMenu`.
    fn full_url_in_card(&self) -> bool;
}

/// The actions of a tab card.
pub trait CardActions {
    fn toggle_pin(&mut self, tab: &str);
    fn toggle_bookmark(&mut self, window: &str, tab: &str);
    fn open_in_split(&mut self, tab: &str);
    fn toggle_pip(&mut self, tab: &str);
    fn return_to_pinned_url(&mut self, tab: &str);
    fn click_tab(&mut self, window: &str, tab: &str);
    /// `noteTabHoverCardPress(reset)`.
    fn note_card_press(&mut self, reset: bool);
}

/// The facts of a folder peek (`state/pins/hooks`, `state/sidebar/tileFolderUi`).
pub trait FolderPeek {
    fn folder_exists(&self, window: &str, folder: &str) -> bool;
    fn label(&self, window: &str, folder: &str) -> String;
    fn members(&self, window: &str, folder: &str) -> Vec<String>;
    /// The folder panel is open for this folder.
    fn panel_open(&self, window: &str, folder: &str) -> bool;
}

/// The rows of a group panel (`state/sidebar/hooks`, `state/sidebar/current`).
pub trait GroupRows {
    fn group_exists(&self, group: &str) -> bool;
    /// `useGroupPanelTabIds`: the tabs of the group and of its child groups, once each.
    fn tab_ids(&self, group: &str) -> Vec<String>;
    fn tabs(&self, ids: &[String]) -> Vec<CardTab>;
    /// The last use of the tab in the shared folder of the window, when the window shows one.
    fn last_used(&self, window: &str, tab: &str) -> Option<f64>;
}

/// The key responders of the window (`state/windows/nativeWindow`, `returnFocusToPage`).
pub trait GroupPanelKeys {
    fn save_key_responder(&mut self, window: &str) -> Option<SavedResponder>;
    fn restore_key_responder(&mut self, saved: SavedResponder) -> bool;
    fn discard_key_responder(&mut self, saved: SavedResponder);
    fn return_focus_to_page(&mut self, window: &str);
}

/// What a scene of the route hovers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    Tab,
    AwayTab,
    SleepingTab,
    VideoTab,
    Folder,
    Group,
    EmptyGroup,
    None,
}

impl CardKind {
    pub const ALL: [CardKind; 8] = [
        CardKind::Tab,
        CardKind::AwayTab,
        CardKind::SleepingTab,
        CardKind::VideoTab,
        CardKind::Folder,
        CardKind::Group,
        CardKind::EmptyGroup,
        CardKind::None,
    ];

    /// The label of the placeholder row.
    pub fn title(self) -> &'static str {
        match self {
            CardKind::Tab => "Tab",
            CardKind::AwayTab => "Away from its pin",
            CardKind::SleepingTab => "Sleeping tab",
            CardKind::VideoTab => "Bookmarked video",
            CardKind::Folder => "Folder of 11",
            CardKind::Group => "Group of 9",
            CardKind::EmptyGroup => "Empty group",
            CardKind::None => "No target",
        }
    }

    /// The target that the row of this kind hovers. `None` is a row whose target is gone.
    pub fn target(self) -> Target {
        let (kind, id) = match self {
            CardKind::Tab => (TargetKind::Tab, "t-docs"),
            CardKind::AwayTab => (TargetKind::Tab, "t-away"),
            CardKind::SleepingTab => (TargetKind::Tab, "t-sleep"),
            CardKind::VideoTab => (TargetKind::Tab, "t-video"),
            CardKind::Folder => (TargetKind::Folder, "f-reading"),
            CardKind::Group => (TargetKind::Group, "g-trip"),
            CardKind::EmptyGroup => (TargetKind::Group, "g-empty"),
            CardKind::None => (TargetKind::Tab, "t-gone"),
        };
        Target {
            kind,
            id: id.into(),
        }
    }
}

/// A group as the walk reads it (`GroupPanelGroup`, `groupPanelRows.ts:3`), with its id.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupNode {
    pub id: String,
    pub parent: Option<String>,
    pub tab_ids: Vec<String>,
}

/// `groupTabIds` (`groupPanelRows.ts:6-24`): the tabs of the group, then of its child groups depth first, each
/// tab once.
pub fn group_tab_ids(groups: &[GroupNode], group_id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen_groups: Vec<&str> = Vec::new();
    fn walk<'a>(
        groups: &'a [GroupNode],
        id: &str,
        seen_groups: &mut Vec<&'a str>,
        out: &mut Vec<String>,
    ) {
        let Some(group) = groups.iter().find(|g| g.id == id) else {
            return;
        };
        if seen_groups.contains(&group.id.as_str()) {
            return;
        }
        seen_groups.push(&group.id);
        for tab in &group.tab_ids {
            if !out.contains(tab) {
                out.push(tab.clone());
            }
        }
        for child in groups.iter().filter(|g| g.parent.as_deref() == Some(id)) {
            walk(groups, &child.id, seen_groups, out);
        }
    }
    walk(groups, group_id, &mut seen_groups, &mut out);
    out
}

/// The placeholder state of every store the card reads, and the record of the actions that ran.
#[derive(Clone, Debug, PartialEq)]
pub struct CardFixture {
    pub tabs: Vec<CardTab>,
    pub groups: Vec<GroupNode>,
    /// `(id, label, members)`.
    pub folders: Vec<(String, String, Vec<String>)>,
    pub active: Option<String>,
    pub bookmarks: BTreeSet<String>,
    pub videos: BTreeSet<String>,
    pub pips: BTreeSet<String>,
    /// The tabs whose mini player shows media controls.
    pub players: BTreeSet<String>,
    pub shared_last_used: Vec<(String, f64)>,
    pub open_folder: Option<String>,
    pub hover_cards: bool,
    pub full_url: bool,
    pub bookmarks_shown: bool,
    pub split_available: bool,
    pub side: SidebarSide,
    pub sidebar_width: f32,
    pub peek: Option<[f32; 2]>,
    /// The row that the scene hovers.
    pub target: Option<Target>,
    /// The actions that ran, oldest first, as the stores would run them.
    pub log: Vec<String>,
    next_responder: u32,
}

/// The time of the seed, so that the use times of the rows read the same in every run.
pub const SEED_NOW: f64 = 1_790_000_000_000.0;

fn tab(id: &str, title: &str, url: &str, minutes_ago: f64) -> CardTab {
    CardTab {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        profile_id: "default".into(),
        last_active_at: SEED_NOW - minutes_ago * 60_000.0,
        ..CardTab::default()
    }
}

impl CardFixture {
    /// The seed: a normal tab, an away tab with a pinned URL, a sleeping tab, a bookmarked video tab, a folder of
    /// 11 tabs, a group of 9 tabs (6 in it, 3 in a child group, one of them twice) and an empty group.
    pub fn seed() -> CardFixture {
        let mut tabs = vec![
            tab(
                "t-docs",
                "Rune layout guide",
                "https://www.rune.dev/docs/layout?tab=flex",
                3.0,
            ),
            CardTab {
                pinned: true,
                pinned_url: Some("https://mail.example.com/inbox".into()),
                custom_title: Some("Mail".into()),
                ..tab(
                    "t-away",
                    "Quarterly report draft",
                    "https://mail.example.com/thread/42",
                    12.0,
                )
            },
            CardTab {
                sleeping: true,
                ..tab(
                    "t-sleep",
                    "Weather in Lisbon",
                    "https://weather.example.org/lisbon",
                    240.0,
                )
            },
            tab(
                "t-video",
                "Sailing the Azores",
                "https://video.example.net/watch?v=azores",
                30.0,
            ),
        ];
        let reading = [
            "Ownership in Rust",
            "The borrow checker",
            "Async in depth",
            "Pinning explained",
            "Error handling",
            "Traits and generics",
            "Iterators",
            "Smart pointers",
            "Macros by example",
            "Unsafe Rust",
            "Testing",
        ];
        let mut members = Vec::new();
        for (i, title) in reading.iter().enumerate() {
            let id = format!("t-read-{i}");
            tabs.push(tab(
                &id,
                title,
                &format!("https://doc.rust-lang.org/book/ch{i:02}.html"),
                60.0 + i as f64,
            ));
            members.push(id);
        }
        let trip = [
            (
                "Flights to Ponta Delgada",
                "https://flights.example.com/pdl",
                5.0,
            ),
            (
                "Hotel Azores Garden",
                "https://hotels.example.com/azores-garden",
                45.0,
            ),
            (
                "Whale watching tours",
                "https://tours.example.com/whales",
                90.0,
            ),
            ("Car rental", "https://cars.example.com/pdl", 1500.0),
            ("Azores weather", "https://weather.example.org/azores", 20.0),
            ("Packing list", "https://notes.example.com/packing", 3000.0),
            (
                "Hiking trails of São Miguel",
                "https://trails.example.com/sao-miguel",
                2.0,
            ),
            ("Ferry timetable", "https://ferry.example.com/azores", 600.0),
            (
                "Travel insurance",
                "https://insure.example.com/trip",
                9000.0,
            ),
        ];
        let mut trip_ids = Vec::new();
        for (i, (title, url, minutes)) in trip.iter().enumerate() {
            let id = format!("t-trip-{i}");
            tabs.push(tab(&id, title, url, *minutes));
            trip_ids.push(id);
        }
        let groups = vec![
            GroupNode {
                id: "g-trip".into(),
                parent: None,
                tab_ids: trip_ids[..6].to_vec(),
            },
            GroupNode {
                id: "g-trip-days".into(),
                parent: Some("g-trip".into()),
                // The fifth tab is in the parent too: the walk keeps it once.
                tab_ids: [&trip_ids[6..], &trip_ids[4..5]].concat(),
            },
            GroupNode {
                id: "g-empty".into(),
                parent: None,
                tab_ids: Vec::new(),
            },
        ];
        CardFixture {
            tabs,
            groups,
            folders: vec![("f-reading".into(), "Reading".into(), members)],
            active: Some("t-sleep".into()),
            bookmarks: ["https://video.example.net/watch?v=azores".to_string()].into(),
            videos: ["t-video".to_string()].into(),
            pips: BTreeSet::new(),
            players: BTreeSet::new(),
            shared_last_used: Vec::new(),
            open_folder: None,
            hover_cards: true,
            full_url: false,
            bookmarks_shown: true,
            split_available: true,
            side: SidebarSide::Left,
            sidebar_width: 250.0,
            peek: None,
            target: None,
            log: Vec::new(),
            next_responder: 0,
        }
    }

    fn tab_mut(&mut self, id: &str) -> Option<&mut CardTab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn note(&mut self, line: String) {
        self.log.push(line);
    }
}

/// `fixtureCard(kind)`: the seed, with the row of `kind` as the target of the scene.
pub fn fixture_card(kind: CardKind) -> CardFixture {
    CardFixture {
        target: Some(kind.target()),
        ..CardFixture::seed()
    }
}

/// The anchor of the placeholder row `index` in the sidebar panel of the route: the rows start under a header
/// of [`ROWS_TOP`] points and are [`ROW_HEIGHT`] tall.
pub const ROWS_TOP: f32 = 52.0;
pub const ROW_HEIGHT: f32 = 34.0;
pub const ROW_INSET: f32 = 9.0;

/// A hover store whose card shows for `target` on a row at (`x`, `y`) in a window of 1200 by 800 with the
/// sidebar of the fixture on its left: the card shows at once, without the rest delay.
pub fn fixture_hover_at(target: &Target, x: f32, y: f32) -> HoverStore {
    let row = anchor(x as f64, y as f64, 232.0, ROW_HEIGHT as f64);
    let mut store = HoverStore::new(HoverTiming::default());
    store.set_hover_space(WINDOW, 800.0);
    store.register_row(WINDOW, &target.id, row.clone());
    store.hover_enter(WINDOW, target.clone());
    if let Some(due) = store.due() {
        store.run_due(due);
    }
    let at = hover_card_at(
        &row,
        HoverCardFrame {
            side: SidebarSide::Left,
            window_width: 1200.0,
            sidebar_edge: 250.0,
        },
    );
    store.card_laid_out(Rect {
        x: at.x,
        y: at.top,
        width: super::card::WIDTH,
        height: 120.0,
    });
    store
}

impl CardWindow for CardFixture {
    fn hover_cards(&self) -> bool {
        self.hover_cards
    }
    fn media_controls(&self, tab: &str) -> bool {
        self.players.contains(tab)
    }
    fn sidebar_side(&self) -> SidebarSide {
        self.side
    }
    fn sidebar_width(&self) -> f32 {
        self.sidebar_width
    }
    fn peek_span(&self) -> Option<[f32; 2]> {
        self.peek
    }
}

impl CardFacts for CardFixture {
    fn tab(&self, id: &str) -> Option<CardTab> {
        self.tabs.iter().find(|t| t.id == id).cloned()
    }
    fn active(&self, _window: &str, tab: &str) -> bool {
        self.active.as_deref() == Some(tab)
    }
    fn bookmarked(&self, url: &str) -> bool {
        self.bookmarks.contains(url)
    }
    fn bookmarks_shown(&self) -> bool {
        self.bookmarks_shown
    }
    fn split_available(&self) -> bool {
        self.split_available
    }
    fn video(&self, tab: &str) -> bool {
        self.videos.contains(tab) || self.pips.contains(tab)
    }
    fn pip(&self, tab: &str) -> bool {
        self.pips.contains(tab)
    }
    fn full_url_in_card(&self) -> bool {
        self.full_url
    }
}

impl CardActions for CardFixture {
    fn toggle_pin(&mut self, tab: &str) {
        if let Some(t) = self.tab_mut(tab) {
            t.pinned = !t.pinned;
            t.pinned_url = t.pinned.then(|| t.url.clone());
        }
        self.note(format!("toggle pin {tab}"));
    }
    fn toggle_bookmark(&mut self, window: &str, tab: &str) {
        if let Some(url) = self.tab_mut(tab).map(|t| t.url.clone())
            && !self.bookmarks.remove(&url)
        {
            self.bookmarks.insert(url);
        }
        self.note(format!("toggle bookmark {window} {tab}"));
    }
    fn open_in_split(&mut self, tab: &str) {
        self.note(format!("open in split {tab}"));
    }
    fn toggle_pip(&mut self, tab: &str) {
        if !self.pips.remove(tab) {
            self.pips.insert(tab.to_owned());
        }
        self.note(format!("toggle pip {tab}"));
    }
    fn return_to_pinned_url(&mut self, tab: &str) {
        if let Some(t) = self.tab_mut(tab)
            && let Some(pinned) = t.pinned_url.clone()
        {
            t.url = pinned;
        }
        self.note(format!("return to pinned url {tab}"));
    }
    fn click_tab(&mut self, window: &str, tab: &str) {
        self.active = Some(tab.to_owned());
        self.note(format!("click tab {window} {tab}"));
    }
    fn note_card_press(&mut self, reset: bool) {
        self.note(format!("card press reset={reset}"));
    }
}

impl FolderPeek for CardFixture {
    fn folder_exists(&self, _window: &str, folder: &str) -> bool {
        self.folders.iter().any(|(id, _, _)| id == folder)
    }
    fn label(&self, _window: &str, folder: &str) -> String {
        self.folders
            .iter()
            .find(|(id, _, _)| id == folder)
            .map(|(_, label, _)| label.clone())
            .unwrap_or_default()
    }
    fn members(&self, _window: &str, folder: &str) -> Vec<String> {
        self.folders
            .iter()
            .find(|(id, _, _)| id == folder)
            .map(|(_, _, members)| members.clone())
            .unwrap_or_default()
    }
    fn panel_open(&self, _window: &str, folder: &str) -> bool {
        self.open_folder.as_deref() == Some(folder)
    }
}

impl GroupRows for CardFixture {
    fn group_exists(&self, group: &str) -> bool {
        self.groups.iter().any(|g| g.id == group)
    }
    fn tab_ids(&self, group: &str) -> Vec<String> {
        group_tab_ids(&self.groups, group)
    }
    fn tabs(&self, ids: &[String]) -> Vec<CardTab> {
        ids.iter()
            .filter_map(|id| CardFacts::tab(self, id))
            .collect()
    }
    fn last_used(&self, _window: &str, tab: &str) -> Option<f64> {
        self.shared_last_used
            .iter()
            .find(|(id, _)| id == tab)
            .map(|(_, at)| *at)
    }
}

impl GroupPanelKeys for CardFixture {
    fn save_key_responder(&mut self, window: &str) -> Option<SavedResponder> {
        self.next_responder += 1;
        self.note(format!("save key responder {window}"));
        Some(SavedResponder(self.next_responder))
    }
    fn restore_key_responder(&mut self, saved: SavedResponder) -> bool {
        self.note(format!("restore key responder {}", saved.0));
        true
    }
    fn discard_key_responder(&mut self, saved: SavedResponder) {
        self.note(format!("discard key responder {}", saved.0));
    }
    fn return_focus_to_page(&mut self, window: &str) {
        self.note(format!("return focus to page {window}"));
    }
}
