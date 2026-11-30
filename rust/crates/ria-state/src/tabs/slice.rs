// Ported from ardia apps/browser/src/state/tabs/tabsSlice.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The store methods of the tabs slice: `newTab`, `closeTab(s)`, `activate`, `handOffPin`, `activateIndex`, `cycle`,
//! `navigate`, `updateTab`, `updateLive`, `duplicateTab`, `togglePin`, `moveTab` and `moveTabBy`.
//!
//! Changes from Ardia:
//! - Each method takes the `BrowserState` (`get()` and `set()` of zustand) as `&mut`.
//! - The opening gate has no installed gate in Ria (see `opening_gate.rs`), so the gated paths answer at once.
//! - `updateTab` lays the patch over the tab through JSON, as `merge` does with a spread. A patch field that is
//!   `null` in Ardia (for example `favicon: null`) is absent in the `UpdateTabPatch` type and changes nothing.

use super::adopt_ids::clone_id;
use super::openers::{
    Placement, forget_openers, joined_with_current, new_tab_placement, switch_keeps_openers,
};
use super::opening_gate::{Verdict, cancel_opening, gate_opening, is_gated_url};
use super::page_session::{has_page, loaded_page, navigation_of, renavigated, wake_of, with_wake};
use super::pending_siblings::{self as sib, AppUrlAction};
use super::tabs::{Close, activate_in, closing_tabs, with_new_tab};
use super::{
    NewTabOptions, NewTabOptionsAdoptId, NewTabOptionsSnapshot, UpdateLivePatch, UpdateTabPatch,
};
use crate::browser::{
    BrowserState, Tab, TabPage, WindowKind, active_tab_id, navigation_to, pin_section,
    snapshot_tab, view_tab_ids,
};
use crate::kernel::{Effects, Number};

fn tab_section(s: &BrowserState, id: &str) -> Vec<String> {
    let Some(tab) = s.tabs.get(id) else {
        return vec![];
    };
    let Some(w) = s.windows.get(&tab.window_id) else {
        return vec![];
    };
    w.tab_ids
        .iter()
        .filter(|t| {
            s.tabs.get(*t).is_some_and(|x| {
                x.profile_id == tab.profile_id && pin_section(Some(x)) == pin_section(Some(tab))
            })
        })
        .cloned()
        .collect()
}

fn open_outside_tab(s: &mut BrowserState, fx: &mut Effects, url: &str, window_id: &str) -> bool {
    match sib::app_url_action(url) {
        None => false,
        Some(AppUrlAction::NewTab) => {
            new_tab(s, fx, window_id, &NewTabOptions::default());
            true
        }
        Some(AppUrlAction::Settings(pane)) => {
            sib::open_settings(s, fx, pane.as_deref());
            true
        }
    }
}

fn truthy(s: &Option<String>) -> bool {
    s.as_deref().is_some_and(|s| !s.is_empty())
}

/// `newTab`: the id of the new tab, or empty when none opened.
pub fn new_tab(
    s: &mut BrowserState,
    fx: &mut Effects,
    window_id: &str,
    o: &NewTabOptions,
) -> String {
    let flag = |b: Option<bool>| b == Some(true);
    let home =
        if flag(o.new_tab_command) && !truthy(&o.url) && o.adopt_id.is_none() && !flag(o.gated) {
            sib::custom_new_tab_url(&s.settings)
        } else {
            None
        };
    if let Some(home) = home {
        return new_tab(
            s,
            fx,
            window_id,
            &NewTabOptions {
                url: Some(home),
                ..o.clone()
            },
        );
    }
    if let Some(small) = s
        .windows
        .get(window_id)
        .filter(|w| w.kind == WindowKind::Small && !w.tab_ids.is_empty())
    {
        let profile_id = o
            .profile_id
            .clone()
            .unwrap_or_else(|| small.profile_id.clone());
        let Some(main) = sib::main_window_for(s, &profile_id) else {
            let adopt = super::tabs::adopt_string(o.adopt_id.as_ref()).or_else(|| {
                o.wake_adopt_id.as_ref().map(|w| match w {
                    super::NewTabOptionsWakeAdoptId::Other0(x)
                    | super::NewTabOptionsWakeAdoptId::Other1(x)
                    | super::NewTabOptionsWakeAdoptId::Other2(x)
                    | super::NewTabOptionsWakeAdoptId::Other3(x)
                    | super::NewTabOptionsWakeAdoptId::Other4(x)
                    | super::NewTabOptionsWakeAdoptId::Other5(x) => x.clone(),
                })
            });
            let created = sib::create_window(
                s,
                sib::NewWindow {
                    profile_id,
                    url: o.url.clone(),
                    adopt_id: adopt,
                    background: flag(o.background),
                },
            );
            return active_tab_id(s, &created, None).unwrap_or_default();
        };
        let next = NewTabOptions {
            profile_id: Some(profile_id),
            index: None,
            ..o.clone()
        };
        return new_tab(s, fx, &main, &next);
    }
    if let Some(url) = o.url.as_deref().filter(|u| !u.is_empty()) {
        if o.adopt_id.is_none() && !flag(o.engine_page) {
            let typed = sib::resolve_typed(&s.settings, url);
            if open_outside_tab(s, fx, &typed, window_id) {
                return String::new();
            }
        }
        if o.adopt_id.is_none() && !flag(o.gated) && is_gated_url(url) {
            let verdict = gate_opening(url, None);
            if verdict == Some(Verdict::Cancel) {
                return String::new();
            }
            let next = NewTabOptions {
                url: Some(match &verdict {
                    Some(Verdict::Url(u)) => u.clone(),
                    _ => url.to_owned(),
                }),
                gated: Some(true),
                replaced: Some(verdict.is_some()),
                ..o.clone()
            };
            return new_tab(s, fx, window_id, &next);
        }
    }
    let beside: Option<Placement> = s
        .windows
        .get(window_id)
        .filter(|_| flag(o.new_tab_command) && o.opener_id.is_none())
        .map(|w| new_tab_placement(s, w, o.profile_id.as_deref()));
    let options = match &beside {
        Some(b) => NewTabOptions {
            index: Some(Number(b.index as f64)),
            opener_id: b.opener_id.clone().or_else(|| o.opener_id.clone()),
            ..o.clone()
        },
        None => o.clone(),
    };
    let (mut next, id) = with_new_tab(std::mem::take(s), window_id, &options);
    if beside.is_some()
        && let Some(typed) = navigation_of(next.tabs.get(&id)).map(|n| n.url.clone())
    {
        let engine = sib::engine_for_url(&next, &typed);
        if let Some(t) = next.tabs.get_mut(&id) {
            t.engine = engine;
        }
    }
    if !id.is_empty() {
        if let Some(opener) = &o.opener_id {
            next = crate::pins::grouping::group_with_opener(next, &id, opener, flag(o.background));
        } else if let Some(b) = &beside {
            if let Some(t) = next.tabs.get_mut(&id) {
                t.link_opener_id = None;
            }
            next = joined_with_current(next, std::slice::from_ref(&id), b.opener_id.as_deref());
        }
    }
    *s = next;
    id
}

/// `closeTab`.
pub fn close_tab(s: &mut BrowserState, fx: &mut Effects, id: &str) {
    close_tabs(
        s,
        fx,
        &[id.to_owned()],
        Close {
            last_closes_window: true,
            keep_top_apps: None,
        },
    );
}

/// `closeTabs`.
pub fn close_tabs(s: &mut BrowserState, fx: &mut Effects, ids: &[String], o: Close) {
    let (next, closed_windows) = closing_tabs(std::mem::take(s), ids, o);
    *s = next;
    for window_id in closed_windows {
        sib::close_window(s, fx, &window_id);
    }
}

/// `activate`.
pub fn activate(s: &mut BrowserState, id: &str) {
    let Some(tab) = s.tabs.get(id) else { return };
    if !has_page(tab) && crate::pins::share::holder_of(s, id).is_some() {
        return sib::hand_off_pin_page(s, id, hand_off_pin);
    }
    let (window_id, profile_id) = (tab.window_id.clone(), tab.profile_id.clone());
    let shown = active_tab_id(s, &window_id, None);
    let mut next = s.clone();
    activate_in(&mut next, id, true);
    if let Some(shown) = shown.filter(|x| x != id && !switch_keeps_openers(s, x, id)) {
        let _ = shown;
        next = forget_openers(next, &window_id, &profile_id);
    }
    *s = next;
}

/// `handOffPin`.
pub fn hand_off_pin(s: &mut BrowserState, id: &str) {
    let Some(tab) = s.tabs.get(id) else { return };
    let (window_id, profile_id) = (tab.window_id.clone(), tab.profile_id.clone());
    let swapped = crate::pins::share::swap_pin_page(s, id);
    let shown = active_tab_id(s, &window_id, None);
    let (mut next, target) = match swapped {
        Some((state, holder)) => (state, holder),
        None => (s.clone(), id.to_owned()),
    };
    let base = next.clone();
    activate_in(&mut next, &target, true);
    if shown.is_some_and(|x| x != id && !switch_keeps_openers(&base, &x, &target)) {
        next = forget_openers(next, &window_id, &profile_id);
    }
    *s = next;
}

/// `activateIndex`.
pub fn activate_index(s: &mut BrowserState, window_id: &str, index: i64) {
    let view = view_tab_ids(s, window_id, None);
    let id = if index < 0 {
        view.last()
    } else {
        view.get(index as usize)
    };
    if let Some(id) = id.cloned() {
        activate(s, &id);
    }
}

/// `cycle`.
pub fn cycle(s: &mut BrowserState, window_id: &str, delta: i64) {
    let view = view_tab_ids(s, window_id, None);
    if view.is_empty() {
        return;
    }
    let active = s
        .windows
        .get(window_id)
        .and_then(|w| w.active_tab_ids.get(&w.profile_id))
        .cloned()
        .unwrap_or_default();
    let i = view
        .iter()
        .position(|x| *x == active)
        .map_or(-1, |i| i as i64);
    let len = view.len() as i64;
    let id = view[(i + delta + len).rem_euclid(len) as usize].clone();
    activate(s, &id);
}

/// `navigate`.
pub fn navigate(
    s: &mut BrowserState,
    fx: &mut Effects,
    id: &str,
    input: &str,
    user_initiated: bool,
    gated: bool,
) {
    let copy = s.tabs.get(id).cloned();
    let holder = copy
        .as_ref()
        .filter(|c| !has_page(c))
        .and_then(|_| crate::pins::share::holder_of(s, id));
    if let (Some(copy), Some(holder)) = (&copy, holder) {
        if active_tab_id(s, &copy.window_id, None).as_deref() != Some(id) {
            return navigate(s, fx, &holder.id, input, user_initiated, gated);
        }
        hand_off_pin(s, id);
        if let Some(held) = s.tabs.get(&holder.id)
            && held.window_id == copy.window_id
            && !matches!(held.page, TabPage::Frozen { .. })
        {
            let held = held.id.clone();
            navigate(s, fx, &held, input, user_initiated, gated);
        }
        return;
    }
    let url = sib::resolve_typed(&s.settings, input);
    let Some(tab) = s.tabs.get(id).cloned() else {
        return;
    };
    if url.is_empty() {
        return;
    }
    let key = format!("tab:{id}");
    if user_initiated && !gated && is_gated_url(&url) {
        // With no gate installed the verdict is `null` at once, and the navigation goes on.
        let _ = gate_opening(&url, Some(&key));
    } else {
        cancel_opening(&key);
    }
    let panel_open = |s: &BrowserState| {
        s.window_ui
            .get(&tab.window_id)
            .is_some_and(|ui| ui.panel.open)
    };
    if open_outside_tab(s, fx, &url, &tab.window_id) {
        if panel_open(s) {
            sib::close_panel(s, &tab.window_id);
        }
        return;
    }
    let base = if user_initiated && !tab.url.is_empty() {
        forget_openers(s.clone(), &tab.window_id, &tab.profile_id)
    } else {
        s.clone()
    };
    let navigation = navigation_to(&url, user_initiated);
    let engine = if user_initiated {
        sib::typed_navigation_engine(s, &tab, &url)
    } else {
        None
    };
    let switching = engine.is_some() && engine != sib::tab_engine(s, id);
    if !switching {
        sib::start_navigation(id, &navigation);
    }
    let page = if switching {
        loaded_page(navigation)
    } else {
        renavigated(&tab, navigation)
    };
    let mut next_tab = tab.clone();
    if user_initiated {
        next_tab.chrome_opened = None;
    }
    next_tab.opener_id = base.tabs[id].opener_id.clone();
    next_tab.page = page;
    if tab.url.is_empty() {
        next_tab.url = url;
    }
    if engine.is_some() {
        next_tab.engine = engine;
    }
    let mut base = base;
    base.tabs.insert(id.to_owned(), next_tab);
    *s = base;
    if panel_open(s) {
        sib::close_panel(s, &tab.window_id);
    }
}

/// `{ ...tab, ...patch }` for an `UpdateTabPatch`.
fn patched(tab: &Tab, patch: &UpdateTabPatch) -> Tab {
    let mut value = serde_json::to_value(tab).expect("a tab is JSON");
    if let (Some(fields), serde_json::Value::Object(over)) = (
        value.as_object_mut(),
        serde_json::to_value(patch).expect("a patch is JSON"),
    ) {
        fields.extend(over);
    }
    serde_json::from_value(value).unwrap_or_else(|_| tab.clone())
}

/// `updateTab`.
pub fn update_tab(
    s: &mut BrowserState,
    id: &str,
    patch: &UpdateTabPatch,
    live: Option<&UpdateLivePatch>,
) {
    let Some(tab) = s.tabs.get(id) else { return };
    let url = patch.url.as_deref();
    let supersedes =
        wake_of(Some(tab)).is_some() && patch.page.is_none() && url.is_some_and(|u| u != tab.url);
    let base = match url {
        Some(u) if u != tab.url => crate::pins::organize::on_url_change(s, tab, u),
        _ => tab.clone(),
    };
    let mut next = patched(&base, patch);
    if supersedes {
        next.page = with_wake(tab.page.clone(), None);
    }
    if let Some(live) = live {
        super::live::stage_live(s, id, live);
    }
    if next != *tab {
        s.tabs.insert(id.to_owned(), next);
    }
}

/// `updateLive`.
pub fn update_live(s: &BrowserState, id: &str, patch: &UpdateLivePatch) {
    super::live::set_live(s, id, patch);
}

/// `duplicateTab`: the id of the copy.
pub fn duplicate_tab(s: &mut BrowserState, id: &str) -> Option<String> {
    let source = s.tabs.get(id)?.clone();
    let w = s.windows.get(&source.window_id)?.clone();
    let mut snapshot: NewTabOptionsSnapshot =
        serde_json::from_value(serde_json::to_value(snapshot_tab(&source)).ok()?).ok()?;
    snapshot.pin = None;
    snapshot.last_active_at = None;
    let index = w.tab_ids.iter().position(|t| t == id).map_or(0, |i| i + 1);
    let options = NewTabOptions {
        url: (!source.url.is_empty()).then(|| source.url.clone()),
        profile_id: Some(source.profile_id.clone()),
        snapshot: Some(snapshot),
        index: Some(Number(index as f64)),
        adopt_id: (!source.url.is_empty()).then(|| NewTabOptionsAdoptId::Other0(clone_id(id))),
        ..Default::default()
    };
    let (next, copy) = with_new_tab(std::mem::take(s), &w.id, &options);
    *s = next;
    Some(copy)
}

/// `togglePin`.
pub fn toggle_pin(s: &mut BrowserState, id: &str) {
    if let Some(pinned) = s.tabs.get(id).map(|t| t.pin.is_none()) {
        crate::pins::placing::pin_tabs(s, &[id.to_owned()], pinned, None);
    }
}

/// `moveTab`.
pub fn move_tab(s: &mut BrowserState, id: &str, to_index: f64) {
    let Some(tab) = s.tabs.get(id) else { return };
    let Some(w) = s.windows.get(&tab.window_id) else {
        return;
    };
    let section = tab_section(s, id);
    let mut moved: Vec<String> = section.iter().filter(|t| *t != id).cloned().collect();
    let at = (to_index.max(0.0) as usize).min(moved.len());
    moved.insert(at, id.to_owned());
    let mut k = 0;
    let tab_ids = w
        .tab_ids
        .iter()
        .map(|t| {
            if section.contains(t) {
                k += 1;
                moved[k - 1].clone()
            } else {
                t.clone()
            }
        })
        .collect();
    let window = crate::browser::BrowserWindow {
        tab_ids,
        ..w.clone()
    };
    s.groups = crate::groups::sync_group_order(&s.groups, &window);
    s.windows.insert(window.id.clone(), window);
}

/// `moveTabBy`.
pub fn move_tab_by(s: &mut BrowserState, id: &str, delta: i64) {
    sib::step_and_drop(s, id, delta);
}
