// Ported from ardia apps/browser/src/state/bookmarks/barMenus.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The bookmark menus: the link rows every link menu shares (`linkMenus.ts`), the bookmarks bar menus
//! (`barMenus.ts`), and the Organize and row menus of the bookmarks page (`bookmarkMenus.ts`).
//!
//! Changes from Ardia:
//! - Export Bookmarks shows: the fixture is the Mac build, whose platform exports bookmarks.
//! - A pick says what it did; it opens, edits and deletes nothing.

use super::source::{
    ContextMenuSource, MenuBookmark, MenuItem, MenuKind, sections, shortcut, with_alternate,
};

/// `OPEN_SYMBOLS` (`linkMenus.ts:7`).
const TAB: &str = "plus.app";
const WINDOW: &str = "macwindow.badge.plus";
const INCOGNITO: &str = "eyeglasses";
const SPLIT: &str = "rectangle.split.2x1";

/// `openLinkItems` (`linkMenus.ts:9-16`).
pub fn open_link_items(split: bool) -> Vec<MenuItem> {
    let mut out = vec![
        MenuItem::new("tab", "Open in New Tab").symbol(TAB),
        MenuItem::new("window", "Open in New Window").symbol(WINDOW),
        MenuItem::new("incognito", "Open in Incognito Window").symbol(INCOGNITO),
    ];
    if split {
        out.push(MenuItem::new("split", "Open in Split View").symbol(SPLIT));
    }
    out
}

/// `openAllItems` (`linkMenus.ts:18-25`): `count` names the number of links in the titles; `None` says "All".
pub fn open_all_items(links: usize, count: Option<usize>) -> Vec<MenuItem> {
    let what = count.map_or_else(|| "All".to_owned(), |n| n.to_string());
    let tabs = if count == Some(1) { "Tab" } else { "Tabs" };
    vec![
        MenuItem::new("openAll", format!("Open {what} in New {tabs}"))
            .symbol(TAB)
            .enabled(links > 0),
        MenuItem::new("openAllWindow", format!("Open {what} in New Window"))
            .symbol(WINDOW)
            .enabled(links > 0),
        MenuItem::new(
            "openAllIncognito",
            format!("Open {what} in Incognito Window"),
        )
        .symbol(INCOGNITO)
        .enabled(links > 0),
    ]
}

/// `copyLinkItems` (`linkMenus.ts:27-33`): Copy Link, and its Markdown copy while Option is held.
pub fn copy_link_items(count: usize) -> Vec<MenuItem> {
    let n = if count == 1 {
        "Link".to_owned()
    } else {
        format!("{count} Links")
    };
    with_alternate(
        MenuItem::new("copy", format!("Copy {n}"))
            .symbol("link")
            .enabled(count > 0),
        MenuItem::new("copyMarkdown", format!("Copy {n} as Markdown"))
            .symbol("link")
            .enabled(count > 0),
        None,
    )
}

/// `openImportButtonMenu` (`barMenus.ts:12-15`).
pub fn import_button_menu_items() -> Vec<MenuItem> {
    vec![MenuItem::new("hide", "Hide Import Bookmarks Button")]
}

fn folder_items(
    node: &MenuBookmark,
    show_path: Option<bool>,
    rename: &str,
    new_folder: &str,
) -> Vec<MenuItem> {
    let mut open = open_all_items(node.links, None);
    if show_path == Some(true) {
        open.push(MenuItem::new("show", "Show in Folder").symbol("folder"));
    }
    let mut group = vec![
        MenuItem::new("addGroup", "Add to Sidebar as Group")
            .symbol("sidebar.left")
            .enabled(node.makes_group),
    ];
    if node.restores_arc {
        group.push(MenuItem::new("restoreArc", "Restore Arc Folders as Groups"));
    }
    sections(vec![
        open,
        group,
        vec![
            MenuItem::new(rename, "Rename…").symbol("pencil"),
            MenuItem::new(new_folder, "New Folder…").symbol("folder.badge.plus"),
        ],
        vec![MenuItem::new("delete", "Delete Folder").symbol("trash")],
    ])
}

fn link_items(show_path: bool) -> Vec<MenuItem> {
    let mut open = open_link_items(true);
    if show_path {
        open.push(MenuItem::new("show", "Show in Folder").symbol("folder"));
    }
    sections(vec![
        open,
        copy_link_items(1),
        vec![MenuItem::new("edit", "Edit…").symbol("pencil")],
        vec![MenuItem::new("delete", "Delete").symbol("trash")],
    ])
}

/// `barMenuItems` (`barMenus.ts:19-53`): a link, a folder, or the bar background.
pub fn bar_menu_items(node: Option<&MenuBookmark>, bar_shown: bool) -> Vec<MenuItem> {
    match node {
        Some(n) if n.url.is_some() => link_items(false),
        Some(n) => folder_items(n, None, "rename", "addFolder"),
        None => sections(vec![
            vec![
                MenuItem::new("addPage", "Add Page…").symbol("bookmark"),
                MenuItem::new("addFolder", "New Folder…").symbol("folder.badge.plus"),
            ],
            vec![
                MenuItem::new("manage", "Manage Bookmarks")
                    .symbol("book")
                    .key(shortcut("manageBookmarks")),
                MenuItem::new("toggleBar", "Show Bookmarks Bar")
                    .checked(bar_shown)
                    .key(shortcut("toggleBookmarksBar")),
            ],
        ]),
    }
}

/// `organizeMenuItems` (`bookmarkMenus.ts:15-21`).
pub fn organize_menu_items() -> Vec<MenuItem> {
    vec![
        MenuItem::new("bookmark", "Add Page…").symbol("bookmark"),
        MenuItem::new("folder", "New Folder…").symbol("folder.badge.plus"),
        MenuItem::separator(),
        MenuItem::new("import", "Import Bookmarks…").symbol("square.and.arrow.down"),
        MenuItem::new("export", "Export Bookmarks…").symbol("square.and.arrow.up"),
    ]
}

/// `bookmarkRowMenuItems` and `rowMenuTarget` (`bookmarkMenus.ts:39-73`): one link, one folder, or many rows.
pub fn bookmark_row_menu_items(nodes: &[&MenuBookmark], show_path: bool) -> Vec<MenuItem> {
    match nodes {
        [] => Vec::new(),
        [n] if n.url.is_some() => link_items(show_path),
        [n] => folder_items(n, Some(show_path), "edit", "newFolder"),
        many => {
            let links: usize = many
                .iter()
                .map(|n| if n.url.is_some() { 1 } else { n.links })
                .sum();
            let noun = if many.iter().all(|n| n.url.is_some()) {
                "Bookmarks"
            } else if many.iter().all(|n| n.url.is_none()) {
                "Folders"
            } else {
                "Items"
            };
            sections(vec![
                open_all_items(links, Some(links)),
                copy_link_items(links),
                vec![
                    MenuItem::new("delete", format!("Delete {} {noun}", many.len()))
                        .symbol("trash"),
                ],
            ])
        }
    }
}

/// `openBarMenu`, `openOrganizeMenu` and `openBookmarkRowMenu` on the fixture: Show Bookmarks Bar and Hide Import
/// Bookmarks Button change the fixture; the rest say what they would do.
pub fn run(s: &mut ContextMenuSource, kind: &MenuKind, id: &str) -> String {
    if id == "toggleBar" {
        s.settings.bar_shown = !s.settings.bar_shown;
    }
    let target = match kind {
        MenuKind::BarNode(node) => s
            .bar
            .iter()
            .find(|b| &b.id == node)
            .map(|b| b.title.clone()),
        MenuKind::BookmarkRows { ids, .. } => Some(format!("{} rows", ids.len())),
        _ => None,
    };
    match target {
        Some(t) => format!("Bookmark menu: {id} on “{t}”"),
        None => format!("Bookmark menu: {id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::source::context_menus_fixture;
    use super::*;

    #[test]
    fn an_empty_folder_cannot_open_all_and_arc_restore_is_conditional() {
        let s = context_menus_fixture();
        let reading = bar_menu_items(Some(&s.bar[1]), true);
        assert!(reading.iter().any(|i| i.id == "openAll" && i.enabled));
        assert!(reading.iter().any(|i| i.id == "restoreArc"));
        let empty = bar_menu_items(Some(&s.bar[2]), true);
        assert!(
            empty
                .iter()
                .all(|i| !i.id.starts_with("openAll") || !i.enabled)
        );
        assert!(!empty.iter().any(|i| i.id == "restoreArc"));
        let bar = bar_menu_items(None, false);
        assert!(bar.iter().any(|i| i.id == "toggleBar" && !i.checked));
    }

    #[test]
    fn many_rows_count_links_and_name_the_kind() {
        let s = context_menus_fixture();
        let rows: Vec<&MenuBookmark> = s.rows.iter().collect();
        let items = bookmark_row_menu_items(&rows, false);
        assert_eq!(items[0].title, "Open 7 in New Tabs");
        assert!(items.iter().any(|i| i.title == "Delete 3 Items"));
        assert!(
            items
                .iter()
                .any(|i| i.title == "Copy 7 Links as Markdown" && i.alternate)
        );
        let one = bookmark_row_menu_items(&rows[..1], true);
        assert!(one.iter().any(|i| i.id == "show"));
    }
}
