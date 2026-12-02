// Ported from ardia apps/browser/src/state/sidebar/tabMenu.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab menus: one tab (`tabMenu.ts`), the selected tabs (`multiTabMenu.ts`), and a tab group (`groupMenu.ts`),
//! with the destination submenus of `menuParts.ts`.
//!
//! Changes from Ardia:
//! - A destination is a row id with a prefix (`profile:work`, `window:new`, `group:trip`, `folder:bar`,
//!   `color:blue`), not a value object, so every pick is one stable id.
//! - The calendar rows of a pinned calendar tab, Send Tab and the shared folder rows have no fixture data, so the
//!   fixture shows none of them. Plug-ins add one fixture row.
//! - A pick changes the fixture and says what it did; it moves no real tab.

use super::source::{
    ContextMenuSource, MenuItem, MenuTab, Mute, Pin, hint_when, sections, with_alternate,
};
use crate::sidebar::kit::tokens::{GroupColor, group_tint};

/// The plug-in row of the fixture, shown outside incognito (`pluginMenuItems`).
const PLUGIN: (&str, &str) = ("plugin:reader", "Save to Reader");

/// `tabMenuFacts` (`tabMenu.ts:5-24`).
struct Facts {
    housed: bool,
    member_pin: bool,
    section: Pin,
    above: Vec<String>,
    below: Vec<String>,
    others: Vec<String>,
    group: Option<String>,
    split: bool,
    incognito: bool,
    across: bool,
    active: bool,
}

fn facts(s: &ContextMenuSource, tab: &MenuTab) -> Facts {
    let list: Vec<String> = s
        .tabs
        .iter()
        .filter(|t| !t.housed)
        .map(|t| t.id.clone())
        .collect();
    let index = list.iter().position(|id| *id == tab.id);
    let (above, below) = match index {
        Some(i) if !tab.housed => (list[..i].to_vec(), list[i + 1..].to_vec()),
        _ => (Vec::new(), Vec::new()),
    };
    Facts {
        housed: tab.housed,
        member_pin: tab.housed && tab.pin == Pin::None,
        section: tab.pin,
        above,
        below,
        others: if tab.housed {
            Vec::new()
        } else {
            list.into_iter().filter(|id| *id != tab.id).collect()
        },
        group: tab.group.clone(),
        split: tab.split,
        incognito: tab.incognito,
        across: !s.settings.tabs_in_sidebar,
        active: s.active == tab.id,
    }
}

fn profile_name(s: &ContextMenuSource, id: &str) -> String {
    s.profiles
        .iter()
        .find(|(p, _)| p == id)
        .map_or_else(|| "Profile".into(), |(_, n)| n.clone())
}

/// `pinnedSectionTitle` (`model.ts:95`).
fn pinned_section_title(s: &ContextMenuSource, tab: &MenuTab) -> String {
    format!("Pinned in {}", profile_name(s, &tab.profile))
}

/// `togglePinTitle` (`model.ts:96`).
fn toggle_pin_title(tab: &MenuTab) -> &'static str {
    match tab.pin {
        Pin::Row => "Unpin",
        Pin::Tile => "Unpin from Top Apps",
        Pin::None => "Move to Top Apps",
    }
}

/// `profileItems` (`menuParts.ts:43-49`): every profile, the current one checked and off, then New Profile.
fn profile_items(s: &ContextMenuSource, current: impl Fn(&str) -> bool) -> Vec<MenuItem> {
    let mut out: Vec<MenuItem> = s
        .profiles
        .iter()
        .map(|(id, name)| {
            MenuItem::new(format!("profile:{id}"), name)
                .checked(current(id))
                .enabled(!current(id))
        })
        .collect();
    out.push(MenuItem::separator());
    out.push(MenuItem::new("profile:new", "New Profile…"));
    out
}

/// `windowItems` (`menuParts.ts:51-58`): the other windows, then New Window.
fn window_items(s: &ContextMenuSource) -> Vec<MenuItem> {
    let mut out: Vec<MenuItem> = s
        .windows
        .iter()
        .filter(|(id, _)| *id != s.window)
        .map(|(id, title)| MenuItem::new(format!("window:{id}"), title))
        .collect();
    if !out.is_empty() {
        out.push(MenuItem::separator());
    }
    out.push(MenuItem::new("window:new", "New Window"));
    out
}

/// `groupItems` (`menuParts.ts:60-74`): the groups of the window by title, the pinned ones first under a header.
fn group_items(s: &ContextMenuSource, exclude: Option<&str>) -> Vec<MenuItem> {
    let item = |g: &&super::source::MenuGroup| MenuItem::new(format!("group:{}", g.id), &g.name);
    let listed: Vec<_> = s
        .groups
        .iter()
        .filter(|g| Some(g.id.as_str()) != exclude)
        .collect();
    let mut pinned: Vec<MenuItem> = listed.iter().filter(|g| g.pinned).map(item).collect();
    let mut rest: Vec<MenuItem> = listed.iter().filter(|g| !g.pinned).map(item).collect();
    pinned.sort_by(|a, b| a.title.cmp(&b.title));
    rest.sort_by(|a, b| a.title.cmp(&b.title));
    if pinned.is_empty() {
        return rest;
    }
    let mut out = vec![MenuItem::new("pinnedGroupsHeader", "Pinned").enabled(false)];
    out.extend(pinned);
    if !rest.is_empty() {
        out.push(MenuItem::separator());
        out.extend(rest);
    }
    out
}

/// `bookmarkFolderItems` (`menuParts.ts:76-87`).
fn bookmark_folder_items(s: &ContextMenuSource) -> Vec<MenuItem> {
    let mut out = vec![
        MenuItem::new("folder:bar", "Bookmarks Bar"),
        MenuItem::new("folder:other", "Other Bookmarks"),
    ];
    out.extend(
        s.folders
            .iter()
            .map(|(id, title)| MenuItem::new(format!("folder:{id}"), title)),
    );
    out.push(MenuItem::separator());
    out.push(MenuItem::new("folder:new", "New Folder…"));
    out
}

fn pin_items(s: &ContextMenuSource, tab: &MenuTab, f: &Facts) -> Vec<MenuItem> {
    let to_rows = format!("Move to {}", pinned_section_title(s, tab));
    let mut back_to_pin = Vec::new();
    let mut edit_pinned = Vec::new();
    if f.housed {
        back_to_pin.push(
            MenuItem::new("backToPin", "Reset Pinned Tab")
                .symbol("arrow.uturn.backward")
                .enabled(tab.away)
                .key(hint_when(f.active, "returnToPinnedUrl")),
        );
        edit_pinned.push(
            MenuItem::new("pinnedPage", "Edit Pinned Page").children(vec![
                MenuItem::new("replacePin", "Replace Pinned URL with Current").enabled(tab.away),
                MenuItem::separator(),
                MenuItem::new("editPin", "Edit Pinned URL…"),
            ]),
        );
    }
    let mut out = Vec::new();
    if f.member_pin {
        out.push(MenuItem::new("unpinMember", "Unpin").symbol("pin.slash"));
    } else {
        let row = f.section == Pin::Row;
        out.push(
            MenuItem::new("pin", toggle_pin_title(tab))
                .symbol(if tab.pin == Pin::None {
                    "pin"
                } else {
                    "pin.slash"
                })
                .key(hint_when(row && f.active, "togglePinnedRow")),
        );
    }
    out.extend(back_to_pin);
    if !f.member_pin {
        out.push(match f.section {
            Pin::None => {
                MenuItem::new("pinRow", to_rows).key(hint_when(f.active, "togglePinnedRow"))
            }
            Pin::Tile => MenuItem::new("pinRow", to_rows),
            Pin::Row => MenuItem::new("pinTile", "Move to Top Apps"),
        });
    }
    out.extend(edit_pinned);
    out
}

fn open_items(s: &ContextMenuSource, tab: &MenuTab, f: &Facts) -> Vec<MenuItem> {
    let mut out = Vec::new();
    if f.split {
        out.push(
            MenuItem::new("unsplit", "Remove from Split View").symbol("rectangle.split.2x1.slash"),
        );
    } else if f.section != Pin::Tile && s.settings.split_view {
        out.push(
            MenuItem::new("split", "Open as Split")
                .symbol("rectangle.split.2x1")
                .key(hint_when(f.active, "openSplitPane")),
        );
    }
    out.push(MenuItem::new("duplicate", "Duplicate").symbol("plus.square.on.square"));
    if f.housed {
        out.push(
            MenuItem::new("newWindow", "Open in New Window")
                .symbol("macwindow.badge.plus")
                .enabled(!tab.url.is_empty() && !f.incognito),
        );
    }
    if let Some(engine) = &tab.other_engine {
        out.push(MenuItem::new("engine", format!("Open in {engine}")));
    }
    out
}

fn organise_items(s: &ContextMenuSource, tab: &MenuTab, f: &Facts) -> Vec<MenuItem> {
    let mut out = Vec::new();
    if f.section == Pin::Tile {
        if tab.in_folder {
            out.push(
                MenuItem::new("leaveFolder", "Remove from Folder").symbol("folder.badge.minus"),
            );
        } else if s.settings.top_app_folders {
            out.push(MenuItem::new("newFolder", "New Folder…").symbol("folder.badge.plus"));
        }
    } else {
        if f.member_pin {
            // A member of a pinned group leaves it with Unpin, so it has no group rows.
        } else if f.group.is_some() {
            out.push(MenuItem::new("ungroupTab", "Remove from Group").symbol("folder.badge.minus"));
        } else {
            out.push(
                MenuItem::new("newGroup", "New Group with Tab")
                    .symbol("folder.badge.plus")
                    .key(hint_when(f.active, "newGroupWithTabs")),
            );
        }
        let groups = group_items(s, f.group.as_deref());
        if !groups.is_empty() {
            out.push(
                MenuItem::new("moveToGroup", "Move to Group")
                    .symbol("folder")
                    .children(groups),
            );
        }
    }
    out.push(
        MenuItem::new("moveToProfile", "Move to Profile")
            .symbol("person")
            .enabled(!f.incognito)
            .children(profile_items(s, |id| id == tab.profile)),
    );
    out.push(
        MenuItem::new("moveToWindow", "Move to Window")
            .symbol("macwindow")
            .enabled(!f.incognito)
            .children(window_items(s)),
    );
    out
}

fn bookmark_items(s: &ContextMenuSource, tab: &MenuTab, f: &Facts) -> Vec<MenuItem> {
    let saved = !tab.url.is_empty() && s.bookmarked.contains(&tab.url);
    let mut out = vec![
        MenuItem::new(
            "bookmark",
            if saved {
                "Edit Bookmark…"
            } else {
                "Add to Bookmarks…"
            },
        )
        .symbol(if saved { "bookmark.fill" } else { "bookmark" })
        .enabled(!tab.url.is_empty())
        .key(hint_when(f.active, "bookmarkPage")),
    ];
    if saved {
        out.push(MenuItem::new("unbookmark", "Remove Bookmark"));
    }
    out.push(
        MenuItem::new("bookmarkTo", "Add Bookmark to Folder")
            .enabled(!tab.url.is_empty())
            .children(bookmark_folder_items(s)),
    );
    out
}

/// `muteTitle`, `siteMuteTitle` and `muteSymbol` (`mute.ts:42-49`).
fn mute_items(tab: &MenuTab) -> Vec<MenuItem> {
    if tab.url.is_empty() {
        return Vec::new();
    }
    let symbol = |m: Mute| {
        if m == Mute::None {
            "speaker.slash"
        } else {
            "speaker.wave.2"
        }
    };
    let title = match tab.mute {
        Mute::Site => "Unmute Site",
        Mute::Tab => "Unmute Tab",
        Mute::None => "Mute Tab",
    };
    let mute = MenuItem::new("mute", title).symbol(symbol(tab.mute));
    if tab.mute == Mute::Site {
        return vec![mute];
    }
    with_alternate(
        mute,
        MenuItem::new("muteSite", "Mute Site").symbol(symbol(Mute::None)),
        None,
    )
}

fn unread_items(s: &ContextMenuSource, tab: &MenuTab) -> Vec<MenuItem> {
    if tab.url.is_empty() || tab.incognito || !tab.unread {
        return Vec::new();
    }
    if !s.settings.show_unread_counts {
        return vec![MenuItem::new("allUnread", "Show Unread Counts").symbol("app.badge")];
    }
    // `unreadSiteTitle(false)` (`unreadSites.ts:31`): the fixture's sites all show their count.
    vec![MenuItem::new("siteUnread", "Hide Unread Count").symbol("app.badge")]
}

fn close_items(tab: &MenuTab, f: &Facts) -> Vec<MenuItem> {
    let sleep: Vec<MenuItem> = if tab.can_sleep {
        vec![MenuItem::new("sleep", "Sleep Tab").symbol("moon.zzz")]
    } else {
        Vec::new()
    };
    if f.housed {
        return if f.section == Pin::Tile {
            vec![MenuItem::new("unloadTopApp", "Unload").symbol("moon.zzz")]
        } else {
            sleep
        };
    }
    let mut out = sleep;
    out.push(
        MenuItem::new("close", "Close")
            .symbol("xmark")
            .key(hint_when(f.active, "closeTab")),
    );
    if f.split {
        out.push(MenuItem::new("closeSplit", "Close Split View"));
    }
    out.push(MenuItem::new("closeOthers", "Close Other Tabs").enabled(!f.others.is_empty()));
    out.extend(with_alternate(
        MenuItem::new(
            "closeBelow",
            if f.across {
                "Close Tabs to the Right"
            } else {
                "Close Tabs Below"
            },
        )
        .enabled(!f.below.is_empty()),
        MenuItem::new(
            "closeAbove",
            if f.across {
                "Close Tabs to the Left"
            } else {
                "Close Tabs Above"
            },
        )
        .enabled(!f.above.is_empty()),
        None,
    ));
    out
}

/// `tabMenuItems` (`tabMenu.ts:167-195`).
pub fn tab_menu_items(s: &ContextMenuSource, id: &str) -> Vec<MenuItem> {
    let Some(tab) = s.tab(id) else {
        return Vec::new();
    };
    let f = facts(s, tab);
    let has_url = !tab.url.is_empty();
    let mut edit = vec![MenuItem::new("rename", "Rename…").symbol("pencil")];
    if tab.custom_title {
        edit.push(MenuItem::new("resetName", "Reset Name"));
    }
    edit.push(MenuItem::new("icon", "Change Icon…").symbol("photo"));
    if tab.custom_icon {
        edit.push(MenuItem::new("resetIcon", "Reset Icon"));
    }
    edit.extend(mute_items(tab));
    if tab.pip {
        edit.push(MenuItem::new("exitPip", "Exit Picture in Picture").symbol("pip.exit"));
    }
    edit.extend(unread_items(s, tab));
    let plugins = if f.incognito {
        Vec::new()
    } else {
        vec![MenuItem::new(PLUGIN.0, PLUGIN.1).symbol("puzzlepiece")]
    };
    sections(vec![
        pin_items(s, tab, &f),
        open_items(s, tab, &f),
        organise_items(s, tab, &f),
        if s.settings.bookmarks_shown {
            bookmark_items(s, tab, &f)
        } else {
            Vec::new()
        },
        with_alternate(
            MenuItem::new("copy", "Copy Link")
                .symbol("link")
                .enabled(has_url),
            MenuItem::new("copyMd", "Copy Link as Markdown")
                .symbol("link")
                .enabled(has_url),
            f.active.then_some(("copyUrl", "copyUrlAsMarkdown")),
        ),
        edit,
        plugins,
        close_items(tab, &f),
    ])
}

/// `multiTabMenuItems` (`multiTabMenu.ts:15-48`).
pub fn multi_tab_menu_items(s: &ContextMenuSource, ids: &[String]) -> Vec<MenuItem> {
    let tabs: Vec<&MenuTab> = ids.iter().filter_map(|id| s.tab(id)).collect();
    let Some(first) = tabs.first() else {
        return Vec::new();
    };
    let n = tabs.len();
    let all_pinned = tabs.iter().all(|t| t.pin != Pin::None);
    let all_tiles = tabs.iter().all(|t| t.pin == Pin::Tile);
    let incognito = tabs.iter().any(|t| t.incognito);
    let others = s.tabs.iter().any(|t| !ids.contains(&t.id) && !t.housed);
    let mut pin = vec![
        MenuItem::new(
            "pin",
            if all_pinned {
                format!("Unpin {n} Tabs")
            } else {
                format!("Move {n} Tabs to Top Apps")
            },
        )
        .symbol(if all_pinned { "pin.slash" } else { "pin" }),
    ];
    if !tabs.iter().all(|t| t.pin == Pin::Row) {
        pin.push(MenuItem::new(
            "pinRows",
            format!("Move {n} Tabs to {}", pinned_section_title(s, first)),
        ));
    }
    let mut organise = vec![
        MenuItem::new("newGroup", format!("New Group with {n} Tabs"))
            .symbol("folder.badge.plus")
            .enabled(!all_tiles)
            .key(hint_when(!all_tiles, "newGroupWithTabs")),
    ];
    if tabs.iter().any(|t| t.group.is_some()) {
        organise.push(MenuItem::new("ungroup", "Remove from Group").symbol("folder.badge.minus"));
    }
    let groups = group_items(s, None);
    if !groups.is_empty() {
        organise.push(
            MenuItem::new("moveToGroup", "Move to Group")
                .symbol("folder")
                .children(groups),
        );
    }
    organise.push(
        MenuItem::new("moveToProfile", format!("Move {n} Tabs to Profile"))
            .symbol("person")
            .enabled(!incognito)
            .children(profile_items(s, |id| tabs.iter().all(|t| t.profile == id))),
    );
    organise.push(
        MenuItem::new("moveToWindow", "Move to Window")
            .symbol("macwindow")
            .enabled(!incognito)
            .children(window_items(s)),
    );
    let bookmarks = if s.settings.bookmarks_shown {
        vec![
            MenuItem::new("bar", format!("Add {n} Tabs to Bookmarks Bar")).symbol("bookmark"),
            MenuItem::new("bookmarkTo", format!("Add {n} Tabs to Bookmarks Folder"))
                .children(bookmark_folder_items(s)),
        ]
    } else {
        Vec::new()
    };
    sections(vec![
        pin,
        vec![
            MenuItem::new("duplicate", format!("Duplicate {n} Tabs"))
                .symbol("plus.square.on.square"),
        ],
        organise,
        bookmarks,
        with_alternate(
            MenuItem::new("copy", format!("Copy {n} Links")).symbol("link"),
            MenuItem::new("copyMd", format!("Copy {n} Links as Markdown")).symbol("link"),
            None,
        ),
        vec![
            MenuItem::new("close", format!("Close {n} Tabs")).symbol("xmark"),
            MenuItem::new("closeOthers", "Close Other Tabs").enabled(others),
        ],
    ])
}

/// The id of a group colour row (`color:<name>`; `color:none` has no colour and `color:neutral` the neutral one).
fn color_id(color: Option<GroupColor>) -> String {
    match color {
        None => "color:neutral".into(),
        Some(c) => format!("color:{}", format!("{c:?}").to_lowercase()),
    }
}

const COLORS: [GroupColor; 9] = [
    GroupColor::Grey,
    GroupColor::Blue,
    GroupColor::Red,
    GroupColor::Yellow,
    GroupColor::Green,
    GroupColor::Pink,
    GroupColor::Purple,
    GroupColor::Cyan,
    GroupColor::Orange,
];

/// `groupColorItems` (`groupMenu.ts:20-30`): None, Neutral, Match Site Color, then the nine colours, with light and
/// dark swatches.
pub fn group_color_items(
    current: Option<GroupColor>,
    site: Option<GroupColor>,
    match_site: bool,
) -> Vec<MenuItem> {
    let clear = rune::Color::TRANSPARENT;
    let neutral = (
        rune::Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.3,
        },
        rune::Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.3,
        },
    );
    let mut out = vec![
        MenuItem::new("color:none", "None")
            .swatch(clear, clear)
            .checked(current == Some(GroupColor::None)),
        MenuItem::new("color:neutral", "Neutral")
            .swatch(neutral.0, neutral.1)
            .checked(current.is_none()),
    ];
    if match_site {
        let mut item = MenuItem::new(format!("{}:site", color_id(site)), "Match Site Color")
            .enabled(site.is_some());
        if let Some(tint) = group_tint(site) {
            item = item.swatch(tint, tint);
        }
        out.push(item);
    }
    out.push(MenuItem::separator());
    for c in COLORS {
        let tint = group_tint(Some(c)).unwrap_or(clear);
        out.push(
            MenuItem::new(color_id(Some(c)), format!("{c:?}"))
                .swatch(tint, tint)
                .checked(current == Some(c)),
        );
    }
    out
}

/// `groupMenuItems` (`groupMenu.ts:42-77`).
pub fn group_menu_items(s: &ContextMenuSource, id: &str) -> Vec<MenuItem> {
    let Some(g) = s.group(id) else {
        return Vec::new();
    };
    let shown = s.tab(&s.active).and_then(|t| t.group.as_deref()) == Some(id);
    let pin = if g.nested {
        Vec::new()
    } else {
        vec![
            MenuItem::new("pin", if g.pinned { "Unpin Group" } else { "Pin Group" })
                .symbol(if g.pinned { "pin.slash" } else { "pin" }),
        ]
    };
    let mut moves = vec![
        MenuItem::new("moveToProfile", "Move to Profile")
            .symbol("person")
            .children(profile_items(s, |p| p == s.profile)),
    ];
    if !g.pinned {
        moves.push(
            MenuItem::new("moveToWindow", "Move to Window")
                .symbol("macwindow")
                .children(window_items(s)),
        );
    }
    let mut last = vec![MenuItem::new("ungroup", "Ungroup").symbol("folder.badge.minus")];
    if s.settings.bookmarks_shown {
        last.push(MenuItem::new("bookmarkBar", "Move to Bookmarks Bar").symbol("bookmark"));
    }
    last.extend([
        MenuItem::new("sleep", "Sleep Tabs")
            .symbol("moon.zzz")
            .enabled(g.tabs.iter().any(|t| s.tab(t).is_some_and(|t| t.can_sleep))),
        MenuItem::new("close", "Close Group")
            .symbol("xmark")
            .key(hint_when(shown, "closeTabGroup")),
        MenuItem::new("delete", "Delete Group").symbol("trash"),
    ]);
    sections(vec![
        pin,
        vec![
            MenuItem::new("newTab", "New Tab in Group")
                .symbol("plus.app")
                .key(hint_when(shown, "newTabInGroup")),
            MenuItem::new("nest", "New Nested Group"),
            MenuItem::new("duplicate", "Duplicate Group").symbol("plus.square.on.square"),
        ],
        moves,
        vec![
            MenuItem::new("rename", "Rename…").symbol("pencil"),
            MenuItem::new(
                "icon",
                if g.own_icon {
                    "Change Icon…"
                } else {
                    "Add Icon…"
                },
            )
            .symbol("photo"),
            MenuItem::new("color", "Color")
                .symbol("paintpalette")
                .children(group_color_items(g.color, g.site_color, true)),
        ],
        with_alternate(
            MenuItem::new("copy", "Copy All Links").symbol("link"),
            MenuItem::new("copyMd", "Copy All Links as Markdown").symbol("link"),
            None,
        ),
        vec![MenuItem::new(PLUGIN.0, PLUGIN.1).symbol("puzzlepiece")],
        last,
    ])
}

/// The title of a tab, for what a pick says.
fn title_of(s: &ContextMenuSource, id: &str) -> String {
    s.tab(id).map_or_else(|| id.to_owned(), |t| t.title.clone())
}

/// `runTabChoice` (`tabMenu.ts:224-271`) on the fixture.
pub fn run_tab(s: &mut ContextMenuSource, id: &str, choice: &str) -> String {
    let title = title_of(s, id);
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else {
        return String::new();
    };
    set_tab_field(&mut s.tabs[i], choice);
    if let Some(group) = choice.strip_prefix("group:") {
        s.tabs[i].group = Some(group.to_owned());
    }
    if choice == "unbookmark" {
        let url = s.tabs[i].url.clone();
        s.bookmarked.retain(|u| *u != url);
    }
    format!("Tab menu: {choice} on “{title}”")
}

/// The choices of `runTabChoice` that change one field of the tab.
fn set_tab_field(tab: &mut MenuTab, choice: &str) {
    match choice {
        "pin" if tab.pin == Pin::None => tab.pin = Pin::Tile,
        "pin" => tab.pin = Pin::None,
        "pinRow" => tab.pin = Pin::Row,
        "pinTile" => tab.pin = Pin::Tile,
        "unpinMember" => tab.housed = false,
        "mute" if tab.mute == Mute::None => tab.mute = Mute::Tab,
        "mute" => tab.mute = Mute::None,
        "muteSite" => tab.mute = Mute::Site,
        "resetName" => tab.custom_title = false,
        "resetIcon" => tab.custom_icon = false,
        "exitPip" => tab.pip = false,
        "unsplit" => tab.split = false,
        "ungroupTab" => tab.group = None,
        _ => {}
    }
}

/// `openMultiMenu` (`multiTabMenu.ts:50-67`) on the fixture. Every pick but a copy clears the selection.
pub fn run_tabs(s: &mut ContextMenuSource, ids: &[String], choice: &str) -> String {
    if choice != "copy" && choice != "copyMd" {
        s.selection.clear();
    }
    format!("Tabs menu: {choice} on {} tabs", ids.len())
}

/// `runGroupChoice` (`groupMenu.ts:86-117`) on the fixture.
pub fn run_group(s: &mut ContextMenuSource, id: &str, choice: &str) -> String {
    let Some(g) = s.groups.iter_mut().find(|g| g.id == id) else {
        return String::new();
    };
    if choice == "pin" {
        g.pinned = !g.pinned;
    }
    if let Some(color) = choice.strip_prefix("color:") {
        let color = color.trim_end_matches(":site");
        g.color = if color == "neutral" {
            None
        } else {
            COLORS
                .into_iter()
                .chain([GroupColor::None])
                .find(|c| format!("{c:?}").to_lowercase() == color)
        };
    }
    format!("Group menu: {choice} on “{}”", g.name)
}

#[cfg(test)]
mod tests {
    use super::super::source::context_menus_fixture;
    use super::*;

    fn ids(items: &[MenuItem]) -> Vec<&str> {
        items
            .iter()
            .filter(|i| !i.separator)
            .map(|i| i.id.as_str())
            .collect()
    }

    #[test]
    fn a_top_app_has_unpin_reset_and_unload_but_no_close_rows() {
        let s = context_menus_fixture();
        let items = tab_menu_items(&s, "mail");
        let ids = ids(&items);
        assert_eq!(items[0].title, "Unpin from Top Apps");
        assert!(
            ids.contains(&"backToPin")
                && ids.contains(&"pinnedPage")
                && ids.contains(&"unloadTopApp")
        );
        assert!(!ids.contains(&"close") && !ids.contains(&"split"));
        assert!(
            !items.iter().find(|i| i.id == "backToPin").unwrap().enabled,
            "the tile is on its pinned URL"
        );
    }

    #[test]
    fn the_active_tab_shows_keys_and_close_labels_follow_the_layout() {
        let mut s = context_menus_fixture();
        let items = tab_menu_items(&s, "news");
        let close = items.iter().find(|i| i.id == "close").unwrap();
        assert_eq!(close.key.as_deref(), Some("⌘W"));
        assert!(items.iter().any(|i| i.title == "Close Tabs Below"));
        assert!(
            items
                .iter()
                .any(|i| i.id == "engine" && i.title == "Open in WebKit")
        );
        assert!(items.iter().any(|i| i.id == "resetName"));
        s.settings.tabs_in_sidebar = false;
        let items = tab_menu_items(&s, "news");
        assert!(items.iter().any(|i| i.title == "Close Tabs to the Right"));
        assert!(
            items
                .iter()
                .any(|i| i.title == "Close Tabs to the Left" && i.alternate)
        );
        // Another tab shows no keys.
        assert!(tab_menu_items(&s, "shop").iter().all(|i| i.key.is_none()));
    }

    #[test]
    fn incognito_tabs_cannot_move_and_lose_plugins() {
        let mut s = context_menus_fixture();
        s.tabs[5].incognito = true;
        let items = tab_menu_items(&s, "shop");
        assert!(
            !items
                .iter()
                .find(|i| i.id == "moveToProfile")
                .unwrap()
                .enabled
        );
        assert!(!items.iter().any(|i| i.id == PLUGIN.0));
    }

    #[test]
    fn the_selection_and_group_menus_count_and_check() {
        let s = context_menus_fixture();
        let items = multi_tab_menu_items(&s, &s.selection.clone());
        assert_eq!(items[0].title, "Move 2 Tabs to Top Apps");
        assert!(
            items
                .iter()
                .any(|i| i.title == "Copy 2 Links as Markdown" && i.alternate)
        );
        let group = group_menu_items(&s, "trip");
        let color = group.iter().find(|i| i.id == "color").unwrap();
        let colors = color.children.as_ref().unwrap();
        assert!(colors.iter().any(|i| i.id == "color:blue" && i.checked));
        assert!(
            colors
                .iter()
                .any(|i| i.title == "Match Site Color" && i.enabled && i.swatch.is_some())
        );
        // A pinned group has no Move to Window and lists under the Pinned header.
        let work = group_menu_items(&s, "work");
        assert!(!work.iter().any(|i| i.id == "moveToWindow"));
        let tab = tab_menu_items(&s, "shop");
        let groups = tab
            .iter()
            .find(|i| i.id == "moveToGroup")
            .unwrap()
            .children
            .clone()
            .unwrap();
        assert_eq!(groups[0].title, "Pinned");
    }

    #[test]
    fn a_color_pick_changes_the_group() {
        let mut s = context_menus_fixture();
        run_group(&mut s, "trip", "color:red:site");
        assert_eq!(s.group("trip").unwrap().color, Some(GroupColor::Red));
        run_group(&mut s, "trip", "color:neutral");
        assert_eq!(s.group("trip").unwrap().color, None);
    }
}
