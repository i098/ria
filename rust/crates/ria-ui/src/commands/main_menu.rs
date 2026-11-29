// Ported from ardia packages/shell/ios/MainMenu.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports CommandItem.swift, StandardItem.swift and MainMenu+Shortcuts.swift.

//! The main menu as data: the Ardia, File, Edit, View, Tabs, Bookmarks, History, Extensions, Window and Help menus
//! in source order, each row resolved against a [`MenuState`].
//!
//! Changes from Ardia:
//! - The tree is a value ([`Menu`], [`MenuItem`]) that the host turns into `NSMenu` items and the preview draws; it
//!   builds the whole tree on each state, so the incremental `refresh` has no port.
//! - A hidden alias is a row with `hidden` set and its keys kept, so the host binds it and the dispatcher runs it.
//! - The Share submenu lists only Share…: the share services are the host's (`ShareMenu`).

use std::collections::BTreeSet;

use super::catalog::Cmd;
use super::key_notation::{Modifier, Shortcut, stored_shortcut};
use super::menu_state::{MenuState, item_id};
use super::source::Bookmark;

/// What a row runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A browser command and its argument (`CommandItem`).
    Command {
        cmd: Cmd,
        arg: Option<String>,
    },
    /// An AppKit or host action, by its catalog id (`std:quit:`), or `app:about` and `app:checkForUpdates`.
    Standard(&'static str),
    Submenu(Vec<MenuItem>),
    /// A disabled title row, such as "Recently Closed".
    Header,
    Separator,
}

/// One row of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub kind: Kind,
    pub title: String,
    /// The key equivalent the row shows, after overrides. A hidden alias keeps its key.
    pub key: Option<Shortcut>,
    pub enabled: bool,
    pub checked: bool,
    pub hidden: bool,
    /// The row replaces the row before it while its key's modifiers are held (`isAlternate`).
    pub alternate: bool,
    pub symbol: Option<&'static str>,
}

impl MenuItem {
    fn new(kind: Kind, title: impl Into<String>) -> MenuItem {
        MenuItem {
            kind,
            title: title.into(),
            key: None,
            enabled: true,
            checked: false,
            hidden: false,
            alternate: false,
            symbol: None,
        }
    }

    fn separator() -> MenuItem {
        MenuItem::new(Kind::Separator, "")
    }

    fn header(title: &str) -> MenuItem {
        MenuItem {
            enabled: false,
            ..MenuItem::new(Kind::Header, title)
        }
    }

    /// `emptyItem`.
    fn empty() -> MenuItem {
        MenuItem {
            enabled: false,
            ..MenuItem::new(Kind::Standard("app:empty"), "Empty")
        }
    }

    fn hide(mut self, hidden: bool) -> MenuItem {
        self.hidden |= hidden;
        self
    }

    /// The submenu rows, empty for a row without one.
    pub fn items(&self) -> &[MenuItem] {
        match &self.kind {
            Kind::Submenu(items) => items,
            _ => &[],
        }
    }

    /// The id of the command row (`newTab`, `selectTab:2`), as the menu state and the overrides name it.
    pub fn id(&self) -> Option<String> {
        match &self.kind {
            Kind::Command { cmd, arg } => Some(item_id(*cmd, arg.as_deref())),
            Kind::Standard(id) => Some((*id).to_owned()),
            _ => None,
        }
    }
}

/// One top menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub title: String,
    pub items: Vec<MenuItem>,
    pub hidden: bool,
}

/// Builds rows against one state, as the closures of `MainMenu.build` do.
struct Builder<'a> {
    state: &'a MenuState,
}

impl Builder<'_> {
    /// The menu key of an item id: its first stored key, unless it holds Fn (`menuShortcut`).
    fn key(&self, id: &str) -> Option<Shortcut> {
        let stored = self.state.shortcuts.get(id)?.first()?;
        Some(stored_shortcut(stored)).filter(|k| !k.has(Modifier::Function) && !k.key.is_empty())
    }

    /// `cmd(_:arg:title:)`.
    fn cmd_titled(&self, cmd: Cmd, arg: Option<&str>, title: Option<&str>) -> MenuItem {
        let id = item_id(cmd, arg);
        let title = match (self.state.titles.get(&id), title) {
            (Some(state), _) => state.clone(),
            (None, Some(title)) => title.to_owned(),
            (None, None) => self.state.title(cmd, arg),
        };
        MenuItem {
            key: self.key(&id),
            enabled: self.state.enabled(cmd, arg),
            checked: self.state.is_checked(cmd, arg),
            symbol: cmd.symbol(arg),
            ..MenuItem::new(
                Kind::Command {
                    cmd,
                    arg: arg.map(str::to_owned),
                },
                title,
            )
        }
    }

    fn cmd(&self, cmd: Cmd) -> MenuItem {
        self.cmd_titled(cmd, None, None)
    }

    fn arg(&self, cmd: Cmd, arg: &str) -> MenuItem {
        self.cmd_titled(cmd, Some(arg), None)
    }

    /// A command row with a title of its own: a profile, window, bookmark or closed tab.
    fn named(&self, title: &str, cmd: Cmd, arg: &str) -> MenuItem {
        let mut item = self.arg(cmd, arg);
        item.title = title.to_owned();
        item
    }

    /// `hidden(_:arg:)`: `hiddenShortcut()`, a row that only holds its key.
    fn hidden(&self, cmd: Cmd, arg: Option<&str>) -> MenuItem {
        self.cmd_titled(cmd, arg, None).hide(true)
    }

    /// `std(_:_:)`: a `StandardItem`, whose key is the catalog's `std:` item.
    fn std(&self, title: &str, id: &'static str) -> MenuItem {
        MenuItem {
            key: self.key(id),
            ..MenuItem::new(Kind::Standard(id), title)
        }
    }

    fn sub(&self, title: &str, items: Vec<MenuItem>) -> MenuItem {
        MenuItem::new(Kind::Submenu(items), title)
    }

    /// `folderItem`: a bookmark folder, its "Empty" row, and its group commands when it holds links. Only a menu
    /// that `holds_arc_holders` makes a folder named `… (Arc)` an Arc holder.
    fn folder(
        &self,
        title: &str,
        children: &[Bookmark],
        id: Option<&str>,
        holds_arc_holders: bool,
        arc_holder: bool,
    ) -> MenuItem {
        let mut items = self.bookmarks(children, holds_arc_holders);
        if children.is_empty() {
            items.push(MenuItem::empty());
        }
        if let Some(id) = id.filter(|_| has_group_links(children)) {
            items.push(MenuItem::separator());
            items.push(self.named("Add to Sidebar as Group", Cmd::AddFolderToSidebar, id));
            if arc_holder
                && children
                    .iter()
                    .any(|c| c.url.is_none() && has_group_links(&c.children))
            {
                items.push(self.named("Restore Arc Folders as Groups", Cmd::RestoreArcFolders, id));
            }
        }
        MenuItem {
            symbol: Some("folder"),
            ..self.sub(title, items)
        }
    }

    /// `addBookmarks`.
    fn bookmarks(&self, nodes: &[Bookmark], holds_arc_holders: bool) -> Vec<MenuItem> {
        nodes
            .iter()
            .map(|node| match &node.url {
                None => self.folder(
                    &node.title,
                    &node.children,
                    Some(&node.id),
                    holds_arc_holders,
                    holds_arc_holders && node.title.ends_with(" (Arc)"),
                ),
                Some(url) => {
                    let title = if node.title.is_empty() {
                        url
                    } else {
                        &node.title
                    };
                    self.named(title, Cmd::OpenBookmark, &node.id)
                }
            })
            .collect()
    }
}

/// `hasGroupLinks`: a web or file link anywhere below the nodes.
fn has_group_links(nodes: &[Bookmark]) -> bool {
    nodes.iter().any(|node| match &node.url {
        None => has_group_links(&node.children),
        Some(url) => {
            let url = url.to_ascii_lowercase();
            ["http:", "https:", "file:"]
                .iter()
                .any(|p| url.starts_with(p))
        }
    })
}

/// Whether a configured Help URL shows its row: an http or https URL (`videoTourItem`).
fn web_url(url: Option<&str>) -> bool {
    url.is_some_and(|u| u.starts_with("http:") || u.starts_with("https:"))
}

fn top(title: &str, items: Vec<MenuItem>) -> Menu {
    Menu {
        title: title.to_owned(),
        items,
        hidden: false,
    }
}

/// `MainMenu.build` (`MainMenu.swift:58-308`) with the dynamic menus of `refresh` (`:368-572`).
pub fn main_menu(state: &MenuState, app_name: &str) -> Vec<Menu> {
    let b = Builder { state };
    let no_bookmarks = !state.bookmarks_shown;
    let many_profiles = state.profiles.len() >= 2;

    let app = top(
        app_name,
        vec![
            MenuItem::new(Kind::Standard("app:about"), format!("About {app_name}")),
            MenuItem::new(Kind::Standard("app:checkForUpdates"), "Check for Updates…"),
            MenuItem::separator(),
            b.cmd(Cmd::OpenSettings),
            b.cmd(Cmd::ImportBrowserData),
            MenuItem::separator(),
            b.sub("Services", Vec::new()),
            MenuItem::separator(),
            b.std(&format!("Hide {app_name}"), "std:hide:"),
            b.std("Hide Others", "std:hideOtherApplications:"),
            b.std("Show All", "std:unhideAllApplications:"),
            MenuItem::separator(),
            b.std(&format!("Quit {app_name}"), "std:quit:"),
        ],
    );

    let little_in_profile = state
        .profiles
        .iter()
        .map(|p| b.named(&p.title, Cmd::NewLittleArdia, &p.id))
        .collect();
    let file = top(
        "File",
        vec![
            b.cmd(Cmd::NewTab),
            b.cmd(Cmd::NewTabInGroup),
            b.cmd(Cmd::NewWindow),
            b.cmd(Cmd::NewIncognitoWindow),
            b.cmd(Cmd::NewLittleArdia),
            b.sub("New Little Ardia Window in Profile", little_in_profile)
                .hide(!many_profiles),
            b.cmd(Cmd::ToggleOpenLinksInLittleArdia),
            b.cmd(Cmd::ReopenClosedTab),
            b.cmd(Cmd::ReopenClosedWindow),
            b.cmd(Cmd::OpenFile),
            MenuItem::separator(),
            b.cmd(Cmd::FocusCommandBar),
            MenuItem::separator(),
            b.std("Close Window", "std:closeWindow:"),
            b.cmd(Cmd::CloseTab),
            b.cmd(Cmd::CloseAllTabs),
            b.cmd(Cmd::CleanUpTabs),
            MenuItem::separator(),
            b.cmd(Cmd::SavePage),
            b.sub("Share", vec![b.cmd(Cmd::Share)]),
            b.cmd(Cmd::EmailPageLocation),
            b.cmd(Cmd::Print),
            b.cmd(Cmd::PrintWithSystemDialog),
        ],
    );

    let edit = top(
        "Edit",
        vec![
            b.std("Undo", "std:undo:"),
            b.std("Redo", "std:redo:"),
            MenuItem::separator(),
            b.std("Cut", "std:cut:"),
            b.std("Copy", "std:copy:"),
            b.cmd(Cmd::CopyUrl),
            b.cmd(Cmd::CopyUrlAsMarkdown),
            b.std("Paste", "std:paste:"),
            b.std("Paste and Match Style", "std:pasteAndMatchStyle:"),
            b.std("Delete", "std:delete:"),
            b.std("Select All", "std:selectAll:"),
            MenuItem::separator(),
            b.sub(
                "Find",
                vec![
                    b.cmd(Cmd::FindInPage),
                    b.cmd(Cmd::FindAndReplace),
                    b.cmd(Cmd::FindNext),
                    b.cmd(Cmd::FindPrevious),
                    b.cmd(Cmd::UseSelectionForFind),
                    b.cmd(Cmd::JumpToSelection),
                ],
            ),
            b.sub(
                "Spelling and Grammar",
                vec![
                    b.std("Show Spelling and Grammar", "std:showGuessPanel:"),
                    b.std("Check Document Now", "std:checkSpelling:"),
                    MenuItem::separator(),
                    b.std(
                        "Check Spelling While Typing",
                        "std:toggleContinuousSpellChecking:",
                    ),
                    b.std("Check Grammar With Spelling", "std:toggleGrammarChecking:"),
                    b.std(
                        "Correct Spelling Automatically",
                        "std:toggleAutomaticSpellingCorrection:",
                    ),
                ],
            ),
            b.sub(
                "Substitutions",
                vec![
                    b.std("Show Substitutions", "std:orderFrontSubstitutionsPanel:"),
                    MenuItem::separator(),
                    b.std("Smart Copy/Paste", "std:toggleSmartInsertDelete:"),
                    b.std("Smart Quotes", "std:toggleAutomaticQuoteSubstitution:"),
                    b.std("Smart Dashes", "std:toggleAutomaticDashSubstitution:"),
                    b.std("Smart Links", "std:toggleAutomaticLinkDetection:"),
                    b.std("Data Detectors", "std:toggleAutomaticDataDetection:"),
                    b.std("Text Replacement", "std:toggleAutomaticTextReplacement:"),
                ],
            ),
            b.sub(
                "Transformations",
                vec![
                    b.std("Make Upper Case", "std:uppercaseWord:"),
                    b.std("Make Lower Case", "std:lowercaseWord:"),
                    b.std("Capitalize", "std:capitalizeWord:"),
                ],
            ),
            b.sub(
                "Speech",
                vec![
                    b.std("Start Speaking", "std:startSpeaking:"),
                    b.std("Stop Speaking", "std:stopSpeaking:"),
                ],
            ),
            b.sub(
                "AutoFill",
                vec![
                    b.arg(Cmd::Autofill, "contact"),
                    b.arg(Cmd::Autofill, "passwords"),
                    b.arg(Cmd::Autofill, "creditCard"),
                ],
            ),
        ],
    );

    let view = top(
        "View",
        vec![
            b.sub(
                "Appearance",
                vec![
                    b.arg(Cmd::SetAppearance, "auto"),
                    b.arg(Cmd::SetAppearance, "light"),
                    b.arg(Cmd::SetAppearance, "dark"),
                ],
            ),
            b.cmd(Cmd::Stop),
            b.cmd(Cmd::Reload),
            MenuItem {
                alternate: true,
                ..b.cmd(Cmd::ForceReload)
            },
            MenuItem::separator(),
            b.cmd(Cmd::ToggleTabLayout),
            b.cmd(Cmd::ToggleSidebar),
            b.cmd(Cmd::ToggleSidebarSide),
            MenuItem::separator(),
            b.cmd(Cmd::OpenSplitPane),
            b.cmd(Cmd::FocusNextPane),
            b.cmd(Cmd::FocusPreviousPane),
            MenuItem::separator().hide(no_bookmarks),
            b.sub(
                "Show Bookmarks Bar",
                vec![
                    b.arg(Cmd::SetBookmarksBar, "always"),
                    b.arg(Cmd::SetBookmarksBar, "newTab"),
                    b.arg(Cmd::SetBookmarksBar, "never"),
                    MenuItem::separator(),
                    b.cmd(Cmd::ToggleBookmarksBar),
                ],
            )
            .hide(no_bookmarks),
            MenuItem::separator(),
            b.cmd(Cmd::ToggleFullUrl),
            b.cmd(Cmd::ToggleAddressBar),
            b.cmd(Cmd::ToggleMinimalism),
            b.cmd(Cmd::Cast),
            b.cmd(Cmd::TogglePageEngine),
            b.cmd(Cmd::ToggleReader),
            MenuItem::separator(),
            b.cmd(Cmd::ZoomReset),
            b.cmd(Cmd::ZoomIn),
            b.cmd(Cmd::ZoomOut),
            MenuItem::separator(),
            b.cmd(Cmd::HideElement),
            b.cmd(Cmd::ShowHiddenElements),
            MenuItem::separator(),
            b.std("Enter Full Screen", "std:toggleFullScreen:"),
            MenuItem::separator(),
            b.sub(
                "Developer",
                vec![
                    b.cmd(Cmd::ViewSource),
                    b.cmd(Cmd::DevTools),
                    b.cmd(Cmd::InspectElements),
                    b.cmd(Cmd::JavaScriptConsole),
                    b.cmd(Cmd::ToggleJavaScriptFromAppleEvents),
                    b.hidden(Cmd::ToggleDevTools, None),
                    b.hidden(Cmd::CaretBrowsing, None),
                ],
            ),
        ],
    );

    let move_to_profile = state
        .profiles
        .iter()
        .map(|p| MenuItem {
            checked: p.current,
            ..b.named(&p.title, Cmd::MoveTabToProfile, &p.id)
        })
        .chain([
            MenuItem::separator(),
            b.named("New Profile…", Cmd::MoveTabToProfile, "new"),
        ])
        .collect();
    let mut move_to_window: Vec<MenuItem> = state
        .windows
        .iter()
        .map(|w| b.named(&w.title, Cmd::MoveTabToWindow, &w.id))
        .collect();
    if !move_to_window.is_empty() {
        move_to_window.push(MenuItem::separator());
    }
    move_to_window.push(b.named("New Window", Cmd::MoveTabToWindow, "new"));
    let to_folder = state
        .bookmark_folders
        .iter()
        .map(|f| b.named(&f.title, Cmd::AddBookmarkToFolder, &f.id))
        .chain([
            MenuItem::separator(),
            b.named("New Folder…", Cmd::AddBookmarkToFolder, "new"),
        ])
        .collect();
    let mut tabs = vec![
        b.cmd(Cmd::Back),
        b.cmd(Cmd::Forward),
        MenuItem::separator(),
        b.cmd(Cmd::NextTab),
        b.cmd(Cmd::PreviousTab),
        b.hidden(Cmd::MoveTabDown, None),
        b.hidden(Cmd::MoveTabUp, None),
        b.cmd(Cmd::SearchTabs),
        b.hidden(Cmd::TabSwitcher, Some("forward")),
        b.hidden(Cmd::TabSwitcher, Some("backward")),
        b.hidden(Cmd::ReturnToPinnedUrl, None),
    ];
    tabs.extend((1..=8).map(|n| b.hidden(Cmd::SelectTab, Some(&n.to_string()))));
    let tile = b.arg(Cmd::TogglePin, "tile");
    let tile_hidden = !tile.enabled;
    tabs.extend([
        b.hidden(Cmd::SelectLastTab, None),
        MenuItem::separator(),
        b.cmd(Cmd::TogglePin),
        tile.hide(tile_hidden),
        b.cmd(Cmd::TogglePinnedRow),
        b.cmd(Cmd::DuplicateTab),
        b.cmd(Cmd::NewGroupWithTabs),
        b.hidden(Cmd::CloseTabGroup, None),
        MenuItem::separator(),
        b.sub("Move to Profile", move_to_profile),
        b.sub("Move to Window", move_to_window),
        MenuItem::separator().hide(no_bookmarks),
        b.cmd(Cmd::BookmarkPage).hide(no_bookmarks),
        b.sub("Add Bookmark to Folder", to_folder)
            .hide(no_bookmarks),
        MenuItem::separator(),
        b.cmd(Cmd::RenameTab),
        b.cmd(Cmd::ChangeTabIcon),
        b.cmd(Cmd::ToggleMute),
    ]);
    let tabs = top("Tabs", tabs);

    let mut bookmarks = vec![
        b.cmd_titled(Cmd::BookmarkPage, None, Some("Bookmark This Page")),
        b.cmd(Cmd::BookmarkAllTabs),
        b.cmd(Cmd::ManageBookmarks),
        b.cmd(Cmd::ExportBookmarks),
        MenuItem::separator(),
    ];
    if !state.recent_bookmarks.is_empty() {
        bookmarks.push(MenuItem::header("Recent Bookmarks"));
        bookmarks.extend(b.bookmarks(&state.recent_bookmarks, false));
        bookmarks.push(MenuItem::separator());
    }
    bookmarks.push(b.folder("Bookmarks Bar", &state.bookmarks_bar, None, true, false));
    bookmarks.push(b.folder(
        "Other Bookmarks",
        &state.other_bookmarks,
        None,
        false,
        false,
    ));
    let bookmarks = Menu {
        hidden: no_bookmarks,
        ..top("Bookmarks", bookmarks)
    };

    let mut history = vec![
        b.cmd(Cmd::ShowHistory),
        b.cmd(Cmd::ClearBrowsingData),
        MenuItem::separator(),
        MenuItem::header("Recently Closed"),
    ];
    history.extend(
        state
            .recently_closed
            .iter()
            .map(|e| b.named(&e.title, Cmd::RestoreClosed, &e.id)),
    );
    if state.recently_closed.is_empty() {
        history.push(MenuItem::empty());
    }
    if !state.recently_closed_groups.is_empty() {
        history.push(MenuItem::separator());
        history.push(MenuItem::header("Recently Closed Groups"));
        history.extend(
            state
                .recently_closed_groups
                .iter()
                .map(|e| b.named(&e.title, Cmd::RestoreClosed, &e.id)),
        );
    }
    history.extend([MenuItem::separator(), b.cmd(Cmd::ClearRecentlyClosed)]);
    let history = top("History", history);

    let mut extensions: Vec<MenuItem> = state
        .extensions
        .iter()
        .map(|e| b.named(&e.title, Cmd::OpenExtension, &e.id))
        .collect();
    if !extensions.is_empty() {
        extensions.push(MenuItem::separator());
    }
    extensions.extend([
        b.cmd(Cmd::AddExtension),
        b.cmd(Cmd::ManageExtensions),
        b.cmd(Cmd::PinExtensions),
    ]);
    let extensions = top("Extensions", extensions);

    let mut profiles = Vec::new();
    for p in &state.profiles {
        profiles.push(MenuItem {
            checked: p.current,
            ..b.named(&p.title, Cmd::SwitchProfile, &p.id)
        });
        // `commandAlternate(of:)`: New Window in the profile while Command is added to the switch key. The row hides
        // when that key is taken, because `menuBarBindings` keeps an empty binding for it.
        profiles.push(MenuItem {
            alternate: true,
            hidden: state
                .shortcuts
                .get(&item_id(Cmd::NewWindow, Some(&p.id)))
                .is_none_or(Vec::is_empty),
            ..b.named(&format!("{} ↗", p.title), Cmd::NewWindow, &p.id)
        });
    }
    profiles.extend([
        MenuItem::separator(),
        b.cmd(Cmd::NextProfile),
        b.cmd(Cmd::PreviousProfile),
        MenuItem::separator(),
        b.cmd(Cmd::NewProfile),
    ]);
    let window = top(
        "Window",
        vec![
            b.std("Minimize", "std:performMiniaturize:"),
            MenuItem {
                alternate: true,
                ..b.std("Minimize All", "std:miniaturizeAll:")
            },
            b.std("Zoom", "std:performZoom:"),
            b.std("Arrange in Front", "std:arrangeWindowsInFront:"),
            b.std("Keep Window on Top", "std:toggleKeepOnTop:"),
            MenuItem::separator(),
            b.cmd(Cmd::Downloads),
            b.cmd(Cmd::TaskManager),
            b.cmd(Cmd::MergeAllWindows),
            MenuItem::separator().hide(!many_profiles),
            b.sub("Profiles", profiles).hide(!many_profiles),
            b.hidden(Cmd::OpenProfileMenu, None),
        ],
    );

    let mut help = vec![
        b.cmd(Cmd::ReportProblem),
        b.cmd(Cmd::KeyboardShortcuts),
        b.cmd(Cmd::ToolTour),
        b.cmd(Cmd::VideoTour)
            .hide(!web_url(state.video_tour_url.as_deref())),
        b.cmd(Cmd::ReleaseNotes)
            .hide(!web_url(state.release_notes_url.as_deref())),
        MenuItem::separator(),
        b.cmd(Cmd::CopyDiagnostics),
        b.cmd(Cmd::CopyLastFreeze),
    ];
    if state.debug {
        help.extend([MenuItem::separator(), b.cmd(Cmd::ShowOnboarding)]);
    }
    let help = top("Help", help);

    vec![
        app, file, edit, view, tabs, bookmarks, history, extensions, window, help,
    ]
}

/// The rows a menu shows while `held` modifiers are down: hidden rows drop, and an alternate row replaces the row
/// before it when the held set is exactly its key's modifiers (AppKit's `isAlternate`). With no key, an alternate
/// takes Option (Force Reload, Minimize All) or Command (a profile's New Window row).
pub fn shown<'a>(items: &'a [MenuItem], held: &BTreeSet<Modifier>) -> Vec<&'a MenuItem> {
    let mut rows: Vec<&MenuItem> = Vec::new();
    for item in items.iter().filter(|i| !i.hidden) {
        if !item.alternate {
            rows.push(item);
            continue;
        }
        if held == &alternate_modifiers(item) {
            rows.pop();
            rows.push(item);
        }
    }
    rows
}

/// The modifiers that show an alternate row.
pub fn alternate_modifiers(item: &MenuItem) -> BTreeSet<Modifier> {
    match (&item.key, &item.kind) {
        (Some(key), _) => key.modifiers.iter().copied().collect(),
        (
            None,
            Kind::Command {
                cmd: Cmd::NewWindow,
                ..
            },
        ) => [Modifier::Command].into(),
        (None, _) => [Modifier::Option].into(),
    }
}

/// Every command and standard row of the tree, hidden aliases included, depth first: what the host binds and the
/// dispatcher can receive.
pub fn rows(menus: &[Menu]) -> Vec<&MenuItem> {
    fn walk<'a>(items: &'a [MenuItem], out: &mut Vec<&'a MenuItem>) {
        for item in items {
            match &item.kind {
                Kind::Submenu(children) => walk(children, out),
                Kind::Command { .. } | Kind::Standard(_) => out.push(item),
                Kind::Header | Kind::Separator => {}
            }
        }
    }
    let mut out = Vec::new();
    for menu in menus {
        walk(&menu.items, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::dispatch::{Keys, click};
    use crate::commands::key_notation::parse_shortcut;
    use crate::commands::menu_state::menu_state;
    use crate::commands::shortcuts::resolve_for;
    use crate::commands::source::{Bookmark, CommandSource, Entry, Fixture, Responder};

    fn menus() -> Vec<Menu> {
        main_menu(&menu_state(&Fixture::default().snapshot(), None), "Ria")
    }

    fn menu<'a>(menus: &'a [Menu], title: &str) -> &'a Menu {
        menus.iter().find(|m| m.title == title).unwrap()
    }

    #[test]
    fn the_menus_follow_ardia_order_and_keys() {
        let menus = menus();
        let titles: Vec<&str> = menus.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Ria",
                "File",
                "Edit",
                "View",
                "Tabs",
                "Bookmarks",
                "History",
                "Extensions",
                "Window",
                "Help"
            ]
        );
        let file = menu(&menus, "File");
        assert_eq!(file.items[0].title, "New Tab");
        assert_eq!(file.items[0].key, Some(parse_shortcut("⌘T")));
        let app = menu(&menus, "Ria");
        assert_eq!(app.items.last().unwrap().key, Some(parse_shortcut("⌘Q")));
        // Each command row's key is the key the shortcut table resolves for the same id.
        let state = menu_state(&Fixture::default().snapshot(), None);
        for row in rows(&menus) {
            let id = row.id().unwrap();
            let stored = state.shortcuts.get(&id).and_then(|k| k.first());
            if let (Some(key), Some(stored)) = (&row.key, stored) {
                assert_eq!(*key, stored_shortcut(stored), "{id}");
            }
        }
    }

    #[test]
    fn history_lists_closed_tabs_and_groups() {
        let menus = menus();
        let history = menu(&menus, "History");
        let titles: Vec<&str> = history.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            &titles[..4],
            [
                "Show History…",
                "Clear Browsing Data…",
                "",
                "Recently Closed"
            ]
        );
        assert!(titles.contains(&"Recently Closed Groups"));
        assert_eq!(titles.last(), Some(&"Clear Recently Closed"));
        assert!(history.items.iter().any(|i| matches!(
            &i.kind,
            Kind::Command {
                cmd: Cmd::RestoreClosed,
                arg: Some(_)
            }
        )));
    }

    #[test]
    fn alternates_swap_with_their_modifiers() {
        let menus = menus();
        let view = menu(&menus, "View");
        let plain: Vec<&str> = shown(&view.items, &BTreeSet::new())
            .iter()
            .map(|i| i.title.as_str())
            .collect();
        assert!(plain.contains(&"Refresh") && !plain.contains(&"Force Refresh the Page"));
        let held = alternate_modifiers(
            view.items
                .iter()
                .find(|i| i.title == "Force Refresh the Page")
                .unwrap(),
        );
        let swapped: Vec<&str> = shown(&view.items, &held)
            .iter()
            .map(|i| i.title.as_str())
            .collect();
        assert!(swapped.contains(&"Force Refresh the Page") && !swapped.contains(&"Refresh"));
        // A hidden alias is not shown but keeps its key for the dispatcher.
        let tabs = menu(&menus, "Tabs");
        let alias = tabs
            .items
            .iter()
            .find(|i| i.id().as_deref() == Some("selectTab:2"))
            .unwrap();
        assert!(alias.hidden && alias.key.is_some());
    }

    #[test]
    fn bookmarks_off_hides_bookmark_rows_and_help_hides_missing_urls() {
        let mut snapshot = Fixture::default().snapshot();
        snapshot.flags.insert("showBookmarks", false);
        snapshot.video_tour_url = None;
        snapshot.release_notes_url = Some("ftp://example.com".into());
        let menus = main_menu(&menu_state(&snapshot, None), "Ria");
        assert!(menu(&menus, "Bookmarks").hidden);
        let tabs = menu(&menus, "Tabs");
        assert!(
            tabs.items
                .iter()
                .find(|i| i.title == "Edit Bookmark…" || i.title == "Bookmark This Page…")
                .is_none_or(|i| i.hidden)
        );
        let help = menu(&menus, "Help");
        assert!(
            help.items
                .iter()
                .filter(|i| i.title.ends_with("Tour") || i.title == "Release Notes")
                .all(|i| i.hidden || i.title == "Tool Tour")
        );
    }

    #[test]
    fn a_folder_of_the_bookmarks_bar_that_ends_in_arc_offers_restore() {
        fn titles(items: &[MenuItem]) -> Vec<&str> {
            items.iter().map(|i| i.title.as_str()).collect()
        }
        fn row<'a>(items: &'a [MenuItem], title: &str) -> &'a MenuItem {
            items.iter().find(|i| i.title == title).unwrap()
        }
        let docs = |id: &str| {
            Bookmark::folder(
                id,
                "Docs",
                vec![Bookmark::link(
                    id,
                    "Rust documentation",
                    "http://example.com/doc",
                )],
            )
        };
        let mut snapshot = Fixture::default().snapshot();
        snapshot.bookmarks_bar = vec![Bookmark::folder(
            "bar",
            "Work (Arc)",
            vec![docs("bar-docs")],
        )];
        snapshot.other_bookmarks = vec![Bookmark::folder(
            "other",
            "Work (Arc)",
            vec![docs("other-docs")],
        )];
        let menus = main_menu(&menu_state(&snapshot, None), "Ria");

        // The Bookmarks Bar passes the Arc holders on, so its folder is an Arc holder.
        let bar = row(&menu(&menus, "Bookmarks").items, "Bookmarks Bar");
        let work = row(bar.items(), "Work (Arc)");
        assert_eq!(
            titles(work.items()),
            [
                "Docs",
                "",
                "Add to Sidebar as Group",
                "Restore Arc Folders as Groups"
            ]
        );
        assert_eq!(
            titles(row(work.items(), "Docs").items()),
            ["Rust documentation", "", "Add to Sidebar as Group"]
        );

        // Other Bookmarks does not pass them on.
        let other = row(&menu(&menus, "Bookmarks").items, "Other Bookmarks");
        assert_eq!(
            titles(row(other.items(), "Work (Arc)").items()),
            ["Docs", "", "Add to Sidebar as Group"]
        );
    }

    #[test]
    fn a_profile_row_shows_its_new_window_row_with_command_and_hides_it_when_command_is_taken() {
        fn row<'a>(items: &'a [MenuItem], title: &str) -> &'a MenuItem {
            items.iter().find(|i| i.title == title).unwrap()
        }
        fn titles_with<'a>(items: &'a [MenuItem], held: &BTreeSet<Modifier>) -> Vec<&'a str> {
            shown(items, held)
                .iter()
                .map(|i| i.title.as_str())
                .collect()
        }
        let mut snapshot = Fixture::default().snapshot();
        // The switch key of "work" holds Command already, so its new-window row has no key and hides.
        snapshot.shortcuts.insert(
            "switchProfile:work".into(),
            vec!["j".into(), "command".into()],
        );
        // A profile without a switch key keeps the row, with Command alone as the alternate. Only the tenth
        // profile has none.
        for n in snapshot.profiles.len()..10 {
            snapshot
                .profiles
                .push(Entry::new(&format!("p{n}"), &format!("Profile {n}")));
        }
        let menus = main_menu(&menu_state(&snapshot, None), "Ria");
        let profiles = row(&menu(&menus, "Window").items, "Profiles");

        let personal = row(profiles.items(), "Personal ↗");
        assert_eq!(personal.key, Some(parse_shortcut("⌃⌘1")));
        assert!(!personal.hidden);
        let control_command = BTreeSet::from([Modifier::Control, Modifier::Command]);
        assert!(titles_with(profiles.items(), &control_command).contains(&"Personal ↗"));

        assert!(row(profiles.items(), "Work ↗").hidden);

        let tenth = row(profiles.items(), "Profile 9 ↗");
        assert_eq!((tenth.key.clone(), tenth.hidden), (None, false));
        assert_eq!(
            alternate_modifiers(tenth),
            BTreeSet::from([Modifier::Command])
        );
    }

    #[test]
    fn every_row_and_its_key_run_the_same_command() {
        let mut snapshot = Fixture::default().snapshot();
        // The window has every key: no field or page takes one.
        snapshot.responder = Responder::Window;
        let state = menu_state(&snapshot, None);
        let resolved = resolve_for(&snapshot, None);
        let menus = main_menu(&state, "Ria");
        let mut keys = Keys::default();
        let mut with_key: u64 = 0;
        // Hidden alias rows included, and the New Window row of a profile, whose key no catalog item holds.
        for row in rows(&menus) {
            let (Some(id), Some(key)) = (row.id(), &row.key) else {
                continue;
            };
            assert_eq!(
                click(&snapshot, &state, &id),
                keys.press(&snapshot, &state, &resolved, key, with_key),
                "{id}"
            );
            with_key += 1;
        }
        assert!(with_key > 0);
    }
}
