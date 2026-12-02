// Ported from ardia packages/shell/ios/ContextMenuArea.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The context menu as Rune draws it: the area that opens a menu on a secondary press (`ContextMenuArea`), and
//! the open cascade with its rows, swatches, checkmarks, key hints and submenus (`MenusModule.swift:116-156`).
//!
//! Changes from Ardia:
//! - `NSMenu` draws, places and drives the menu; here Rune draws it over the window, [`super::geometry`] places
//!   it and [`super::keyboard`] maps the keys.
//! - Rune sends a secondary press only to the nearest element that takes it, so an area takes the presses of the
//!   rows inside it that open no menu of their own; with [`captured`] it takes them from rows that do.
//! - Control-click is a secondary press in Rune; the middle button is left to `on_middle_press`.

use rune::{El, KeyEvent, PointerPress, ScrollSpec, Tx, col, el, row, text};

use super::geometry::{PAD, ROW, menu_size, place_child, place_root, row_tops};
use super::keyboard::{nav_of, step};
use super::source::{
    ContextMenuSource, MenuAction, MenuBookmark, MenuItem, MenuKind, Nav, OpenMenu, Pin,
    items_by_id, level_items, read, shown, submenu, tab as host_tab, update_by_id, write,
};
use crate::host::{Host, StripAction, StripTab, TabAction};
use crate::ui::floating::{MenuRow, menu_separator, popover_surface};
use crate::ui::primitives::{Swatch, symbol};
use crate::ui::theme::look::{TypeSize, text_style};
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::{Theme, WeightName};

/// The key of the open menu's layer; it takes the keys while the menu shows.
pub const MENU_KEY: &str = "context-menu";

/// `ContextMenuArea`: a secondary press or Control-click on `body` opens the menu of `kind` at the pointer.
pub fn context_area<S: Host>(body: El, kind: MenuKind) -> El {
    body.on_secondary_press(move |s: &mut S, p: PointerPress, _: &mut Tx| {
        open::<S>(s, kind.clone(), p);
    })
}

/// The area of a tab of the host window (`TabPressArea.tsx:60-63` `openTabMenu`).
pub fn tab_area<S: Host>(body: El, key: String) -> El {
    body.on_secondary_press(move |s: &mut S, p: PointerPress, _: &mut Tx| {
        open_tab_menu::<S>(s, &key, p);
    })
}

/// `openTabMenu`: copy the host's tabs into the menu data, so the tab menu reads the live tab and its pin, then open
/// the menu of tab `key` at the press.
pub fn open_tab_menu<S: Host>(s: &mut S, key: &str, p: PointerPress) {
    let tabs = s.tabs();
    write(|m| sync_host_tabs(m, &tabs));
    open::<S>(s, MenuKind::Tab(key.to_owned()), p);
}

fn open<S: Host>(s: &mut S, kind: MenuKind, p: PointerPress) {
    let opened = write(|m| {
        m.apply(MenuAction::Open {
            kind,
            at: [p.x, p.y],
        });
        m.open.is_some()
    });
    if opened {
        s.context_menu(true);
    }
}

/// Put the host's tabs in the menu data, in place of earlier rows with the same keys. A pinned strip tab is a pinned
/// row (`pin.as == "row"`), so its toggle reads "Unpin". The active tab is the menu's active tab.
fn sync_host_tabs(m: &mut ContextMenuSource, tabs: &[StripTab]) {
    m.tabs.retain(|t| tabs.iter().all(|h| h.key != t.id));
    for h in tabs {
        let mut tab = host_tab(&h.key, &h.title, &h.url);
        if h.pinned {
            tab.pin = Pin::Row;
        }
        tab.group = h.group.as_ref().map(|g| g.id.clone());
        tab.split = h.split.is_some();
        if h.active {
            m.active.clone_from(&h.key);
        }
        m.tabs.push(tab);
    }
}

/// `ContextMenuArea(capturesDescendants:)`: the kind a child area opens. A parent that captures its descendants
/// passes its own kind, and the child's press opens the parent's menu.
pub fn captured(own: MenuKind, parent: Option<&MenuKind>) -> MenuKind {
    parent.cloned().unwrap_or(own)
}

/// Run a menu action and route a choice that closes the menu to the window.
fn apply<S: Host>(state: &mut S, action: MenuAction) {
    let (chosen, closed) = write(|m| (m.apply(action), m.open.is_none()));
    if let Some((kind, id)) = chosen {
        route(state, &kind, &id);
    }
    if closed {
        state.context_menu(false);
    }
}

/// The choices the window itself runs: page navigation, and the rows that open a tab.
fn route<S: Host>(state: &mut S, kind: &MenuKind, id: &str) {
    match (kind, id) {
        (MenuKind::Page(_), "back") => state.tab(TabAction::Back),
        (MenuKind::Page(_), "forward") => state.tab(TabAction::Forward),
        (MenuKind::Page(_), "reload") => state.tab(TabAction::Reload),
        (MenuKind::Page(hit), "tab") => {
            if let Some(link) = &hit.link {
                state.tab(TabAction::NewTab);
                state.tab(TabAction::Go(link.clone()));
            }
        }
        (MenuKind::Sidebar, "newTab") => state.tab(TabAction::NewTab),
        // `tabMenu.ts:277` `togglePin`: the host strip has one pinned group, so each pin row toggles its pin.
        (MenuKind::Tab(key), "pin" | "pinRow" | "pinTile" | "unpinMember") => {
            state.strip(StripAction::TogglePin(key.clone()));
        }
        (MenuKind::Tab(key), "newGroup") => state.strip(StripAction::NewGroup(key.clone())),
        (MenuKind::Tab(key), "ungroupTab") => state.strip(StripAction::Ungroup(key.clone())),
        (MenuKind::Tab(key), "split") => state.strip(StripAction::Split(key.clone())),
        (MenuKind::Tab(key), "unsplit") => state.strip(StripAction::Unsplit(key.clone())),
        _ => {}
    }
}

/// The open cascade over the room at `room` (`[x, y, width, height]` in window points), or `None` when no menu is
/// open. A press outside the menus, or Escape at the root, closes it without a choice.
pub fn popup<S: Host>(room: [f32; 4]) -> Option<El> {
    let open = read(|m| m.open.clone())?;
    let at = [open.at[0] - room[0], open.at[1] - room[1]];
    let room = [room[2], room[3]];
    let theme = use_theme();
    let mut panels = Vec::new();
    let mut parent: Option<[f32; 4]> = None;
    for level in 0..=open.path.len() {
        let items = level_items(&open.items, &open.path[..level]);
        let size = menu_size(&items, open.alt);
        let rect = match parent {
            None => place_root(at, size, room),
            Some(p) => {
                let above = level_items(&open.items, &open.path[..level - 1]);
                let top = row_tops(&above, open.alt)
                    .into_iter()
                    .find(|(i, _)| *i == open.path[level - 1])
                    .map_or(PAD, |(_, t)| t);
                place_child(p, top, size, room)
            }
        };
        panels.push(panel::<S>(&theme, &open, level, &items, rect));
        parent = Some(rect);
    }
    let scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_background_press(|s: &mut S| apply(s, MenuAction::Cancel))
        .on_secondary_press(|s: &mut S, _: PointerPress, _: &mut Tx| apply(s, MenuAction::Cancel));
    Some(
        el().key(MENU_KEY)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .focusable(true)
            .autofocus()
            .on_key(|s: &mut S, e: &KeyEvent, _: &mut Tx| {
                write(|m| m.apply(MenuAction::Modifiers { alt: e.mods.alt }));
                let Some(nav) = nav_of(e) else { return false };
                apply(s, MenuAction::Key(nav));
                true
            })
            .child(scrim)
            .children(panels),
    )
}

/// One menu of the cascade at `rect`: its shown rows, scrolling when the room cuts it.
fn panel<S: Host>(
    theme: &Theme,
    open: &OpenMenu,
    level: usize,
    items: &[MenuItem],
    rect: [f32; 4],
) -> El {
    // `NSMenu` keeps titles in one column: when any row has an image, a row without one gets an empty slot.
    let slot = items
        .iter()
        .any(|i| i.checked || i.swatch.is_some() || i.symbol.is_some());
    let rows = shown(items, open.alt).into_iter().map(|i| {
        let item = &items[i];
        if item.separator {
            return menu_separator();
        }
        let lit = open.highlight.get(level).copied().flatten() == Some(i)
            || open.path.get(level) == Some(&i);
        menu_row::<S>(theme, item, level, i, lit, slot)
    });
    // The surface fits its content, so the rows are sized to the placed rectangle.
    let body = col()
        .w(rect[2])
        .h(rect[3])
        .py(PAD)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .children(rows);
    el().key(format!("{MENU_KEY}-{level}"))
        .absolute(rect[0], rect[1])
        .w(rect[2])
        .h(rect[3])
        .child(popover_surface(false, || body))
}

/// A row: checkmark or swatch or icon, title, key hint or submenu chevron. The keyboard highlight fills it; the
/// pointer draws the row's own hover fill, so the two stay apart.
fn menu_row<S: Host>(
    theme: &Theme,
    item: &MenuItem,
    level: usize,
    index: usize,
    lit: bool,
    slot: bool,
) -> El {
    let mut row_el = MenuRow::new(item.title.clone())
        .min_height(ROW)
        .disabled(!item.enabled)
        .selected(lit);
    if item.checked {
        row_el = row_el.leading(symbol(
            "checkmark",
            12.0,
            WeightName::Semibold,
            theme.text_primary,
        ));
    } else if let Some((light, dark)) = item.swatch {
        row_el = row_el.leading(
            Swatch::new(false, theme.accent)
                .fill(if theme.dark { dark } else { light })
                .size(12.0)
                .build(),
        );
    } else if let Some(name) = &item.symbol {
        row_el = row_el.icon(name.clone());
    } else if slot {
        row_el = row_el.leading(el());
    }
    let hint = if submenu(item).is_some() {
        Some(symbol(
            "chevron.right",
            10.0,
            WeightName::Semibold,
            theme.text_secondary,
        ))
    } else {
        item.key.clone().map(|k| {
            text(k)
                .font(text_style(TypeSize::Small))
                .color(theme.text_secondary)
        })
    };
    if let Some(hint) = hint {
        row_el = row_el.accessory(row().child(hint));
    }
    row_el
        .action(move |body| {
            body.on_hover_change(move |s: &mut S, inside: bool, tx: &mut Tx| {
                if inside {
                    write(|m| m.apply(MenuAction::Modifiers { alt: tx.mods().alt }));
                    apply(s, MenuAction::Hover { level, index });
                }
            })
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                apply(
                    s,
                    MenuAction::Pick {
                        level,
                        index,
                        alt: tx.mods().alt,
                    },
                );
            })
        })
        .build()
}

/// The cascade and the choices, above the menu files so that [`super::source`] imports none of them.
impl ContextMenuSource {
    /// The rows of a menu, from the current data.
    pub fn items_for(&self, kind: &MenuKind) -> Vec<MenuItem> {
        match kind {
            MenuKind::Page(hit) => {
                super::page::page_menu_items(hit, self.can_go_back, self.can_go_forward)
            }
            MenuKind::Tab(id) => super::tabs::tab_menu_items(self, id),
            MenuKind::Tabs(ids) => super::tabs::multi_tab_menu_items(self, ids),
            MenuKind::Group(id) => super::tabs::group_menu_items(self, id),
            MenuKind::Sidebar => super::sidebar::sidebar_menu_items(self),
            MenuKind::LiveFolder => super::sidebar::live_folder_menu_items(&self.live),
            MenuKind::BarBackground => {
                super::bookmarks::bar_menu_items(None, self.settings.bar_shown)
            }
            MenuKind::BarNode(id) => super::bookmarks::bar_menu_items(
                self.bar.iter().find(|b| &b.id == id),
                self.settings.bar_shown,
            ),
            MenuKind::ImportButton => super::bookmarks::import_button_menu_items(),
            MenuKind::Organize => super::bookmarks::organize_menu_items(),
            MenuKind::BookmarkRows { ids, show_path } => {
                let nodes: Vec<&MenuBookmark> = ids
                    .iter()
                    .filter_map(|id| self.rows.iter().find(|r| &r.id == id))
                    .collect();
                super::bookmarks::bookmark_row_menu_items(&nodes, *show_path)
            }
            MenuKind::Download(id) => self
                .downloads
                .iter()
                .find(|d| &d.id == id)
                .map_or_else(Vec::new, super::downloads::download_menu_items),
            MenuKind::History(rows) => super::history::history_row_menu_items(rows.len()),
        }
    }

    /// Run `action`. Returns the chosen row's id and the menu's target when a pick closes the menu, so the caller
    /// can route it to the window.
    pub fn apply(&mut self, action: MenuAction) -> Option<(MenuKind, String)> {
        match action {
            MenuAction::Open { kind, at } => {
                self.open_menu(kind, at);
                None
            }
            MenuAction::Hover { level, index } => {
                self.hover(level, index);
                None
            }
            MenuAction::Modifiers { alt } => {
                self.set_alt(alt);
                None
            }
            MenuAction::Key(nav) => self.key(nav),
            MenuAction::Pick { level, index, alt } => {
                self.set_alt(alt);
                let index = self.alternate_of(level, index, alt);
                self.pick(level, index)
            }
            MenuAction::Cancel => {
                if self.open.take().is_some() {
                    self.last = "Dismissed: nothing chosen".into();
                }
                None
            }
            MenuAction::Confirm(yes) => {
                if let Some(rows) = self.confirm.take() {
                    self.last = if yes {
                        super::history::remove(self, &rows)
                    } else {
                        "Kept the pages in History".into()
                    };
                }
                None
            }
        }
    }

    fn open_menu(&mut self, kind: MenuKind, at: [f32; 2]) {
        // `openTabMenu`: a tab in a selection of two or more opens the menu of the selection; any other tab
        // clears the selection.
        let kind = match kind {
            MenuKind::Tab(id) if self.selection.len() > 1 && self.selection.contains(&id) => {
                MenuKind::Tabs(self.selection.clone())
            }
            MenuKind::Tab(id) => {
                self.selection.clear();
                MenuKind::Tab(id)
            }
            other => other,
        };
        let items = self.items_for(&kind);
        if items.is_empty() {
            return;
        }
        self.open = Some(OpenMenu {
            kind,
            items,
            at,
            path: Vec::new(),
            highlight: vec![None],
            alt: false,
        });
    }

    /// The pointer on a row closes the submenus deeper than its menu, and a parent row opens its own. Hover draws
    /// its own fill and leaves the keyboard highlight, except on the parent of the submenu it opens.
    fn hover(&mut self, level: usize, index: usize) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if level > open.path.len() || open.path.get(level) == Some(&index) {
            return;
        }
        let items = level_items(&open.items, &open.path[..level]);
        let Some(item) = items.get(index) else { return };
        open.path.truncate(level);
        open.highlight.truncate(level + 1);
        if item.selectable() && item.is_parent() {
            open.highlight[level] = Some(index);
            open.path.push(index);
            open.highlight.push(None);
        }
    }

    fn set_alt(&mut self, alt: bool) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if open.alt == alt {
            return;
        }
        open.alt = alt;
        // A highlighted row stays highlighted as its alternate, and back.
        for level in 0..open.highlight.len() {
            let items = level_items(&open.items, &open.path[..level]);
            if let Some(i) = open.highlight[level] {
                open.highlight[level] =
                    Some(if alt && items.get(i + 1).is_some_and(|n| n.alternate) {
                        i + 1
                    } else if !alt && items[i].alternate {
                        i - 1
                    } else {
                        i
                    });
            }
        }
    }

    /// The row a press at `index` picks: its alternate while Option is held.
    fn alternate_of(&self, level: usize, index: usize, alt: bool) -> usize {
        let Some(open) = &self.open else { return index };
        let items = level_items(&open.items, &open.path[..level.min(open.path.len())]);
        if alt && items.get(index + 1).is_some_and(|n| n.alternate) {
            index + 1
        } else {
            index
        }
    }

    fn key(&mut self, nav: Nav) -> Option<(MenuKind, String)> {
        let open = self.open.as_mut()?;
        let level = open.path.len();
        let items = level_items(&open.items, &open.path);
        let visible = shown(&items, open.alt);
        let current = open.highlight[level];
        match nav {
            Nav::Up | Nav::Down | Nav::First | Nav::Last => {
                open.highlight[level] = step(&items, &visible, current, nav);
                None
            }
            Nav::Enter => {
                let i = current?;
                let item = &items[i];
                if item.selectable() && item.is_parent() {
                    let sub = submenu(item).unwrap_or_default();
                    let first = step(&sub, &shown(&sub, open.alt), None, Nav::First);
                    open.path.push(i);
                    open.highlight.push(first);
                }
                None
            }
            Nav::Leave => {
                if level > 0 {
                    open.path.pop();
                    open.highlight.pop();
                }
                None
            }
            Nav::Escape => {
                if level > 0 {
                    open.path.pop();
                    open.highlight.pop();
                    None
                } else {
                    self.apply(MenuAction::Cancel)
                }
            }
            Nav::Choose => {
                let i = current?;
                if items[i].is_parent() {
                    return self.key(Nav::Enter);
                }
                self.pick(level, i)
            }
        }
    }

    /// `MenuChoice.choose`: a parent row opens its submenu; a keep-open row runs in place and the menu refreshes
    /// by id; any other row closes the menu and returns its id.
    fn pick(&mut self, level: usize, index: usize) -> Option<(MenuKind, String)> {
        let open = self.open.as_ref()?;
        if level > open.path.len() {
            return None;
        }
        let items = level_items(&open.items, &open.path[..level]);
        let item = items.get(index)?.clone();
        if !item.selectable() || (item.alternate && !open.alt) {
            return None;
        }
        if item.is_parent() {
            let open = self.open.as_mut()?;
            open.path.truncate(level);
            open.highlight.truncate(level + 1);
            open.highlight[level] = Some(index);
            open.path.push(index);
            open.highlight.push(None);
            return None;
        }
        let kind = open.kind.clone();
        if item.keep_open {
            self.last = self.run(&kind, &item.id);
            let fresh = items_by_id(&self.items_for(&kind));
            if let Some(open) = self.open.as_mut() {
                update_by_id(&mut open.items, &fresh);
            }
            return None;
        }
        self.open = None;
        self.last = self.run(&kind, &item.id);
        Some((kind, item.id))
    }

    /// Run a choice on the fixture. Returns what it did.
    pub fn run(&mut self, kind: &MenuKind, id: &str) -> String {
        match kind {
            MenuKind::Page(hit) => super::page::run(hit, id),
            MenuKind::Tab(tab) => super::tabs::run_tab(self, tab, id),
            MenuKind::Tabs(ids) => super::tabs::run_tabs(self, ids, id),
            MenuKind::Group(group) => super::tabs::run_group(self, group, id),
            MenuKind::Sidebar => super::sidebar::run(self, id),
            MenuKind::LiveFolder => super::sidebar::run_live(&mut self.live, id),
            MenuKind::BarBackground
            | MenuKind::BarNode(_)
            | MenuKind::ImportButton
            | MenuKind::Organize
            | MenuKind::BookmarkRows { .. } => super::bookmarks::run(self, kind, id),
            MenuKind::Download(download) => super::downloads::run(self, download, id),
            MenuKind::History(rows) => super::history::run(self, rows, id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menus::source::context_menus_fixture;

    fn host(key: &str, pinned: bool) -> StripTab {
        StripTab {
            key: key.into(),
            title: key.into(),
            url: "https://example.com/".into(),
            active: key == "launch",
            pinned,
            ..StripTab::default()
        }
    }

    fn pin_title(m: &ContextMenuSource, key: &str) -> String {
        m.items_for(&MenuKind::Tab(key.into()))
            .into_iter()
            .find(|i| i.id == "pin")
            .map(|i| i.title)
            .unwrap_or_default()
    }

    #[test]
    fn host_tabs_replace_their_rows_and_carry_the_pin() {
        let mut m = context_menus_fixture();
        let fixture = m.tabs.len();
        sync_host_tabs(&mut m, &[host("launch", false), host("tab:2", true)]);
        assert_eq!(pin_title(&m, "tab:2"), "Unpin");
        assert_eq!(pin_title(&m, "launch"), "Move to Top Apps");
        assert_eq!(m.active, "launch");
        // A second read after the pin changed replaces the rows instead of adding them.
        sync_host_tabs(&mut m, &[host("launch", true), host("tab:2", false)]);
        assert_eq!(m.tabs.len(), fixture + 2);
        assert_eq!(pin_title(&m, "launch"), "Unpin");
    }
}
