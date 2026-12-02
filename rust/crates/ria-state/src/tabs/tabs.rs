// Ported from ardia apps/browser/src/state/tabs/tabs.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Open, close, unload and activate tabs on a `BrowserState`.
//!
//! Changes from Ardia:
//! - `activated(s, id)` returns a patch that the callers always pass to `apply`. Here [`activate_in`] is
//!   `apply(s, activated(s, id))` and changes `s` in place.
//! - `Object.values(s.windows)` runs in insertion order; here the windows run in `windowOrder`, then by id.
//! - `Date.now()` is [`now`].

use std::collections::{HashMap, HashSet};

use super::adopt_ids::{pending_restore, restore_id};
use super::openers::{close_successor, forget_openers, insertion_index};
use super::page_session::*;
use super::pending_siblings as sib;
use super::{NewTabOptions, NewTabOptionsSnapshot, NewTabOptionsSnapshotPin};
use crate::browser::{
    BrowserState, BrowserWindow, ClosedTab, Tab, TabPin, WindowKind, by_recent_use,
    in_pinned_container, make_tab, navigation_to, new_id, view_tab_ids,
};
use crate::kernel::Number;
use crate::pins::closed::{MAX_CLOSED_TABS, closed_tab_entry};
use crate::pins::homes::pin_home;
use crate::pins::organize::{on_url_change, prune_selection};
use crate::shared::url::same_page;
use crate::splits::splits::{remove_from_splits, split_of, split_tab_ids_of, with_pinned_panes};

/// `Date.now()`.
pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

/// `CloseOptions`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Close {
    pub last_closes_window: bool,
    /// `None` is the default `s.settings.keepTopAppsRunning`.
    pub keep_top_apps: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseKind {
    Close,
    Unload,
    RemovePin,
}

/// `closeKind`.
pub fn close_kind(s: &BrowserState, tab_id: &str) -> CloseKind {
    if !in_pinned_container(&s.tabs, &s.groups, tab_id) {
        CloseKind::Close
    } else if crate::pins::cleanup::is_closed_pin(s, tab_id) {
        CloseKind::RemovePin
    } else {
        CloseKind::Unload
    }
}

/// `openPages`.
pub fn open_pages(s: &BrowserState, tab_id: &str) -> Vec<String> {
    let Some(t) = s.tabs.get(tab_id) else {
        return vec![];
    };
    if has_own_or_shared_page(t) {
        return vec![tab_id.to_owned()];
    }
    crate::pins::share::holder_of(s, tab_id)
        .map_or_else(Vec::new, |h| vec![tab_id.to_owned(), h.id])
}

/// `closeIntent`: the kind and the ids to close.
pub fn close_intent(s: &BrowserState, tab_id: &str) -> (CloseKind, Vec<String>) {
    let kind = close_kind(s, tab_id);
    let pages = if kind == CloseKind::Unload {
        open_pages(s, tab_id)
    } else {
        vec![]
    };
    let ids = if pages.is_empty() {
        vec![tab_id.to_owned()]
    } else {
        pages
    };
    (kind, ids)
}

fn is_top_app(t: Option<&Tab>) -> bool {
    matches!(t.and_then(|t| t.pin.as_ref()), Some(TabPin::Tile { .. }))
}

fn pinned_panes(s: &BrowserState, ids: &[String]) -> Vec<String> {
    with_pinned_panes(&s.tabs, &s.groups, &s.splits, ids)
}

/// `keptWithTopApp`.
pub fn kept_with_top_app(s: &BrowserState, id: &str) -> bool {
    in_pinned_container(&s.tabs, &s.groups, id)
        && pinned_panes(s, &[id.to_owned()])
            .iter()
            .any(|pane| is_top_app(s.tabs.get(pane)))
}

fn running_kept(s: &BrowserState, id: &str) -> bool {
    kept_with_top_app(s, id) && has_own_or_shared_page(&s.tabs[id])
}

fn without_top_apps(s: &BrowserState, ids: Vec<String>) -> Vec<String> {
    if !s.settings.keep_top_apps_running {
        return ids;
    }
    let others: Vec<String> = ids
        .iter()
        .filter(|id| !kept_with_top_app(s, id))
        .cloned()
        .collect();
    if others.is_empty() { ids } else { others }
}

/// The windows in `windowOrder`, then the rest by id: the order of `Object.values(s.windows)`.
fn window_ids(s: &BrowserState) -> Vec<String> {
    let mut ids: Vec<String> = s
        .window_order
        .iter()
        .filter(|id| s.windows.contains_key(*id))
        .cloned()
        .collect();
    let mut rest: Vec<String> = s
        .windows
        .keys()
        .filter(|id| !ids.contains(id))
        .cloned()
        .collect();
    rest.sort();
    ids.extend(rest);
    ids
}

/// `closingTabs`: the new state and the windows to close.
pub fn closing_tabs(s: BrowserState, ids: &[String], o: Close) -> (BrowserState, Vec<String>) {
    let keep_top_apps = o.keep_top_apps.unwrap_or(s.settings.keep_top_apps_running);
    let mut next = s;
    for id in ids {
        if let Some(source) = crate::peek::peek_source_of(&next, id) {
            next = sib::without_peek(next, &source);
        }
    }
    let asked: Vec<String> = ids
        .iter()
        .filter(|id| next.tabs.contains_key(*id))
        .cloned()
        .collect();
    next = unload_pinned_tabs(next, &asked, keep_top_apps);
    let gone: Vec<String> = asked
        .iter()
        .filter(|id| !in_pinned_container(&next.tabs, &next.groups, id))
        .cloned()
        .collect();
    let gone_ids: HashSet<&String> = gone.iter().collect();
    let mut closed_windows: Vec<String> = vec![];
    for wid in window_ids(&next) {
        let view = view_tab_ids(&next, &wid, None);
        let shown: Vec<String> = view
            .iter()
            .filter(|id| gone_ids.contains(id))
            .cloned()
            .collect();
        let kept_running = keep_top_apps
            && view
                .iter()
                .any(|id| !gone_ids.contains(id) && running_kept(&next, id));
        let all_go = view.iter().all(|id| {
            gone_ids.contains(id)
                || is_asleep(next.tabs.get(id))
                || (kept_running && kept_with_top_app(&next, id))
        });
        if shown.is_empty() || !all_go {
            continue;
        }
        let keeps_window = (kept_running
            && !shown
                .iter()
                .all(|id| sib::is_empty_card_tab(&next, &next.tabs[id])))
            || !o.last_closes_window
            || {
                let probe = if shown.len() > 1 {
                    remove_tabs(next.clone(), &shown[1..], false)
                } else {
                    next.clone()
                };
                sib::leaves_empty_window(&probe, &shown[0])
            };
        if keeps_window {
            next = with_new_tab(next, &wid, &NewTabOptions::default()).0;
        } else if !closed_windows.contains(&wid) {
            closed_windows.push(wid);
        }
    }
    let removed: Vec<String> = gone
        .into_iter()
        .filter(|id| !closed_windows.contains(&next.tabs[id].window_id))
        .collect();
    (remove_tabs(next, &removed, true), closed_windows)
}

fn pinned_insertion_index(s: &BrowserState, w: &BrowserWindow) -> usize {
    w.tab_ids
        .iter()
        .rposition(|id| s.tabs.get(id).is_some_and(|t| t.pin.is_some()))
        .map_or(0, |i| i + 1)
}

/// `apply(s, activated(s, id, shareLivePins))`.
pub fn activate_in(s: &mut BrowserState, id: &str, share_live_pins: bool) {
    let Some(tab) = s.tabs.get(id) else { return };
    let Some(w) = s.windows.get(&tab.window_id) else {
        return;
    };
    if crate::peek::is_peek_tab(s, id) {
        return;
    }
    let lazy = is_lazy(tab);
    let holder = if lazy && share_live_pins {
        crate::pins::share::holder_of(s, id)
    } else {
        None
    };
    let frozen =
        lazy && (holder.is_some() || matches!(tab.page, crate::browser::TabPage::Frozen { .. }));
    let mut next_tab = Tab {
        unseen: None,
        last_active_at: Number(now()),
        ..tab.clone()
    };
    if frozen {
        if let Some(h) = &holder {
            next_tab.page = frozen_on(tab, &h.id);
            next_tab.url = h.url.clone();
            next_tab.title = h.title.clone();
            next_tab.favicon = h.favicon.clone();
            next_tab.muted = h.muted;
        }
    } else if lazy {
        next_tab.page = woken_page(tab);
    }
    let mut window = w.clone();
    if w.kind != WindowKind::Private {
        window.profile_id = tab.profile_id.clone();
    }
    window
        .active_tab_ids
        .insert(tab.profile_id.clone(), id.to_owned());
    let groups = crate::groups::with_shown_tab(&s.groups, id);
    let wid = w.id.clone();
    s.tabs.insert(id.to_owned(), next_tab);
    s.windows.insert(wid.clone(), window);
    if groups != s.groups {
        s.groups = groups;
    }
    if let Some(ui) = s.window_ui.get_mut(&wid).filter(|ui| ui.panel.open) {
        ui.panel = crate::browser::PanelState {
            open: false,
            initial_text: String::new(),
            ..Default::default()
        };
    }
}

/// `removeTabs`.
pub fn remove_tabs(s: BrowserState, ids: &[String], record: bool) -> BrowserState {
    let gone: HashSet<String> = ids
        .iter()
        .filter(|id| s.tabs.contains_key(*id))
        .cloned()
        .collect();
    if gone.is_empty() {
        return s;
    }
    let now = now();
    let mut closed: Vec<ClosedTab> = vec![];
    let mut windows = s.windows.clone();
    let mut removed_windows: Vec<String> = vec![];

    for wid in window_ids(&s) {
        let w = &s.windows[&wid];
        if !w.tab_ids.iter().any(|id| gone.contains(id)) {
            continue;
        }
        if record {
            let close_batch = (gone.len() > 1).then(|| new_id("batch"));
            for (index, id) in w.tab_ids.iter().enumerate() {
                let Some(t) = s.tabs.get(id) else { continue };
                if !gone.contains(id) || (t.url.is_empty() && t.pin.is_none()) {
                    continue;
                }
                let mut entry = closed_tab_entry(&s, t, &w.id, index, now, false);
                if close_batch.is_some() {
                    entry.close_batch = close_batch.clone();
                }
                if w.kind == WindowKind::Small {
                    entry.small = Some(true);
                }
                closed.push(entry);
            }
        }
        let tab_ids: Vec<String> = w
            .tab_ids
            .iter()
            .filter(|id| !gone.contains(*id))
            .cloned()
            .collect();
        if tab_ids.is_empty() {
            removed_windows.push(wid.clone());
            windows.remove(&wid);
            continue;
        }
        let mut active_tab_ids = w.active_tab_ids.clone();
        let mut profiles: Vec<(&String, &String)> = w.active_tab_ids.iter().collect();
        profiles.sort();
        for (profile_id, active_id) in profiles {
            if !gone.contains(active_id) {
                continue;
            }
            let before: Vec<String> = w
                .tab_ids
                .iter()
                .filter(|id| s.tabs.get(*id).is_some_and(|t| &t.profile_id == profile_id))
                .cloned()
                .collect();
            let left = without_top_apps(
                &s,
                before
                    .iter()
                    .filter(|id| !gone.contains(*id))
                    .cloned()
                    .collect(),
            );
            match other_pane(&s, active_id, &gone)
                .or_else(|| close_successor(&s, active_id, &before, &left))
            {
                Some(next) => {
                    active_tab_ids.insert(profile_id.clone(), next);
                }
                None => {
                    active_tab_ids.remove(profile_id);
                }
            }
        }
        windows.insert(
            wid.clone(),
            BrowserWindow {
                tab_ids,
                active_tab_ids,
                ..w.clone()
            },
        );
    }
    let mut tabs = s.tabs.clone();
    tabs.retain(|id, _| !gone.contains(id));
    let tabs = adopt_orphans(tabs, &s.tabs, &gone);

    let mut closed_tabs = s.closed_tabs.clone();
    if !closed.is_empty() {
        closed_tabs.extend(closed);
        let over = closed_tabs.len().saturating_sub(MAX_CLOSED_TABS);
        closed_tabs.drain(..over);
    }
    let mut window_ui = s.window_ui.clone();
    for id in &removed_windows {
        window_ui.remove(id);
    }
    let mut find = s.find.clone();
    find.retain(|id, _| !gone.contains(id));
    let mut next = BrowserState {
        tabs,
        windows,
        window_order: s
            .window_order
            .iter()
            .filter(|id| !removed_windows.contains(id))
            .cloned()
            .collect(),
        window_ui,
        find,
        groups: crate::groups::leave_groups(&s.groups, &gone, None),
        splits: remove_from_splits(&s.splits, &gone),
        selection: prune_selection(&s.selection, &gone),
        closed_tabs,
        ..s.clone()
    };
    for wid in window_ids(&next) {
        let w = &next.windows[&wid];
        let Some(id) = w.active_tab_ids.get(&w.profile_id).cloned() else {
            continue;
        };
        let Some(t) = next.tabs.get(&id) else {
            continue;
        };
        let was = s.windows[&wid].active_tab_ids.get(&w.profile_id);
        if needs_page(t) || was != Some(&id) {
            activate_in(&mut next, &id, true);
        }
    }
    next
}

fn other_pane(s: &BrowserState, closed_id: &str, gone: &HashSet<String>) -> Option<String> {
    let panes = split_tab_ids_of(split_of(&s.splits, Some(closed_id))).unwrap_or_default();
    panes
        .into_iter()
        .filter(|id| !gone.contains(id) && s.tabs.contains_key(id))
        .fold(None, |best: Option<String>, id| match best {
            Some(b) if s.tabs[&id].last_active_at.0 <= s.tabs[&b].last_active_at.0 => Some(b),
            _ => Some(id),
        })
}

fn adopt_orphans(
    mut tabs: HashMap<String, Tab>,
    before: &HashMap<String, Tab>,
    gone: &HashSet<String>,
) -> HashMap<String, Tab> {
    for t in tabs.values_mut() {
        let mut opener = t.opener_id.clone();
        while let Some(o) = opener.as_ref().filter(|o| gone.contains(*o)) {
            opener = before.get(o).and_then(|b| b.opener_id.clone());
        }
        if opener == t.opener_id {
            continue;
        }
        t.opener_id = opener.filter(|o| *o != t.id);
    }
    tabs
}

/// `unloadPinnedTabs`.
pub fn unload_pinned_tabs(
    s: BrowserState,
    requested: &[String],
    keep_top_apps: bool,
) -> BrowserState {
    let asked: Vec<String> = requested
        .iter()
        .filter(|id| in_pinned_container(&s.tabs, &s.groups, id))
        .cloned()
        .collect();
    let with_top_app = |id: &str| {
        pinned_panes(&s, &[id.to_owned()])
            .iter()
            .any(|p| is_top_app(s.tabs.get(p)))
    };
    let switched_away: Vec<String> = if keep_top_apps {
        pinned_panes(
            &s,
            &asked
                .iter()
                .filter(|id| with_top_app(id))
                .cloned()
                .collect::<Vec<_>>(),
        )
    } else {
        vec![]
    };
    let leaving: HashSet<&String> = switched_away.iter().collect();
    let ids = crate::pins::share::with_shared_family(
        &s,
        pinned_panes(
            &s,
            &asked
                .iter()
                .filter(|id| !leaving.contains(id))
                .cloned()
                .collect::<Vec<_>>(),
        ),
    );
    let closing: HashSet<String> = requested
        .iter()
        .chain(&ids)
        .chain(&switched_away)
        .cloned()
        .collect();
    let unloading: Vec<String> = ids
        .iter()
        .filter(|id| {
            in_pinned_container(&s.tabs, &s.groups, id)
                && !leaving.contains(id)
                && !(keep_top_apps && is_top_app(s.tabs.get(*id)))
        })
        .cloned()
        .collect();
    if unloading.is_empty() && switched_away.is_empty() {
        return s;
    }
    let unloaded: HashSet<String> = unloading.iter().cloned().collect();
    let gone: HashSet<String> = unloading.iter().chain(&switched_away).cloned().collect();
    let running_in_front = |id: &str| {
        pinned_panes(&s, &[id.to_owned()])
            .iter()
            .any(|p| is_top_app(s.tabs.get(p)) && has_page(&s.tabs[p]))
    };
    let now = now();
    let mut tabs = s.tabs.clone();
    let mut closed: Vec<ClosedTab> = vec![];
    for id in &unloading {
        let t = &s.tabs[id];
        if has_page(t) && !t.url.is_empty() {
            let index = s
                .windows
                .get(&t.window_id)
                .and_then(|w| w.tab_ids.iter().position(|x| x == id))
                .unwrap_or(0);
            let mut entry = closed_tab_entry(&s, t, &t.window_id, index, now, true);
            entry.pinned_tile = Some(true);
            if t.pin_key.is_some() {
                entry.pin_key = t.pin_key.clone();
            }
            closed.push(entry);
        }
        let back = back_to_pin(&s, t);
        let pending = if back.url == t.url || back.url.is_empty() {
            pending_restore(Some(t)).map(|r| restore_id(&r))
        } else {
            None
        };
        tabs.insert(
            id.clone(),
            Tab {
                page: with_wake(ASLEEP, pending),
                ..back
            },
        );
    }
    let mut find = s.find.clone();
    find.retain(|id, _| !unloaded.contains(id));
    let leave_splits: HashSet<String> = gone
        .iter()
        .filter(|id| {
            !split_tab_ids_of(split_of(&s.splits, Some(id)))
                .is_some_and(|panes| panes.iter().all(|p| gone.contains(p)))
        })
        .cloned()
        .collect();
    let mut closed_tabs = s.closed_tabs.clone();
    if !closed.is_empty() {
        closed_tabs.extend(closed);
        let over = closed_tabs.len().saturating_sub(MAX_CLOSED_TABS);
        closed_tabs.drain(..over);
    }
    let mut next = BrowserState {
        tabs,
        find,
        splits: remove_from_splits(&s.splits, &leave_splits),
        selection: prune_selection(&s.selection, &gone),
        closed_tabs,
        ..s.clone()
    };
    for wid in window_ids(&s) {
        let w = &s.windows[&wid];
        let mut actives: Vec<(&String, &String)> = w.active_tab_ids.iter().collect();
        actives.sort();
        for (profile_id, active_id) in actives {
            if !gone.contains(active_id) {
                continue;
            }
            let shown = *profile_id == w.profile_id;
            if shown && leaving.contains(active_id) && running_in_front(active_id) {
                sib::note_top_apps_kept_running(1);
            }
            let next_row = if with_top_app(active_id) {
                None
            } else {
                other_pane(&s, active_id, &closing)
                    .or_else(|| last_live_pinned_tab(&s, w, active_id, &closing, true))
            };
            let replacement = next_row
                .or_else(|| last_regular_tab(&s, w, active_id, &closing))
                .or_else(|| last_live_pinned_tab(&s, w, active_id, &closing, keep_top_apps));
            let replacement = match replacement {
                Some(r) => r,
                None => {
                    let options = NewTabOptions {
                        profile_id: Some(profile_id.clone()),
                        background: Some(!shown),
                        ..Default::default()
                    };
                    let (n, id) = with_new_tab(next, &wid, &options);
                    next = n;
                    id
                }
            };
            if shown {
                activate_in(&mut next, &replacement, true);
            } else if let Some(win) = next.windows.get_mut(&wid) {
                win.active_tab_ids.insert(profile_id.clone(), replacement);
            }
        }
    }
    next
}

/// `{ ...t, ...backToPin(s, t) }`.
fn back_to_pin(s: &BrowserState, t: &Tab) -> Tab {
    let Some(home) = t.pinned_url.as_deref() else {
        return t.clone();
    };
    if home.is_empty() || t.url.is_empty() || same_page(&t.url, home) {
        return t.clone();
    }
    let mut next = on_url_change(s, t, home);
    next.url = home.to_owned();
    if let Some(entry) = sib::history_of(s, &t.profile_id)
        .into_iter()
        .find(|h| same_page(&h.url, home))
    {
        next.title = entry.title;
        next.favicon = entry.favicon.or_else(|| t.favicon.clone());
    }
    next
}

fn most_recent(s: &BrowserState, pool: impl Iterator<Item = String>) -> Option<String> {
    pool.fold(None, |best: Option<String>, t| match best {
        Some(b) if by_recent_use(&s.tabs[&t], &s.tabs[&b]).is_ge() => Some(b),
        _ => Some(t),
    })
}

fn last_regular_tab(
    s: &BrowserState,
    w: &BrowserWindow,
    id: &str,
    closing: &HashSet<String>,
) -> Option<String> {
    let profile_id = &s.tabs[id].profile_id;
    let candidates: Vec<String> = w
        .tab_ids
        .iter()
        .filter(|t| {
            !closing.contains(*t)
                && s.tabs.get(*t).is_some_and(|x| &x.profile_id == profile_id)
                && !in_pinned_container(&s.tabs, &s.groups, t)
        })
        .cloned()
        .collect();
    let panes: Vec<String> = split_tab_ids_of(split_of(&s.splits, Some(id)))
        .unwrap_or_default()
        .into_iter()
        .filter(|t| candidates.contains(t))
        .collect();
    most_recent(
        s,
        if panes.is_empty() { candidates } else { panes }.into_iter(),
    )
}

fn last_live_pinned_tab(
    s: &BrowserState,
    w: &BrowserWindow,
    id: &str,
    closing: &HashSet<String>,
    skip_top_apps: bool,
) -> Option<String> {
    let profile_id = &s.tabs[id].profile_id;
    let live = w.tab_ids.iter().filter(|t| {
        s.tabs.get(*t).is_some_and(|tab| {
            !closing.contains(*t)
                && &tab.profile_id == profile_id
                && in_pinned_container(&s.tabs, &s.groups, t)
                && has_page(tab)
                && !(skip_top_apps && kept_with_top_app(s, t))
        })
    });
    most_recent(s, live.cloned())
}

/// Lays the fields of a partial snapshot over `tab` (the `...snapshot` of `makeTab`).
fn lay_snapshot(tab: &mut Tab, snap: &NewTabOptionsSnapshot) {
    macro_rules! take {
        ($($f:ident),+) => { $(if let Some(v) = &snap.$f { tab.$f = v.clone(); })+ };
    }
    take!(profile_id, url, title, muted, zoom);
    macro_rules! take_opt {
        ($($f:ident),+) => { $(if snap.$f.is_some() { tab.$f = snap.$f.clone(); })+ };
    }
    take_opt!(favicon, custom_title, custom_icon, pinned_url, engine);
    if let Some(at) = snap.last_active_at {
        tab.last_active_at = at;
        if at.0 != 0.0 && !at.0.is_nan() {
            tab.restored_at = Some(tab.created_at);
        }
    }
}

fn tab_pin(pin: &NewTabOptionsSnapshotPin) -> TabPin {
    match pin {
        NewTabOptionsSnapshotPin::Tile { folder } => TabPin::Tile {
            folder: folder.clone(),
        },
        NewTabOptionsSnapshotPin::Row => TabPin::Row,
    }
}

/// `withNewTab`: the new state and the id of the new tab (empty when the window is gone).
pub fn with_new_tab(s: BrowserState, window_id: &str, o: &NewTabOptions) -> (BrowserState, String) {
    let Some(w) = s.windows.get(window_id) else {
        return (s, String::new());
    };
    let profile_id = match &o.profile_id {
        _ if w.kind == WindowKind::Private => w.profile_id.clone(),
        Some(p) if s.profiles.contains_key(p) => p.clone(),
        _ => w.profile_id.clone(),
    };
    let background = o.background == Some(true);
    let mut s = if o.opener_id.is_some() && !background {
        forget_openers(s, window_id, &profile_id)
    } else {
        s
    };
    let url = match o.url.as_deref() {
        Some(u) if !u.is_empty() => sib::resolve_typed(&s.settings, u),
        _ => String::new(),
    };
    let mut tab = make_tab(new_id("tab"), window_id, &profile_id, &url, None, now());
    if let Some(snap) = &o.snapshot {
        lay_snapshot(&mut tab, snap);
    }
    tab.pin = if o.pinned == Some(false) {
        None
    } else {
        match o.snapshot.as_ref().and_then(|x| x.pin.as_ref()) {
            Some(p) => Some(tab_pin(p)),
            None if o.pinned == Some(true) => Some(TabPin::Tile { folder: None }),
            None => None,
        }
    };
    if matches!(tab.page, crate::browser::TabPage::Loaded { .. }) && o.snapshot.is_none() {
        tab.page = loaded_page(navigation_to(&url, o.replaced != Some(true)));
    }
    tab.opener_id = o.opener_id.clone();
    if o.opener_id.is_some() {
        tab.link_opener_id = o.opener_id.clone();
    }
    if background {
        tab.unseen = Some(true);
    }
    tab.pinned_url = if tab.pin.is_some() {
        pin_home(tab.pinned_url.as_deref(), &url, true)
    } else {
        tab.pinned_url.clone().filter(|u| !u.is_empty())
    };
    if let Some(adopt) = adopt_string(o.adopt_id.as_ref()) {
        tab.page = adopted_page(adopt, None);
    } else if let Some(wake) = wake_string(o.wake_adopt_id.as_ref()) {
        tab.page = crate::browser::TabPage::Idle { wake: Some(wake) };
    }
    let w = s.windows[window_id].clone();
    let at = match o.index {
        Some(i) => i.0.max(0.0) as usize,
        None if tab.pin.is_some() => pinned_insertion_index(&s, &w),
        None => insertion_index(&s, &w, &tab, background),
    };
    let id = tab.id.clone();
    s.tabs.insert(id.clone(), tab);
    let mut tab_ids = w.tab_ids.clone();
    tab_ids.insert(at.min(tab_ids.len()), id.clone());
    let mut active_tab_ids = w.active_tab_ids.clone();
    if active_tab_ids.get(&profile_id).is_none_or(String::is_empty) {
        active_tab_ids.insert(profile_id, id.clone());
    }
    let window = BrowserWindow {
        tab_ids: crate::groups::order_sections(tab_ids, &s.tabs, &s.groups),
        active_tab_ids,
        ..w
    };
    s.windows.insert(window_id.to_owned(), window);
    if !background {
        activate_in(&mut s, &id, true);
    }
    (s, id)
}

pub fn adopt_string(id: Option<&super::NewTabOptionsAdoptId>) -> Option<String> {
    use super::NewTabOptionsAdoptId as A;
    id.map(|a| match a {
        A::Other0(s) | A::Other1(s) | A::Other2(s) | A::Other3(s) | A::Other4(s) | A::Other5(s) => {
            s.clone()
        }
    })
}

fn wake_string(id: Option<&super::NewTabOptionsWakeAdoptId>) -> Option<String> {
    use super::NewTabOptionsWakeAdoptId as A;
    id.map(|a| match a {
        A::Other0(s) | A::Other1(s) | A::Other2(s) | A::Other3(s) | A::Other4(s) | A::Other5(s) => {
            s.clone()
        }
    })
}
