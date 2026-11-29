// Ported from ardia apps/browser/src/state/sidebar/sidebarMenu.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sidebar background menu (`sidebarMenu.ts`) and the live folder menu with its keep-open repository rows
//! (`liveMenus.ts:571-639`).
//!
//! Changes from Ardia:
//! - The fixture folder is one pull request folder of three repositories on one source, so the repository rows
//!   carry no source name, and its status line is fixed text.
//! - Add Shared Folder needs a shared folder account; the fixture has none, so the row does not show.

use super::source::{ContextMenuSource, LiveFolder, MenuItem, sections, shortcut};
use super::tabs::group_color_items;

/// `sidebarMenuItems` (`sidebarMenu.ts:24-45`).
pub fn sidebar_menu_items(s: &ContextMenuSource) -> Vec<MenuItem> {
    let set = &s.settings;
    let mut place = Vec::new();
    if set.tabs_in_sidebar {
        // `pinnedFoldMenuItem` (`pinnedFold.ts:842-852`): the fixture has pinned tabs, shown.
        place.push(
            MenuItem::new("pinnedFold", "Collapse Pinned Tabs")
                .symbol("rectangle.compress.vertical"),
        );
    }
    place.push(
        MenuItem::new("tabLayout", "Show Tabs in Sidebar")
            .symbol("sidebar.left")
            .checked(set.tabs_in_sidebar)
            .key(shortcut("toggleTabLayout")),
    );
    if set.tabs_in_sidebar {
        place.push(
            MenuItem::new("sidebarSide", "Sidebar on Right")
                .symbol("sidebar.right")
                .checked(set.sidebar_right),
        );
    }
    place.push(
        MenuItem::new("autoHide", "Auto-Hide Tabs")
            .checked(set.auto_hide)
            .key(shortcut("toggleSidebar")),
    );
    sections(vec![
        vec![
            MenuItem::new("newTab", "New Tab")
                .symbol("plus.app")
                .key(shortcut("newTab")),
            MenuItem::new("reopen", "Reopen Closed Tab").key(shortcut("reopenClosedTab")),
        ],
        vec![
            MenuItem::new("newGroup", "New Group").symbol("folder.badge.plus"),
            MenuItem::new("live", "New Live Folder").children(vec![
                MenuItem::new("live:pullRequests", "Pull Requests").symbol("arrow.triangle.pull"),
                MenuItem::new("live:documents", "Documents").symbol("doc.text"),
            ]),
        ],
        vec![MenuItem::new("newProfile", "New Profile…").symbol("plus")],
        if set.bookmarks_shown {
            vec![
                MenuItem::new("bookmarkAll", "Bookmark All Tabs…")
                    .symbol("bookmark")
                    .key(shortcut("bookmarkAllTabs")),
            ]
        } else {
            Vec::new()
        },
        place,
        vec![
            MenuItem::new("closeAll", "Close All Tabs")
                .symbol("xmark")
                .key(shortcut("closeAllTabs")),
        ],
    ])
}

/// `openSidebarMenu` (`sidebarMenu.ts:47-65`) on the fixture: the placement rows change the fixture settings.
pub fn run(s: &mut ContextMenuSource, id: &str) -> String {
    let set = &mut s.settings;
    match id {
        "tabLayout" => set.tabs_in_sidebar = !set.tabs_in_sidebar,
        "sidebarSide" => set.sidebar_right = !set.sidebar_right,
        "autoHide" => set.auto_hide = !set.auto_hide,
        _ => {}
    }
    format!("Sidebar menu: {id}")
}

/// `liveFolderMenuItems` (`liveMenus.ts:571-639`) for the fixture's pull request folder.
pub fn live_folder_menu_items(f: &LiveFolder) -> Vec<MenuItem> {
    let mut repos = f.repos.clone();
    repos.sort();
    let hidden = |r: &String| f.hidden.contains(r);
    let repo_rows = sections(vec![
        vec![
            MenuItem::new("repos:all", "Show All Repositories")
                .enabled(!f.hidden.is_empty())
                .keep_open(),
            MenuItem::new("repos:none", "Hide All Repositories")
                .enabled(repos.iter().any(|r| !hidden(r)))
                .keep_open(),
        ],
        repos
            .iter()
            .map(|r| {
                MenuItem::new(format!("repo:{r}"), r)
                    .checked(!hidden(r))
                    .keep_open()
            })
            .collect(),
        vec![
            MenuItem::new("repos:new", "Show New Repositories")
                .checked(f.show_new)
                .keep_open(),
        ],
    ]);
    sections(vec![
        vec![
            MenuItem::new("status", "Updated just now").enabled(false),
            MenuItem::new("refresh", "Refresh").symbol("arrow.clockwise"),
            MenuItem::new("read", "Mark All as Read"),
        ],
        vec![
            MenuItem::new("filter:authored", "Created by Me").checked(f.authored),
            MenuItem::new("filter:reviewRequests", "Awaiting My Review").checked(f.review_requests),
            MenuItem::new("repos", "Repositories")
                .enabled(!repos.is_empty())
                .children(repo_rows),
        ],
        vec![
            MenuItem::new("option:groupStacks", "Group Stacked Pull Requests").checked(true),
            MenuItem::new("option:showCompleted", "Show Completed"),
        ],
        vec![
            MenuItem::new("sources", "Pull Requests")
                .symbol("arrow.triangle.pull")
                .children(vec![
                    MenuItem::new("source:github", "GitHub").checked(true),
                    MenuItem::new("source:bitbucket", "Bitbucket (Not Connected)"),
                ]),
            MenuItem::new("settings", "Live Folder Settings…").symbol("gearshape"),
        ],
        vec![
            MenuItem::new("up", "Move Up")
                .symbol("arrow.up")
                .enabled(false),
            MenuItem::new("down", "Move Down"),
        ],
        vec![
            MenuItem::new("rename", "Rename…").symbol("pencil"),
            MenuItem::new("icon", "Add Icon…").symbol("photo"),
            MenuItem::new("color", "Color")
                .symbol("paintpalette")
                .children(group_color_items(None, None, false)),
        ],
        vec![MenuItem::new("delete", "Delete Live Folder").symbol("trash")],
    ])
}

/// `runRepoChoice` and `openLiveFolderMenu` (`liveMenus.ts:641-699`) on the fixture folder.
pub fn run_live(f: &mut LiveFolder, id: &str) -> String {
    match id {
        "repos:all" => f.hidden.clear(),
        "repos:none" => f.hidden = f.repos.clone(),
        "repos:new" => f.show_new = !f.show_new,
        "filter:authored" => f.authored = !f.authored,
        "filter:reviewRequests" => f.review_requests = !f.review_requests,
        _ => {
            if let Some(repo) = id.strip_prefix("repo:") {
                if f.hidden.iter().any(|r| r == repo) {
                    f.hidden.retain(|r| r != repo);
                } else {
                    f.hidden.push(repo.to_owned());
                }
            }
        }
    }
    format!("Live folder menu: {id}")
}

#[cfg(test)]
mod tests {
    use super::super::source::context_menus_fixture;
    use super::*;

    #[test]
    fn the_sidebar_menu_follows_the_layout() {
        let mut s = context_menus_fixture();
        let items = sidebar_menu_items(&s);
        assert!(items.iter().any(|i| i.id == "sidebarSide"));
        assert!(
            items
                .iter()
                .any(|i| i.id == "tabLayout" && i.checked && i.key.as_deref() == Some("⇧⌘S"))
        );
        run(&mut s, "tabLayout");
        let items = sidebar_menu_items(&s);
        assert!(
            !items
                .iter()
                .any(|i| i.id == "sidebarSide" || i.id == "pinnedFold")
        );
    }

    #[test]
    fn repository_rows_toggle_and_the_bulk_rows_follow() {
        let mut f = context_menus_fixture().live;
        run_live(&mut f, "repos:none");
        let items = live_folder_menu_items(&f);
        let repos = items
            .iter()
            .find(|i| i.id == "repos")
            .unwrap()
            .children
            .clone()
            .unwrap();
        assert!(repos.iter().any(|i| i.id == "repos:none" && !i.enabled));
        assert!(
            repos
                .iter()
                .filter(|i| i.id.starts_with("repo:"))
                .all(|i| !i.checked)
        );
        run_live(&mut f, "repo:i098/ria");
        assert_eq!(f.hidden.len(), 2);
    }
}
