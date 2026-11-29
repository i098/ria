// Ported from ardia apps/browser/src/state/commands/menuState.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `MenuState`: the labels, enabled state, checks, dynamic rows and shortcuts that the main menu shows now.
//!
//! Changes from Ardia:
//! - It reads one [`Snapshot`] of the command source, so the read tracking of `trackedMenuState` and the change
//!   tests (`menuInputsChanged`, `readerChangesMenu`) have no port: the host builds a new state when the source
//!   changes.
//! - The bookmark rows come from the source already cut to the menu (`bookmarkMenus`).

use std::collections::BTreeMap;

use super::catalog::{
    Cmd, little_ardia_disabled_commands, page_commands, page_commands_off_internal_pages,
    setting_checks, unavailable_commands, window_commands,
};
use super::shortcuts::{MenuBar, menu_bar_bindings, menu_bar_mouse_bindings, resolve_for};
use super::source::{Bookmark, Entry, Snapshot, WindowKind};

/// `BOOKMARK_COMMANDS` (`bookmarks/visibility.ts:4-15`): the commands that hide while bookmarks are off.
pub const BOOKMARK_COMMANDS: [Cmd; 10] = [
    Cmd::BookmarkPage,
    Cmd::AddBookmarkToFolder,
    Cmd::OpenBookmark,
    Cmd::ManageBookmarks,
    Cmd::ExportBookmarks,
    Cmd::BookmarkAllTabs,
    Cmd::SetBookmarksBar,
    Cmd::ToggleBookmarksBar,
    Cmd::AddFolderToSidebar,
    Cmd::RestoreArcFolders,
];

/// A profile row: its id, name and whether the focused window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileRow {
    pub id: String,
    pub title: String,
    pub current: bool,
}

/// `MenuState` (`platform/commands.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuState {
    /// Item ids (`command` or `command:arg`) that show a check.
    pub checked: Vec<String>,
    /// Item ids that are disabled. A plain command id disables each of its rows.
    pub disabled: Vec<String>,
    /// Titles that replace the catalog title of an item id.
    pub titles: BTreeMap<String, String>,
    pub profiles: Vec<ProfileRow>,
    /// The other regular windows, for Move to Window.
    pub windows: Vec<Entry>,
    pub bookmark_folders: Vec<Entry>,
    pub recent_bookmarks: Vec<Bookmark>,
    pub bookmarks_bar: Vec<Bookmark>,
    pub other_bookmarks: Vec<Bookmark>,
    pub bookmarks_shown: bool,
    pub recently_closed: Vec<Entry>,
    pub recently_closed_groups: Vec<Entry>,
    pub warn_before_quitting: bool,
    pub links_open_in_little_ardia: bool,
    pub little_ardia_shortcut_from_any_app: bool,
    pub downloads_in_progress: usize,
    /// The stored keys of each rebindable item (`menuBarBindings`).
    pub shortcuts: BTreeMap<String, Vec<Vec<String>>>,
    pub mouse_shortcuts: BTreeMap<String, Vec<String>>,
    pub extensions: Vec<Entry>,
    /// The configured Help URLs.
    pub video_tour_url: Option<String>,
    pub release_notes_url: Option<String>,
    pub debug: bool,
}

impl MenuState {
    /// Whether an item is enabled: neither its id nor its command is disabled.
    pub fn enabled(&self, cmd: Cmd, arg: Option<&str>) -> bool {
        let id = item_id(cmd, arg);
        !self.disabled.iter().any(|d| *d == id || d == cmd.name())
    }

    pub fn is_checked(&self, cmd: Cmd, arg: Option<&str>) -> bool {
        let id = item_id(cmd, arg);
        self.checked.contains(&id)
    }

    /// The title of an item: the state's title, else the catalog's.
    pub fn title(&self, cmd: Cmd, arg: Option<&str>) -> String {
        self.titles
            .get(&item_id(cmd, arg))
            .cloned()
            .or_else(|| cmd.title(arg).map(str::to_owned))
            .unwrap_or_else(|| item_id(cmd, arg))
    }
}

/// `command` or `command:arg`: the id of an item, its check and its shortcut.
pub fn item_id(cmd: Cmd, arg: Option<&str>) -> String {
    match arg {
        Some(arg) => format!("{}:{arg}", cmd.name()),
        None => cmd.name().to_owned(),
    }
}

fn names(cmds: impl IntoIterator<Item = Cmd>) -> impl Iterator<Item = String> {
    cmds.into_iter().map(|cmd| cmd.name().to_owned())
}

/// `movePinnedTitle`, `togglePinTitle` and `muteTitle`, as the tab rows read.
fn tab_titles(s: &Snapshot, titles: &mut BTreeMap<String, String>, disabled: &mut Vec<String>) {
    let Some(tab) = s.focused_window().and_then(|w| w.tab.as_ref()) else {
        disabled.push("togglePin:tile".into());
        return;
    };
    if tab.pinned {
        titles.insert("togglePin".into(), "Unpin Tab".into());
    }
    if tab.pinned_row {
        titles.insert("togglePin:tile".into(), "Move to Top Apps".into());
        titles.insert("togglePinnedRow".into(), "Move to Unpinned".into());
    } else {
        disabled.push("togglePin:tile".into());
    }
    if !tab.away_from_pin {
        disabled.push("returnToPinnedUrl".into());
    }
    if tab.muted {
        titles.insert("toggleMute".into(), "Unmute Tab".into());
    }
    if tab.on_web_kit {
        titles.insert("togglePageEngine".into(), "Open Page in Chromium".into());
    }
    if tab.reader_active {
        titles.insert("toggleReader".into(), "Hide Reader".into());
    } else if !tab.reader_available {
        disabled.push("toggleReader".into());
    }
    if !tab.url.is_empty() && tab.bookmarked {
        titles.insert("bookmarkPage".into(), "Edit Bookmark…".into());
    }
    if !tab.can_hide_elements {
        disabled.extend(names([Cmd::HideElement, Cmd::ShowHiddenElements]));
    }
}

/// The commands that the focused window and its page cannot run (`menuState.ts:75-92`).
fn window_disabled(s: &Snapshot, disabled: &mut Vec<String>) {
    let w = s.focused_window();
    let tab = w.and_then(|w| w.tab.as_ref());
    if !tab.is_some_and(|t| t.in_split) {
        disabled.extend(names([Cmd::FocusNextPane, Cmd::FocusPreviousPane]));
    }
    if w.is_some_and(|w| !w.sidebar_tabs) {
        disabled.extend(names([Cmd::ToggleAddressBar, Cmd::ToggleSidebarSide]));
    }
    if s.flag("minimalismMode") {
        disabled.push(Cmd::ToggleAddressBar.name().into());
    }
    let Some(w) = w else {
        disabled.extend(names(window_commands()));
        return;
    };
    match tab {
        Some(t) if t.url.is_empty() => disabled.extend(names(page_commands())),
        None => disabled.extend(names(page_commands())),
        Some(t) if t.internal => disabled.extend(names(page_commands_off_internal_pages())),
        Some(_) => {}
    }
    if !tab.is_some_and(|t| t.can_go_back) {
        disabled.push("back".into());
    }
    if !tab.is_some_and(|t| t.can_go_forward) {
        disabled.push("forward".into());
    }
    if !tab.is_some_and(|t| t.loading) {
        disabled.push("stop".into());
    }
    if w.kind == WindowKind::Private {
        disabled.extend(names([
            Cmd::MoveTabToProfile,
            Cmd::MoveTabToWindow,
            Cmd::SwitchProfile,
            Cmd::NextProfile,
            Cmd::PreviousProfile,
        ]));
    } else if tab.is_some() {
        disabled.push(format!("moveTabToProfile:{}", w.profile));
    }
    if regular_windows(s).count() < 2 {
        disabled.push(Cmd::MergeAllWindows.name().into());
    }
}

/// The windows that are neither private nor Little Ardia.
fn regular_windows(s: &Snapshot) -> impl Iterator<Item = &super::source::Window> {
    s.windows.iter().filter(|w| w.kind == WindowKind::Regular)
}

/// The commands that need a closed tab, a closed window or a closed group (`menuState.ts:92-93,132`).
fn closed_disabled(s: &Snapshot, disabled: &mut Vec<String>) {
    if s.recently_closed.is_empty() && s.closed_windows == 0 && s.recently_closed_groups.is_empty()
    {
        disabled.push(Cmd::ReopenClosedTab.name().into());
    }
    if s.closed_windows == 0 {
        disabled.push(Cmd::ReopenClosedWindow.name().into());
    }
    // `clearableRecentlyClosed` (`windows/recentlyClosedList.ts:25`): a private window cannot clear, and a window
    // clears only the items that it lists.
    let window = s
        .focused_window()
        .is_some_and(|w| w.kind != WindowKind::Private);
    if !window || (s.recently_closed.is_empty() && s.recently_closed_groups.is_empty()) {
        disabled.push(Cmd::ClearRecentlyClosed.name().into());
    }
}

/// The items that show a check: the settings the catalog tracks, then the layout of the focused window
/// (`menuState.ts:95-99`).
fn checks(s: &Snapshot) -> Vec<String> {
    let w = s.focused_window();
    let mut checked = setting_checks(s);
    if s.choice("addressBar") == "sidebar" {
        checked.push(Cmd::ToggleAddressBar.name().into());
    }
    if s.choice("sidebarSide") == "right" {
        checked.push(Cmd::ToggleSidebarSide.name().into());
    }
    if w.is_some_and(|w| w.sidebar_tabs) {
        checked.push(Cmd::ToggleTabLayout.name().into());
    }
    if w.is_some_and(|w| !w.tabs_shown) {
        checked.push(Cmd::ToggleSidebar.name().into());
    }
    checked
}

/// `menuState` (`menuState.ts:64-170`).
pub fn menu_state(s: &Snapshot, bar: Option<&MenuBar>) -> MenuState {
    let w = s.focused_window();
    let mut disabled = Vec::new();
    window_disabled(s, &mut disabled);
    let shown = s.flag("showBookmarks");
    if !shown {
        disabled.extend(names(BOOKMARK_COMMANDS));
    }
    closed_disabled(s, &mut disabled);
    let checked = checks(s);

    let mut titles = BTreeMap::new();
    tab_titles(s, &mut titles, &mut disabled);
    if !s.flag("openLinksInLittleArdia") {
        titles.insert(
            Cmd::ToggleOpenLinksInLittleArdia.name().into(),
            "Open Links from Other Apps in Little Ardia".into(),
        );
    }
    disabled.extend(names(unavailable_commands(&s.features)));
    if w.is_some_and(|w| w.peek.is_some()) {
        titles.insert("openFile".into(), "Open Peek as Tab".into());
        titles.insert("closeTab".into(), "Close Peek".into());
    }
    if w.is_some_and(|w| w.kind == WindowKind::Small) {
        disabled.extend(names(little_ardia_disabled_commands()));
        titles.insert("openFile".into(), "Open in Ardia".into());
    }

    let resolved = resolve_for(s, bar);
    let private = w.is_some_and(|w| w.kind == WindowKind::Private);
    MenuState {
        checked,
        disabled,
        titles,
        profiles: s
            .profiles
            .iter()
            .map(|p| ProfileRow {
                id: p.id.clone(),
                title: p.title.clone(),
                current: w.is_some_and(|w| w.profile == p.id),
            })
            .collect(),
        windows: if private {
            Vec::new()
        } else {
            regular_windows(s)
                .filter(|other| Some(other.id.as_str()) != s.focused.as_deref())
                .map(|other| Entry::new(&other.id, &other.title))
                .collect()
        },
        bookmark_folders: s.bookmark_folders.clone(),
        recent_bookmarks: s.recent_bookmarks.clone(),
        bookmarks_bar: s.bookmarks_bar.clone(),
        other_bookmarks: s.other_bookmarks.clone(),
        bookmarks_shown: shown,
        recently_closed: s.recently_closed.clone(),
        recently_closed_groups: s.recently_closed_groups.clone(),
        warn_before_quitting: s.flag("warnBeforeQuitting"),
        links_open_in_little_ardia: s.flag("openLinksInLittleArdia"),
        little_ardia_shortcut_from_any_app: s.features.little_ardia_shortcut_from_any_app
            && s.flag("littleArdiaShortcutFromAnyApp"),
        downloads_in_progress: s.downloads_in_progress,
        shortcuts: menu_bar_bindings(&resolved, s, bar),
        mouse_shortcuts: menu_bar_mouse_bindings(&resolved),
        extensions: s.extensions.clone(),
        video_tour_url: s.video_tour_url.clone(),
        release_notes_url: s.release_notes_url.clone(),
        debug: s.debug,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::source::{CommandSource, Fixture, Scope};

    fn state(scope: Scope) -> MenuState {
        menu_state(&Fixture { scope }.snapshot(), None)
    }

    #[test]
    fn the_page_scope_enables_page_commands_and_checks_settings() {
        let s = state(Scope::Page);
        assert!(s.enabled(Cmd::Print, None));
        assert!(s.enabled(Cmd::Back, None) && !s.enabled(Cmd::Forward, None));
        assert!(!s.enabled(Cmd::Stop, None), "the page is not loading");
        assert!(s.is_checked(Cmd::SetAppearance, Some("auto")));
        assert!(s.is_checked(Cmd::SetBookmarksBar, Some("newTab")));
        assert!(s.is_checked(Cmd::ToggleTabLayout, None));
        assert_eq!(s.title(Cmd::BookmarkPage, None), "Edit Bookmark…");
        assert_eq!(s.title(Cmd::SelectTab, Some("2")), "Select Tab 2");
        assert!(!s.enabled(Cmd::MoveTabToProfile, Some("personal")));
        assert!(s.enabled(Cmd::MoveTabToProfile, Some("work")));
        assert_eq!(s.windows.len(), 2, "the two other regular windows");
        assert!(
            !s.enabled(Cmd::TogglePageEngine, None),
            "this build has no WebKit"
        );
        assert_eq!(s.profiles.iter().filter(|p| p.current).count(), 1);
    }

    #[test]
    fn each_scope_disables_what_it_cannot_run() {
        let internal = state(Scope::Internal);
        assert!(internal.enabled(Cmd::CopyUrl, None) && !internal.enabled(Cmd::Print, None));
        let empty = state(Scope::Window);
        assert!(!empty.enabled(Cmd::CopyUrl, None) && empty.enabled(Cmd::CloseTab, None));
        let app = state(Scope::App);
        assert!(!app.enabled(Cmd::CloseTab, None) && app.enabled(Cmd::NewWindow, None));
        let private = state(Scope::Private);
        assert!(!private.enabled(Cmd::SwitchProfile, None) && private.windows.is_empty());
        assert!(
            !private.enabled(Cmd::ClearRecentlyClosed, None),
            "a private window cannot clear the closed items"
        );
        let little = state(Scope::Little);
        assert!(!little.enabled(Cmd::CloseAllTabs, None));
        assert_eq!(little.title(Cmd::OpenFile, None), "Open in Ardia");
    }

    #[test]
    fn bookmarks_off_disables_every_bookmark_command() {
        let mut snapshot = Fixture::default().snapshot();
        snapshot.flags.insert("showBookmarks", false);
        let s = menu_state(&snapshot, None);
        assert!(!s.bookmarks_shown);
        assert!(BOOKMARK_COMMANDS.iter().all(|cmd| !s.enabled(*cmd, None)));
    }
}
