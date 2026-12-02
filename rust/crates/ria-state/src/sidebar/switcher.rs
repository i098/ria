// Ported from ardia apps/browser/src/state/sidebar/switcher.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab switcher (Ctrl-Tab): which tabs it lists, the selected row, and the tab it activates or closes.
//!
//! Changes from Ardia:
//! - The store runs no timers. Ardia mounts the switcher after 70 ms and shows it after 140 ms; here `switcher_step`
//!   writes it mounted and visible, and the view owns any delay.
//! - The pointer watch (`hoveredRow`, `pointerStale`, the 50 ms poll of `switcherPointerMoved`) is the view's: a
//!   `hoverSwitcherRow` that reaches the store is a pointer move, so it selects the row of a visible switcher.
//! - Key capture (`setSwitcherCapture`), telemetry and `rememberPicture` are platform calls and are not here.

use std::sync::LazyLock;

use super::{State, StateSwitcher};
use crate::browser::{BrowserState, active_tab_id, view_tab_ids};
use crate::kernel::{AppState, Effects, Number};
use crate::pins::cleanup::session_tab_ids;
use crate::pins::share::is_page_unloaded;
use crate::tabs::page_session::is_asleep;
use crate::tabs::tabs::now;
use crate::tabs::world::{gather, with};

/// `SESSION_START`: the first time the switcher reads the clock, near the launch.
static SESSION_START: LazyLock<f64> = LazyLock::new(now);

fn discarded(app: &AppState) -> std::collections::HashMap<String, bool> {
    app.get::<crate::tabs::State>().discarded.clone()
}

fn switchable(
    s: &BrowserState,
    discarded: &std::collections::HashMap<String, bool>,
    id: &str,
) -> bool {
    !is_asleep(s.tabs.get(id))
        && !discarded.get(id).copied().unwrap_or(false)
        && !is_page_unloaded(s, id)
}

/// `switcherStep`: open the switcher on the next (or previous) recent tab, or move it when it is open.
pub fn switcher_step(app: &mut AppState, window_id: &str, backward: bool) {
    if app
        .get::<State>()
        .switcher
        .as_ref()
        .is_some_and(|s| s.window_id == window_id)
    {
        return move_switcher(app, if backward { -1 } else { 1 });
    }
    let session_start = *SESSION_START;
    let ids = session_tab_ids(
        &gather(app),
        &discarded(app),
        window_id,
        session_start,
        now(),
    );
    if ids.len() < 2 {
        return;
    }
    let index = if backward { ids.len() - 1 } else { 1 };
    app.get_mut::<State>().switcher = Some(StateSwitcher {
        window_id: window_id.to_owned(),
        ids,
        index: Number(index as f64),
        mounted: true,
        visible: true,
    });
}

/// `syncSwitcherTabs`: drop the rows whose tab closed, left the window or fell asleep.
pub fn sync_switcher_tabs(app: &mut AppState, window_id: &str) {
    let Some(sw) = app
        .get::<State>()
        .switcher
        .clone()
        .filter(|s| s.window_id == window_id)
    else {
        return;
    };
    let s = gather(app);
    let off = discarded(app);
    let in_window = view_tab_ids(&s, window_id, None);
    let ids: Vec<String> = sw
        .ids
        .iter()
        .filter(|id| s.tabs.contains_key(*id) && in_window.contains(id) && switchable(&s, &off, id))
        .cloned()
        .collect();
    if ids.len() == sw.ids.len() {
        return;
    }
    if ids.is_empty() {
        return end_switcher(app);
    }
    let old = sw.index.0 as usize;
    let index = sw
        .ids
        .get(old)
        .and_then(|sel| ids.iter().position(|id| id == sel))
        .unwrap_or(old.min(ids.len() - 1));
    app.get_mut::<State>().switcher = Some(StateSwitcher {
        ids,
        index: Number(index as f64),
        ..sw
    });
}

/// `moveSwitcher`.
pub fn move_switcher(app: &mut AppState, step: i64) {
    let Some(index) = app
        .get::<State>()
        .switcher
        .as_ref()
        .map(|s| s.index.0 as i64)
    else {
        return;
    };
    focus_switcher_row(app, index + step);
}

/// `focusSwitcherRow`: select a row, wrapping at both ends.
pub fn focus_switcher_row(app: &mut AppState, index: i64) {
    let Some(sw) = app.get::<State>().switcher.as_ref() else {
        return;
    };
    let n = sw.ids.len() as i64;
    let next = Number(index.rem_euclid(n) as f64);
    if sw.index != next {
        app.get_mut::<State>()
            .switcher
            .as_mut()
            .expect("checked")
            .index = next;
    }
}

/// `hoverSwitcherRow`: a pointer over a row of a visible switcher selects it.
pub fn hover_switcher_row(app: &mut AppState, index: i64) {
    if app
        .get::<State>()
        .switcher
        .as_ref()
        .is_some_and(|s| s.visible)
    {
        focus_switcher_row(app, index);
    }
}

/// `closeSwitcherRow`: close the selected tab and keep the switcher open on the rest.
pub fn close_switcher_row(app: &mut AppState, fx: &mut Effects) {
    let Some(sw) = app.get::<State>().switcher.clone() else {
        return;
    };
    let Some(id) = sw.ids.get(sw.index.0 as usize).cloned() else {
        return;
    };
    crate::tabs::apply(app, crate::tabs::Action::CloseTab { id }, fx);
    sync_switcher_tabs(app, &sw.window_id);
}

/// `commitSwitcher`: close the switcher and activate the chosen tab.
pub fn commit_switcher(app: &mut AppState, index: Option<i64>) {
    let Some(sw) = app.get::<State>().switcher.clone() else {
        return;
    };
    end_switcher(app);
    let Some(id) = sw
        .ids
        .get(index.unwrap_or(sw.index.0 as i64) as usize)
        .cloned()
    else {
        return;
    };
    let off = discarded(app);
    with(app, |s| {
        if !view_tab_ids(s, &sw.window_id, None).contains(&id) || !switchable(s, &off, &id) {
            return;
        }
        if active_tab_id(s, &sw.window_id, None).as_deref() != Some(id.as_str()) {
            crate::tabs::slice::activate(s, &id);
        }
    });
}

/// `cancelSwitcher`.
pub fn cancel_switcher(app: &mut AppState) {
    if app.get::<State>().switcher.is_some() {
        end_switcher(app);
    }
}

fn end_switcher(app: &mut AppState) {
    app.get_mut::<State>().switcher = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{BrowserWindow, Tab};
    use crate::tabs::world::scatter;

    fn app(ids: &[&str]) -> AppState {
        let mut app = AppState::default();
        let mut s = gather(&app);
        let mut w = BrowserWindow {
            id: "w".into(),
            profile_id: "p".into(),
            tab_ids: ids.iter().map(|i| i.to_string()).collect(),
            ..BrowserWindow::default()
        };
        w.active_tab_ids.insert("p".into(), ids[0].into());
        for (n, id) in ids.iter().enumerate() {
            let t = Tab {
                id: id.to_string(),
                window_id: "w".into(),
                profile_id: "p".into(),
                url: format!("https://{id}.test/"),
                page: crate::browser::TabPage::Loaded {
                    nav: crate::browser::navigation_to(&format!("https://{id}.test/"), false),
                },
                created_at: Number(now()),
                last_active_at: Number(now() - n as f64),
                ..Tab::default()
            };
            s.tabs.insert(id.to_string(), t);
        }
        s.windows.insert("w".into(), w);
        scatter(&mut app, s);
        app
    }

    #[test]
    fn a_step_opens_on_the_previous_tab_and_commit_activates_it() {
        let mut app = app(&["a", "b", "c"]);
        switcher_step(&mut app, "w", false);
        let sw = app.get::<State>().switcher.clone().expect("open");
        assert_eq!(sw.ids, ["a", "b", "c"]);
        assert_eq!(sw.index, Number(1.0));
        switcher_step(&mut app, "w", false);
        move_switcher(&mut app, 1);
        assert_eq!(
            app.get::<State>().switcher.as_ref().unwrap().index,
            Number(0.0)
        );
        commit_switcher(&mut app, Some(2));
        assert!(app.get::<State>().switcher.is_none());
        assert_eq!(
            active_tab_id(&gather(&app), "w", None).as_deref(),
            Some("c")
        );
    }

    #[test]
    fn one_tab_opens_no_switcher() {
        let mut app = app(&["a"]);
        switcher_step(&mut app, "w", true);
        assert!(app.get::<State>().switcher.is_none());
    }
}
