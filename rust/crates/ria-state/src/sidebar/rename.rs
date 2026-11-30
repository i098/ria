// Ported from ardia apps/browser/src/state/sidebar/actions.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The row actions of the sidebar: rename, row icons, mute all, the sidebar width and the `sidebarUi` patch.
//!
//! Changes from Ardia:
//! - `startRename` of a tile tab, and of a group when the sidebar does not show, opens a platform prompt in Ardia.
//!   The store does nothing there: the view opens its sheet and sends `commitRename`.
//! - `openIconPicker` measures the row in Ardia; the anchor is the view's, so the store writes none.
//! - `setLiveSidebarWidth` keeps the width as given; the view snaps it to device pixels.
//! - `clickTab`, `copyUrls`, `bookmarkTabs`, `editPinnedPage` and `newGroupWithSelection` come with the drag,
//!   clipboard, bookmarks and group slices.

use super::{
    SetSidebarUiPatch, State, StateIconPicker, StateIconPickerKind, StateRenaming,
    StateRenamingKind, Target, TargetKind,
};
use crate::browser::{
    TabLayout, active_tab_id, pin_section, tab_layout_of, tabs_shown_in, view_tab_ids,
};
use crate::groups::nesting::ancestor_ids;
use crate::kernel::{AppState, Effects, Number};
use crate::pins::grouping::group_of;
use crate::tabs::world::{gather, with};

fn renaming_kind(k: TargetKind) -> StateRenamingKind {
    match k {
        TargetKind::Tab => StateRenamingKind::Tab,
        TargetKind::Folder => StateRenamingKind::Folder,
        TargetKind::Live => StateRenamingKind::Live,
        TargetKind::Group => StateRenamingKind::Group,
    }
}

fn picker_kind(k: TargetKind) -> StateIconPickerKind {
    match k {
        TargetKind::Tab => StateIconPickerKind::Tab,
        TargetKind::Folder => StateIconPickerKind::Folder,
        TargetKind::Live => StateIconPickerKind::Live,
        TargetKind::Group => StateIconPickerKind::Group,
    }
}

/// `sidebarShows`: the window shows its tabs in the sidebar.
fn sidebar_shows(app: &AppState, window_id: &str) -> bool {
    let s = gather(app);
    tab_layout_of(&s, Some(window_id)) == TabLayout::Sidebar
        && s.windows.contains_key(window_id)
        && tabs_shown_in(&s, Some(window_id))
}

/// `startRename`: open the rename field of a row, unfolding the groups around a tab.
pub fn start_rename(app: &mut AppState, window_id: &str, target: &Target) {
    if target.kind == TargetKind::Tab {
        let s = gather(app);
        let Some(tab) = s.tabs.get(&target.id) else {
            return;
        };
        if pin_section(Some(tab)) == "tile" {
            return;
        }
        if let Some(group) = group_of(&s, &tab.id)
            && active_tab_id(&s, window_id, None).as_deref() != Some(tab.id.as_str())
        {
            let ids: Vec<String> = std::iter::once(group.id.clone())
                .chain(ancestor_ids(&s.groups, &group.id))
                .collect();
            with(app, |s| {
                for id in &ids {
                    if let Some(g) = s.groups.get_mut(id).filter(|g| g.collapsed) {
                        g.collapsed = false;
                    }
                }
            });
        }
    }
    if target.kind == TargetKind::Group && !sidebar_shows(app, window_id) {
        return;
    }
    app.get_mut::<State>().renaming = Some(StateRenaming {
        kind: renaming_kind(target.kind),
        id: target.id.clone(),
        window_id: window_id.to_owned(),
    });
}

/// `commitRename`: a tab takes the name as its custom title (none when empty or equal to the title); a group takes
/// it as its name.
pub fn commit_rename(app: &mut AppState, target: &Target, text: &str) {
    let name = text.trim().to_owned();
    with(app, |s| {
        if target.kind == TargetKind::Tab {
            if let Some(t) = s.tabs.get_mut(&target.id) {
                t.custom_title = (!name.is_empty() && name != t.title).then_some(name);
            }
        } else if let Some(g) = s.groups.get_mut(&target.id) {
            g.name = name;
        }
    });
    end_rename(app, target);
}

/// `endRename`.
pub fn end_rename(app: &mut AppState, target: &Target) {
    if app
        .get::<State>()
        .renaming
        .as_ref()
        .is_some_and(|r| r.id == target.id)
    {
        app.get_mut::<State>().renaming = None;
    }
}

/// `openIconPicker`: the picker replaces the hover card.
pub fn open_icon_picker(app: &mut AppState, window_id: &str, target: &Target) {
    let ui = app.get_mut::<State>();
    ui.icon_picker = Some(StateIconPicker {
        kind: picker_kind(target.kind),
        id: target.id.clone(),
        window_id: window_id.to_owned(),
        anchor: None,
    });
    ui.hover = None;
}

/// `setIcon`: the custom icon of a tab, the icon of a live folder or of a group.
pub fn set_icon(app: &mut AppState, fx: &mut Effects, target: &Target, icon: Option<String>) {
    match target.kind {
        TargetKind::Live => {
            let id = target.id.split('|').nth(1).unwrap_or_default().to_owned();
            let patch = crate::live::UpdateFolderPatch {
                icon,
                ..Default::default()
            };
            crate::live::apply(app, crate::live::Action::UpdateFolder { id, patch }, fx);
        }
        TargetKind::Tab => with(app, |s| {
            if let Some(t) = s.tabs.get_mut(&target.id) {
                t.custom_icon = icon;
            }
        }),
        _ => with(app, |s| {
            if let Some(g) = s.groups.get_mut(&target.id) {
                g.icon = icon;
            }
        }),
    }
}

/// `muteAll`: mute or unmute every tab the window shows.
pub fn mute_all(app: &mut AppState, fx: &mut Effects, window_id: &str, muted: bool) {
    let ids = view_tab_ids(&gather(app), window_id, None);
    crate::tabs::apply(app, crate::tabs::Action::SetMuted { ids, muted }, fx);
}

/// `returnShownTabToPinnedUrl`: only the active tab returns.
pub fn return_shown_tab_to_pinned_url(
    app: &mut AppState,
    fx: &mut Effects,
    window_id: &str,
    tab_id: &str,
) {
    if active_tab_id(&gather(app), window_id, None).as_deref() == Some(tab_id) {
        let action = crate::pins::Action::ReturnToPinnedUrl {
            tab_id: tab_id.to_owned(),
        };
        crate::pins::apply(app, action, fx);
    }
}

/// `resetSidebarWidth`: the width of the active theme, or the default.
pub fn reset_sidebar_width(app: &mut AppState, fx: &mut Effects) {
    let width = crate::shared::active_look::active_look()
        .sidebar_width
        .unwrap_or(crate::shared::window_layout::DEFAULT_SIDEBAR_WIDTH);
    let patch =
        crate::settings::OrderedPatch(vec![("sidebarWidth".into(), serde_json::json!(width))]);
    let update = crate::settings::Action::UpdateSettings {
        patch,
        options: None,
    };
    crate::settings::apply(app, update, fx);
}

/// `setLiveSidebarWidth`: the width of a sidebar while its edge is dragged; `None` ends the drag.
pub fn set_live_sidebar_width(app: &mut AppState, window_id: &str, width: Option<Number>) {
    let drag = &mut app.get_mut::<State>().drag_width;
    match width {
        Some(w) => drag.insert(window_id.to_owned(), w),
        None => drag.remove(window_id),
    };
}

/// `setSidebarUi`: lay the given fields over the sidebar UI.
pub fn set_sidebar_ui(app: &mut AppState, patch: SetSidebarUiPatch) {
    let ui = app.get_mut::<State>();
    if let Some(v) = patch.renaming {
        ui.renaming = Some(v);
    }
    if let Some(v) = patch.icon_picker {
        ui.icon_picker = Some(v);
    }
    if let Some(v) = patch.hover {
        ui.hover = Some(v);
    }
    if let Some(v) = patch.search_tabs {
        ui.search_tabs = Some(v);
    }
    if let Some(v) = patch.switcher {
        ui.switcher = Some(v);
    }
    if let Some(v) = patch.drag_width {
        ui.drag_width = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{BrowserWindow, Tab};
    use crate::tabs::world::scatter;

    fn app() -> AppState {
        let mut app = AppState::default();
        let mut s = gather(&app);
        s.windows.insert(
            "w".into(),
            BrowserWindow {
                id: "w".into(),
                profile_id: "p".into(),
                tab_ids: vec!["t".into()],
                ..BrowserWindow::default()
            },
        );
        let tab = Tab {
            id: "t".into(),
            window_id: "w".into(),
            profile_id: "p".into(),
            title: "Title".into(),
            ..Tab::default()
        };
        s.tabs.insert("t".into(), tab);
        scatter(&mut app, s);
        app
    }

    fn tab() -> Target {
        Target {
            kind: TargetKind::Tab,
            id: "t".into(),
        }
    }

    #[test]
    fn a_rename_sets_and_clears_the_custom_title() {
        let mut app = app();
        start_rename(&mut app, "w", &tab());
        assert_eq!(
            app.get::<State>().renaming.as_ref().map(|r| r.id.as_str()),
            Some("t")
        );
        commit_rename(&mut app, &tab(), "  Mine ");
        assert_eq!(gather(&app).tabs["t"].custom_title.as_deref(), Some("Mine"));
        assert!(app.get::<State>().renaming.is_none());
        commit_rename(&mut app, &tab(), "Title");
        assert_eq!(gather(&app).tabs["t"].custom_title, None);
    }

    #[test]
    fn the_live_width_is_kept_until_the_drag_ends() {
        let mut app = app();
        set_live_sidebar_width(&mut app, "w", Some(Number(240.0)));
        assert_eq!(app.get::<State>().drag_width["w"], Number(240.0));
        set_live_sidebar_width(&mut app, "w", None);
        assert!(app.get::<State>().drag_width.is_empty());
    }
}
