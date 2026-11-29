// Ria original, no Ardia source.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! Placeholder data for the rows: the facts that the sidebar's stores give a tab row, a split row and the New Tab
//! row, and the fixture that shows every state. A later port of `state/sidebar/hooks`, `state/browser/store` and
//! `state/tabs/*` replaces each trait with its store. A row takes its facts as trait objects, so nothing here is a
//! default that a caller can forget to replace.
//!
//! [`RowsUi`] is the placeholder store of one window: it implements the traits and runs the actions that a press on
//! a row asks for, so the route works end to end before the store lands.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::drag::SplitDropSide;
use ria_state::kernel::Number;
use ria_state::sidebar::{TabPress, TabPressAt, Target, TargetKind};
use rune::{PointerPress, TextEdit};

use super::{
    ACTIVE, AWAY_FROM_PIN, IN_SPLIT, LOADING, PLAYING, SELECTED, SITE_MUTED, SLEEPING, STRUCK,
    TAB_MUTED,
};
use crate::media::players::fixture::MediaAccess;
use crate::sidebar::kit::hover::{RowHoverCell, row_hover_cell};
use crate::sidebar::kit::icons::FADED;
use crate::sidebar::kit::labels::AwayTitle;

/// The window of the fixture.
pub const FIXTURE_WINDOW: &str = "w1";

/// The close control of a row (`CloseControl`, `state/sidebar/closeControl.ts:9`).
#[derive(Clone, Debug, PartialEq)]
pub struct CloseControl {
    /// `xmark` closes the tab; `minus` unloads it.
    pub icon: &'static str,
    pub tooltip: String,
}

impl CloseControl {
    /// `Close Tab` with its shortcut (`closeControl.ts:15`).
    pub fn close() -> CloseControl {
        CloseControl {
            icon: "xmark",
            tooltip: "Close Tab (⌘W)".into(),
        }
    }
}

/// The facts of one tab row (`useTab`, `useRowState`, `rowAwayTitle`, `useTabUnread`, `useSplitRowPanes`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowData {
    pub title: String,
    /// The title that the user gave the tab; it wins over `title` (`tabTitle`, `state/browser/model.ts`).
    pub custom_title: Option<String>,
    pub url: String,
    pub favicon: Option<String>,
    /// The custom icon of the tab, as the store keeps it.
    pub custom_icon: Option<String>,
    pub profile_id: String,
    /// The title of a pinned tab that left its pin: `pinned / page` (`rowAwayTitle`).
    pub away_title: Option<AwayTitle>,
    pub unread: u32,
    /// `None` hides the close button.
    pub close_control: Option<CloseControl>,
    /// The tabs of the split of this row, in pane order; empty for a tab that is not in a split.
    pub pane_ids: Vec<String>,
    /// The tab plays in Picture in Picture (`usePictureInPicture`).
    pub pip: bool,
    /// The page uses the camera, the microphone or the screen (`usePage(tabId).mediaAccess`), and another tab
    /// shares this tab (`useTabShared`): what the capture badge reads (`TabBadges.tsx:22-23`).
    pub access: Option<MediaAccess>,
    pub shared: bool,
    /// The tab sits in the pinned zone (`isPinnedRow`, `rowIcons.ts`); only a pinned row can carry the "no icon" icon.
    pub pinned: bool,
}

/// One entry of the list of rows: a tab, or a split keyed by its first pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowEntry {
    Tab(String),
    Split(String),
}

/// What row the rename field edits, in what window (`sidebarUi.renaming`, `state/sidebar/sidebarUi.ts:12`).
#[derive(Clone, Debug, PartialEq)]
pub struct RenameTarget {
    pub window_id: String,
    pub target: Target,
}

/// The rows and the facts of each tab.
pub trait RowSource {
    /// The facts of a tab; `None` when the tab record is missing, so a closed tab draws no row.
    fn row(&self, tab_id: &str) -> Option<RowData>;
    fn rows(&self) -> Vec<RowEntry>;
}

/// The state bits of a row (`rowFlags`, `state/sidebar/rowState.ts:53-70`), from the constants of [`super`].
pub trait RowFlags {
    fn flags(&self, tab_id: &str) -> u32;
}

/// The sidebar state that a row reads.
pub trait RowUi {
    fn renaming(&self) -> Option<RenameTarget>;
    /// The rows of a minimal window (`useQuietRows`).
    fn quiet(&self) -> bool;
    /// The hover cell of a row (`useRowHoverCell`, `hoverController.ts`); the same cell for the same target.
    fn hover_cell(&self, window: &str, target: &Target) -> RowHoverCell;
    /// The side where a drag would add a pane to the split of `tab_id` (`useDragItem().splitSide`).
    fn split_side(&self, tab_id: &str) -> Option<SplitDropSide>;
    /// The text of the rename field (`RenameField` state).
    fn rename_text(&self) -> &TextEdit;
}

/// The facts of the New Tab row (`NewTabRow.tsx:22-51`).
pub trait NewTabInfo {
    /// How many tabs the last clean closed (`cleanedTabs`).
    fn cleaned_count(&self) -> usize;
    fn split_view_available(&self) -> bool;
}

thread_local! {
    static CELLS: RefCell<HashMap<(String, TargetKind, String), RowHoverCell>> = RefCell::default();
}

/// The hover cell of a row, made on first use and kept, as `useRowHoverCell` keeps one per row.
pub fn hover_cell_of(window: &str, target: &Target) -> RowHoverCell {
    CELLS.with(|cells| {
        cells
            .borrow_mut()
            .entry((window.to_owned(), target.kind, target.id.clone()))
            .or_insert_with(|| row_hover_cell(window))
            .clone()
    })
}

/// A tab target.
pub fn tab_target(tab_id: &str) -> Target {
    Target {
        kind: TargetKind::Tab,
        id: tab_id.to_owned(),
    }
}

/// One tab of the fixture.
#[derive(Clone, Debug, PartialEq)]
pub struct FixtureRow {
    pub id: String,
    pub data: RowData,
    pub flags: u32,
}

fn tab(id: &str, title: &str, url: &str, flags: u32) -> FixtureRow {
    FixtureRow {
        id: id.into(),
        data: RowData {
            title: title.into(),
            url: url.into(),
            profile_id: "p1".into(),
            close_control: Some(CloseControl::close()),
            ..RowData::default()
        },
        flags,
    }
}

/// The tabs of the fixture: one row of each state the issue names, a two-pane split and a three-pane split.
pub fn fixture_tabs() -> Vec<FixtureRow> {
    let mut rows = vec![
        tab("active", "Ardia: the browser", "https://ardia.dev", ACTIVE),
        tab(
            "selected",
            "Rust Reference",
            "https://doc.rust-lang.org/reference",
            SELECTED,
        ),
        tab(
            "sleeping",
            "Old research notes",
            "https://notes.example.com",
            SLEEPING | FADED,
        ),
        tab(
            "loading",
            "Loading the news",
            "https://news.ycombinator.com",
            LOADING,
        ),
        tab(
            "muted",
            "Lo-fi beats radio",
            "https://youtube.com/watch?v=1",
            TAB_MUTED,
        ),
        tab(
            "playing",
            "Podcast episode 42",
            "https://podcasts.example.com/42",
            PLAYING,
        ),
        tab("unread", "Inbox (3)", "https://mail.example.com", 0),
        tab(
            "away",
            "Pull request #12",
            "https://github.com/i098/ria/pull/12",
            AWAY_FROM_PIN,
        ),
        tab(
            "pinned-away",
            "Issue 235",
            "https://github.com/i098/ria/issues/235",
            AWAY_FROM_PIN,
        ),
        tab("renaming", "Rename me", "https://example.com", 0),
        tab("preview", "Preview pane", "https://example.com/preview", 0),
        tab(
            "split-a",
            "Design doc",
            "https://docs.example.com",
            IN_SPLIT,
        ),
        tab(
            "split-b",
            "Figma board",
            "https://figma.com/board",
            IN_SPLIT,
        ),
        tab("trio-a", "Logs", "https://logs.example.com", IN_SPLIT),
        tab(
            "trio-b",
            "Metrics",
            "https://metrics.example.com",
            IN_SPLIT | SLEEPING,
        ),
        tab("trio-c", "Alerts", "https://alerts.example.com", IN_SPLIT),
    ];
    let set = |rows: &mut Vec<FixtureRow>, id: &str, f: &dyn Fn(&mut RowData)| {
        if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
            f(&mut row.data);
        }
    };
    set(&mut rows, "unread", &|d| d.unread = 3);
    set(&mut rows, "away", &|d| {
        d.away_title = Some(AwayTitle {
            pinned: Some("GitHub".into()),
            page: "Pull request #12".into(),
            renamed: false,
        })
    });
    set(&mut rows, "pinned-away", &|d| {
        d.away_title = Some(AwayTitle {
            pinned: Some("Ria issues".into()),
            page: "Issue 235".into(),
            renamed: false,
        });
        d.custom_icon = Some("symbol:pin".into());
        d.pinned = true;
    });
    set(&mut rows, "playing", &|d| {
        d.pip = true;
        d.access = Some(MediaAccess {
            microphone: true,
            ..MediaAccess::default()
        });
    });
    for panes in [
        &["split-a", "split-b"][..],
        &["trio-a", "trio-b", "trio-c"][..],
    ] {
        let ids: Vec<String> = panes.iter().map(|p| p.to_string()).collect();
        for id in panes {
            set(&mut rows, id, &|d| d.pane_ids = ids.clone());
        }
    }
    rows
}

/// The entries of `tabs`, in list order: each tab once, each split once at its first pane.
fn entries_of(tabs: &[FixtureRow]) -> Vec<RowEntry> {
    let mut entries = Vec::new();
    for row in tabs {
        match row.data.pane_ids.first() {
            Some(first) if *first == row.id => entries.push(RowEntry::Split(row.id.clone())),
            Some(_) => {}
            None => entries.push(RowEntry::Tab(row.id.clone())),
        }
    }
    entries
}

/// The entries of the fixture, in list order.
pub fn fixture_rows() -> Vec<RowEntry> {
    entries_of(&fixture_tabs())
}

/// The New Tab facts of the fixture: 12 cleaned tabs, split view available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixtureNewTab {
    pub cleaned: usize,
    pub split_view: bool,
}

impl NewTabInfo for FixtureNewTab {
    fn cleaned_count(&self) -> usize {
        self.cleaned
    }
    fn split_view_available(&self) -> bool {
        self.split_view
    }
}

pub fn fixture_new_tab_row() -> FixtureNewTab {
    FixtureNewTab {
        cleaned: 12,
        split_view: true,
    }
}

/// The placeholder store of the rows of one window. It starts as the fixture, with the rename open on the
/// `renaming` row, a left drop side armed on the split and a right one on the `preview` row. Each action changes
/// it as the store would.
#[derive(Clone, Debug)]
pub struct RowsUi {
    pub tabs: Vec<FixtureRow>,
    pub renaming: Option<RenameTarget>,
    /// The text of the rename field.
    pub rename: TextEdit,
    pub quiet: bool,
    /// The block of rows is folded.
    pub folded: bool,
    /// The rows with an armed drop side (`splitSide`): the two-pane split and one single row.
    pub split_side: Vec<(String, SplitDropSide)>,
    pub new_tab: FixtureNewTab,
    /// The New Tab bar is open (`windowUi.panel.newTab`).
    pub new_tab_bar: bool,
    /// The setting that opens the New Tab bar from its row (`newTabOpensBar`, `state/omnibox/newTabBar.ts:27`).
    pub new_tab_bar_enabled: bool,
    /// The press of a row that the pointer holds (`heldPress`, `state/sidebar/heldTabPress.ts:26`).
    pub held: Option<TabPress>,
    /// How many presses started on a row (`noteRowPressIn`, `state/sidebar/heldTabPress.ts:88`).
    pub row_press_ins: u32,
    /// The last press on a row that the store did not model (menus, shortcuts), for the route to show.
    pub last_action: Option<String>,
}

impl Default for RowsUi {
    fn default() -> Self {
        let mut ui = RowsUi {
            tabs: fixture_tabs(),
            renaming: None,
            rename: TextEdit::new(""),
            quiet: false,
            folded: false,
            split_side: vec![
                ("split-a".into(), SplitDropSide::Left),
                ("preview".into(), SplitDropSide::Right),
            ],
            new_tab: fixture_new_tab_row(),
            new_tab_bar: false,
            new_tab_bar_enabled: false,
            held: None,
            row_press_ins: 0,
            last_action: None,
        };
        ui.start_rename(FIXTURE_WINDOW, tab_target("renaming"));
        ui
    }
}

impl RowSource for RowsUi {
    fn row(&self, tab_id: &str) -> Option<RowData> {
        self.tabs
            .iter()
            .find(|r| r.id == tab_id)
            .map(|r| r.data.clone())
    }
    fn rows(&self) -> Vec<RowEntry> {
        entries_of(&self.tabs)
    }
}

impl RowFlags for RowsUi {
    fn flags(&self, tab_id: &str) -> u32 {
        self.tabs
            .iter()
            .find(|r| r.id == tab_id)
            .map_or(0, |r| r.flags)
    }
}

impl RowUi for RowsUi {
    fn renaming(&self) -> Option<RenameTarget> {
        self.renaming.clone()
    }
    fn quiet(&self) -> bool {
        self.quiet
    }
    fn hover_cell(&self, window: &str, target: &Target) -> RowHoverCell {
        hover_cell_of(window, target)
    }
    fn split_side(&self, tab_id: &str) -> Option<SplitDropSide> {
        self.split_side
            .iter()
            .find(|(id, _)| id == tab_id)
            .map(|(_, side)| *side)
    }
    fn rename_text(&self) -> &TextEdit {
        &self.rename
    }
}

impl NewTabInfo for RowsUi {
    fn cleaned_count(&self) -> usize {
        self.new_tab.cleaned
    }
    fn split_view_available(&self) -> bool {
        self.new_tab.split_view
    }
}

impl RowsUi {
    fn flags_mut(&mut self, tab_id: &str) -> Option<&mut u32> {
        self.tabs
            .iter_mut()
            .find(|r| r.id == tab_id)
            .map(|r| &mut r.flags)
    }

    /// `activateTab`: the tab becomes the active one and the selection clears; a sleeping tab wakes.
    pub fn activate(&mut self, tab_id: &str) {
        for row in &mut self.tabs {
            row.flags &= !(ACTIVE | SELECTED);
            if row.id == tab_id {
                row.flags = (row.flags | ACTIVE) & !(SLEEPING | FADED | STRUCK);
            }
        }
    }

    /// `pressTabClose` (`closeControl.ts:53-58`): the tab goes, and a split it leaves with one pane ends.
    pub fn close(&mut self, tab_id: &str) {
        let was_active = self.flags(tab_id) & ACTIVE != 0;
        self.tabs.retain(|r| r.id != tab_id);
        self.leave_split(tab_id);
        if was_active && let Some(first) = self.tabs.first().map(|r| r.id.clone()) {
            self.activate(&first);
        }
    }

    /// A tab that leaves its split; a split that keeps one pane ends.
    fn leave_split(&mut self, tab_id: &str) {
        for row in &mut self.tabs {
            row.data.pane_ids.retain(|p| p != tab_id);
            if row.data.pane_ids.len() < 2 {
                row.data.pane_ids.clear();
                row.flags &= !IN_SPLIT;
            }
        }
    }

    /// `pressPaneClose` (`closeControl.ts:60-63`): an Option press pulls the pane out of its split
    /// (`removeTabFromSplit`) and keeps the tab; a plain press closes the tab.
    pub fn close_pane(&mut self, tab_id: &str, pull_out: bool) {
        if pull_out {
            self.leave_split(tab_id);
        } else {
            self.close(tab_id);
        }
    }

    /// `startRename` (`state/sidebar/actions.ts:70-77`): the field opens with the shown title.
    pub fn start_rename(&mut self, window_id: &str, target: Target) {
        let title = self
            .row(&target.id)
            .map(|d| d.custom_title.unwrap_or(d.title))
            .unwrap_or_default();
        self.rename = TextEdit::new(&title);
        self.renaming = Some(RenameTarget {
            window_id: window_id.to_owned(),
            target,
        });
    }

    /// `commitRename` (`state/sidebar/actions.ts:80-100`): a blank name clears the custom title.
    pub fn commit_rename(&mut self) {
        let Some(r) = self.renaming.take() else {
            return;
        };
        let name = self.rename.text.trim().to_owned();
        if let Some(row) = self.tabs.iter_mut().find(|t| t.id == r.target.id) {
            row.data.custom_title = (!name.is_empty() && name != row.data.title).then_some(name);
        }
    }

    /// `endRename` (`state/sidebar/actions.ts:102-106`): the field closes with no change.
    pub fn end_rename(&mut self, target: &Target) {
        if self.renaming.as_ref().is_some_and(|r| r.target == *target) {
            self.renaming = None;
        }
    }

    /// `toggleMute` (`state/browser/actions`).
    pub fn toggle_mute(&mut self, tab_id: &str) {
        if let Some(flags) = self.flags_mut(tab_id) {
            if *flags & (TAB_MUTED | SITE_MUTED) != 0 {
                *flags &= !(TAB_MUTED | SITE_MUTED);
            } else {
                *flags |= TAB_MUTED;
            }
        }
    }

    /// `togglePictureInPicture` (`state/media/media`).
    pub fn toggle_pip(&mut self, tab_id: &str) {
        if let Some(row) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            row.data.pip = !row.data.pip;
        }
    }

    /// `returnToPinnedUrl` (`state/pins/actions`): the tab goes back to its pin.
    pub fn return_to_pin(&mut self, tab_id: &str) {
        if let Some(row) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            if let Some(away) = row.data.away_title.take() {
                row.data.title = away.pinned.unwrap_or(row.data.title.clone());
            }
            row.flags &= !AWAY_FROM_PIN;
        }
    }

    /// `newTab`: a blank tab at the end of the list, active; in a split with the active tab when `split`.
    pub fn new_tab(&mut self, split: bool) {
        let id = format!("new-{}", self.tabs.len());
        let active = self
            .tabs
            .iter()
            .find(|r| r.flags & ACTIVE != 0)
            .map(|r| r.id.clone());
        let mut row = tab(&id, "New Tab", "ardia://newtab", 0);
        if split
            && let Some(active) =
                active.filter(|a| self.row(a).is_some_and(|d| d.pane_ids.is_empty()))
        {
            let panes = vec![active.clone(), id.clone()];
            if let Some(a) = self.tabs.iter_mut().find(|r| r.id == active) {
                a.data.pane_ids = panes.clone();
                a.flags |= IN_SPLIT;
            }
            row.data.pane_ids = panes;
            row.flags |= IN_SPLIT;
            let at = self
                .tabs
                .iter()
                .position(|r| r.id == active)
                .map_or(self.tabs.len(), |i| i + 1);
            self.tabs.insert(at, row);
        } else {
            self.tabs.push(row);
        }
        self.new_tab_bar = false;
        self.activate(&id);
    }

    /// `toggleNewTabBar` (`state/omnibox/newTabBar.ts:37-46`): with the setting off it returns `false` and the
    /// caller opens a tab. With the setting on, the bar closes when it is open and opens when it is closed.
    pub fn toggle_new_tab_bar(&mut self) -> bool {
        if !self.new_tab_bar_enabled {
            return false;
        }
        self.new_tab_bar = !self.new_tab_bar;
        true
    }

    /// `noteRowPressIn` (`state/sidebar/heldTabPress.ts:88-91`): a press started on a row of the window.
    pub fn note_row_press_in(&mut self) {
        self.row_press_ins += 1;
    }

    /// `holdTabPress` (`heldTabPress.ts:96-118`) without its telemetry: the press of `tab_id` starts at `at`.
    /// Rune has no start time of a touch, so each call is a new press.
    pub fn hold(&mut self, window_id: &str, tab_id: &str, at: PointerPress) -> Option<TabPress> {
        let held = TabPress {
            window_id: window_id.to_owned(),
            tab_id: tab_id.to_owned(),
            at: Some(TabPressAt {
                x: Number(at.x as f64),
                y: Number(at.y as f64),
            }),
            ..Default::default()
        };
        self.held = Some(held.clone());
        Some(held)
    }

    /// `clickHeldTabPress` (`heldTabPress.ts:120-131`): the held press ends and the tab becomes active.
    /// Ardia does not switch when the pointer moved 10 points or more after the press started. Rune gives the
    /// start of a press only when the press ends, so that check waits for the drag kit (issue #228).
    pub fn click_held(&mut self, tab_id: &str) {
        self.held = None;
        self.activate(tab_id);
    }

    /// A press whose store is not ported yet (menus, shortcuts); the route shows its name.
    pub fn note(&mut self, action: impl Into<String>) {
        self.last_action = Some(action.into());
    }
}
