// Ported from ardia apps/browser/src/components/toolbar/useStableHandler.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The press handlers of the toolbar.
//!
//! Changes from Ardia: `useStableHandler` keeps one handler object whose body sees the latest render. A Rune
//! handler is a closure that the next build replaces, and each reads the store when it runs, so the hook needs no
//! port; this file holds the bodies that Toolbar.tsx and NavButtons.tsx pass to it. A press on the active tab goes
//! to the host ([`TabAction`]); a press the host does not take goes to the store ([`ToolbarAction`]).

use ria_state::bookmarks::OpenMode;
use rune::{Mods, PopupAnchor, PopupItem, PopupMenu, Tx};

use super::state::{ToolbarAction, with_pane_mut, with_store, with_store_mut};
use crate::bookmarks::bar::source::open_mode_for;
use crate::commands::shortcuts::with_shortcut;
use crate::host::{Host, TabAction};
use crate::menus::source::shortcut;
use crate::route::Route;

/// The key hint of a toolbar command (`useShortcutHints(TOOLBAR_HINTS)`, Toolbar.tsx:73).
pub fn hint(command: &str) -> Option<&'static str> {
    shortcut(command).or(match command {
        "back" => Some("⌘["),
        "forward" => Some("⌘]"),
        "reload" => Some("⌘R"),
        _ => None,
    })
}

/// `withShortcut(title, hints[command])`.
pub fn tooltip(title: &str, command: &str) -> String {
    with_shortcut(title, hint(command))
}

/// A field of the pane `tab`, or `None` when no pane has it.
fn pane_value<R>(tab: &str, f: impl FnOnce(&super::state::Pane) -> R) -> Option<R> {
    with_store(|store| store.panes().iter().find(|p| p.tab == tab).map(f))
}

/// `focus` (Toolbar.tsx:115-117): `activate(tabId)` when the pane is not focused; the panes of a split trade the focus.
pub fn focus(tab: &str) {
    with_store_mut(|store| {
        let peers: Vec<String> = store
            .panes()
            .iter()
            .filter(|p| p.in_split)
            .map(|p| p.tab.clone())
            .collect();
        if !peers.iter().any(|p| p == tab) {
            return;
        }
        for peer in peers {
            if let Some(pane) = store.pane_mut(&peer) {
                pane.focused = peer == tab;
            }
        }
    });
}

/// `toggleSidebar(windowId)` (Toolbar.tsx:119): the sidebar button shows or hides the tabs.
pub fn toggle_tabs() {
    crate::window::dock::state::with_store_mut(|dock| dock.toggle_sidebar());
}

/// `HistoryButton.onPress` (NavButtons.tsx:236-243): the current tab goes back or forward through the host; any other
/// mode opens the history item where `openModeFor` says.
pub fn history<S: Host>(s: &mut S, tab: &str, direction: i8, mods: Mods, middle: bool) {
    focus(tab);
    with_pane_mut(tab, |p| p.handoff[usize::from(direction > 0)] += 1);
    let mode = open_mode_for(mods, middle);
    if matches!(mode, OpenMode::Current | OpenMode::Split) {
        s.tab(if direction < 0 {
            TabAction::Back
        } else {
            TabAction::Forward
        });
        return;
    }
    let target = pane_value(tab, |p| p.history_target(direction).map(str::to_owned)).flatten();
    if let Some(url) = target {
        with_store_mut(|store| store.act(ToolbarAction::Open { url, mode }));
    }
}

/// `toggleHistoryMenu(tabId, direction)` (NavButtons.tsx:232-235): the history item of the direction in a menu at
/// the press; picking it goes there.
pub fn show_history_menu<S: Host>(
    tx: &mut Tx,
    at: impl Into<PopupAnchor>,
    tab: &str,
    direction: i8,
) {
    focus(tab);
    let Some(url) = pane_value(tab, |p| p.history_target(direction).map(str::to_owned)).flatten()
    else {
        return;
    };
    let menu = PopupMenu::new().item(PopupItem::new("go", url));
    tx.popup_menu(menu, at, move |s: &mut S, picked, _| {
        if picked.is_some() {
            s.tab(if direction < 0 {
                TabAction::Back
            } else {
                TabAction::Forward
            });
        }
    });
}

/// `ReloadButton.onPress` (NavButtons.tsx:139-144): stop a load, open the page again in a background tab with
/// Command, force reload with Shift, else reload through the host.
pub fn reload<S: Host>(s: &mut S, tab: &str, mods: Mods) {
    focus(tab);
    let Some((loading, url)) = pane_value(tab, |p| (p.is_loading, p.url.clone())) else {
        return;
    };
    if loading {
        with_pane_mut(tab, |p| p.is_loading = false);
    } else if mods.cmd {
        let mode = OpenMode::Background;
        with_store_mut(|store| store.act(ToolbarAction::Open { url, mode }));
    } else if mods.shift {
        with_store_mut(|store| store.act(ToolbarAction::ForceReload(tab.to_owned())));
    } else {
        s.tab(TabAction::Reload);
    }
}

/// `showReloadMenu(tabId)` (NavButtons.tsx:145-148; `state/site/reloadMenu.ts`): reload, or force reload.
pub fn show_reload_menu<S: Host>(tx: &mut Tx, at: impl Into<PopupAnchor>, tab: &str) {
    focus(tab);
    let menu = PopupMenu::new()
        .item(PopupItem::new("reload", "Reload Page").symbol("arrow.clockwise"))
        .item(PopupItem::new("force", "Reload Without Cache"));
    let tab = tab.to_owned();
    tx.popup_menu(menu, at, move |s: &mut S, picked, _| match picked {
        Some("reload") => s.tab(TabAction::Reload),
        Some("force") => with_store_mut(|store| store.act(ToolbarAction::ForceReload(tab))),
        _ => {}
    });
}

/// `openPanel` (Toolbar.tsx:200-203): a press in the field focuses the pane, then opens the command bar from the
/// address (`openBarFromAddress`).
pub fn open_command_bar<S: Host>(s: &mut S, tab: &str) {
    focus(tab);
    s.ui_mut().open(Route::CommandBar);
}

/// `toggleSiteControls` (Toolbar.tsx:204-207): the Site Controls popover of the field.
pub fn toggle_site_controls<S: Host>(s: &mut S, tab: &str) {
    focus(tab);
    let mut open = false;
    with_pane_mut(tab, |p| {
        p.site_controls = !p.site_controls;
        open = p.site_controls;
    });
    let ui = s.ui_mut();
    if open {
        ui.open(Route::SiteControls);
    } else {
        ui.overlays.retain(|r| *r != Route::SiteControls);
    }
}

/// `openSplitPane(windowId, { anchorTabId })` (Toolbar.tsx:213).
pub fn open_split(tab: &str) {
    focus(tab);
    with_store_mut(|store| store.act(ToolbarAction::OpenSplit(tab.to_owned())));
}

/// `closePane(tabId)` (Toolbar.tsx:121): the pane leaves the split; a split of one pane ends.
pub fn close_pane(tab: &str) {
    with_store_mut(|store| {
        let peers: Vec<String> = store
            .panes()
            .iter()
            .filter(|p| p.in_split)
            .map(|p| p.tab.clone())
            .collect();
        for peer in peers {
            if let Some(pane) = store.pane_mut(&peer) {
                pane.in_split = false;
                pane.focused = true;
            }
        }
        store.act(ToolbarAction::ClosePane(tab.to_owned()));
    });
}

/// `showSplitMenu(tabId)` (Toolbar.tsx:120; `state/splits/actions.ts:104-120`), cut to what the placeholder split
/// can do.
pub fn show_split_menu<S: Host>(tx: &mut Tx, at: impl Into<PopupAnchor>, tab: &str) {
    let menu = PopupMenu::new()
        .item(PopupItem::new("add", "Add Vertical Split View").symbol("rectangle.split.2x1"))
        .separator()
        .item(PopupItem::new("close", "Close Pane").symbol("xmark"))
        .item(PopupItem::new("closeSplit", "Close Split View").symbol("xmark"));
    let tab = tab.to_owned();
    tx.popup_menu(menu, at, move |_: &mut S, picked, _| match picked {
        Some("add") => open_split(&tab),
        Some("close") | Some("closeSplit") => close_pane(&tab),
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::super::state::with_store;
    use super::*;

    #[test]
    fn the_hints_cover_the_toolbar_commands() {
        assert_eq!(tooltip("Go Back", "back"), "Go Back (⌘[)");
        assert_eq!(tooltip("Show Tabs", "toggleSidebar"), "Show Tabs (⌘S)");
        assert_eq!(
            tooltip("Open Split View", "openSplitPane"),
            "Open Split View (⌃⇧=)"
        );
        assert_eq!(tooltip("Site Controls", "siteControls"), "Site Controls");
    }

    #[test]
    fn a_press_in_a_split_pane_takes_the_focus() {
        focus("split-right");
        with_store(|s| {
            let focused = |tab: &str| s.panes().iter().find(|p| p.tab == tab).unwrap().focused;
            assert!(focused("split-right") && !focused("split-left"));
            assert!(focused("rest"));
        });
    }

    #[test]
    fn closing_a_pane_ends_the_split() {
        close_pane("split-left");
        with_store(|s| assert!(s.panes().iter().all(|p| !p.in_split && p.focused)));
    }
}
