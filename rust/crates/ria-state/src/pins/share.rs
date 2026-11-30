// Ported from ardia apps/browser/src/state/pins/pinShare.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Pins that share one page across windows: the copy in another window is frozen on the tab that holds the page.
//!
//! Changes from Ardia:
//! - The memo tables (`livePageKeys`, `frozenMemo`) are left out; Rust scans the tab map each call.
//! - `sharedListTab` and `sharesTabs` (`tabs/tabShare.ts`), `isTopApp` and `sameTopApp` (`pins/topApps.ts`) and
//!   `isRegularWindow` (`windows/small.ts`) are here as private helpers until their slices port those files.
//! - `swapPinPage` returns `(state, holderId)`.

use std::collections::HashSet;

use crate::browser::{
    BrowserState, BrowserWindow, Tab, WindowKind, in_pinned_container, is_incognito_profile,
    pin_key_of, pin_section,
};
use crate::splits::splits::split_of;
use crate::tabs::page_session::{frozen_on, has_page, holder_of_page, with_navigation_at};

/// `isPageUnloaded`: a tab that needs a page whose key no loaded tab holds, or with no holder.
pub fn is_page_unloaded(s: &BrowserState, id: &str) -> bool {
    let Some(t) = s.tabs.get(id) else {
        return false;
    };
    if !crate::tabs::page_session::needs_page(t) {
        return false;
    }
    let key = key_of(t);
    !s.tabs.values().any(|x| has_page(x) && key_of(x) == key) || holder_of(s, id).is_none()
}

fn key_of(t: &Tab) -> &str {
    pin_key_of(&t.id, t.pin_key.as_deref())
}

fn is_regular_window(w: Option<&BrowserWindow>) -> bool {
    w.is_some_and(|w| w.kind == WindowKind::Main)
}

fn is_top_app(t: &Tab) -> bool {
    pin_section(Some(t)) == "tile"
}

fn sharing_data_of<'a>(s: &'a BrowserState, profile_id: &str) -> Option<&'a str> {
    let p = s.profiles.get(profile_id)?;
    (p.share_top_apps == Some(true)).then(|| p.data_id.as_deref().unwrap_or(&p.id))
}

fn same_top_app(s: &BrowserState, a: &Tab, b: &Tab) -> bool {
    is_top_app(a)
        && is_top_app(b)
        && a.profile_id != b.profile_id
        && sharing_data_of(s, &a.profile_id)
            .is_some_and(|d| Some(d) == sharing_data_of(s, &b.profile_id))
}

fn shared_list_tab(s: &BrowserState, t: &Tab) -> bool {
    s.settings.share_tabs_across_windows
        && t.pin.is_none()
        && !t.url.is_empty()
        && t.live_item.is_none()
        && is_regular_window(s.windows.get(&t.window_id))
        && !in_pinned_container(&s.tabs, &s.groups, &t.id)
        && !crate::tabs::pending_siblings::is_peek_tab(s, &t.id)
}

/// `shares`: whether `t` may share its page with a copy.
pub fn shares(s: &BrowserState, t: &Tab) -> bool {
    !is_incognito_profile(&t.profile_id)
        && is_regular_window(s.windows.get(&t.window_id))
        && (in_pinned_container(&s.tabs, &s.groups, &t.id) || shared_list_tab(s, t))
        && split_of(&s.splits, Some(&t.id)).is_none()
}

fn holds(s: &BrowserState, holder: &Tab, copy: &Tab) -> bool {
    let family = if holder.profile_id == copy.profile_id {
        holder.window_id != copy.window_id
    } else {
        same_top_app(s, holder, copy)
    };
    shares(s, holder)
        && holder.id != copy.id
        && family
        && key_of(holder) == key_of(copy)
        && has_page(holder)
}

/// `holderOf`: the tab that holds the page of copy `id`.
pub fn holder_of(s: &BrowserState, id: &str) -> Option<Tab> {
    let t = s.tabs.get(id)?;
    if !shares(s, t) || has_page(t) {
        return None;
    }
    if let Some(named) = holder_of_page(Some(t)).and_then(|h| s.tabs.get(h))
        && holds(s, named, t)
    {
        return Some(named.clone());
    }
    let key = key_of(t);
    s.tabs
        .values()
        .filter(|x| key_of(x) == key && holds(s, x, t))
        .max_by(|a, b| a.last_active_at.0.total_cmp(&b.last_active_at.0))
        .cloned()
}

fn frozen_ids(s: &BrowserState) -> Vec<String> {
    s.tabs
        .values()
        .filter(|t| holder_of_page(Some(t)).is_some())
        .map(|t| t.id.clone())
        .collect()
}

/// `frozenCopiesOf`: the copies frozen on `holder_id`.
pub fn frozen_copies_of(s: &BrowserState, holder_id: &str) -> Vec<Tab> {
    s.tabs
        .values()
        .filter(|t| holder_of_page(Some(t)) == Some(holder_id))
        .cloned()
        .collect()
}

/// `withSharedFamily`: `ids` with the holders of their pages and the other copies of those holders.
pub fn with_shared_family(s: &BrowserState, ids: Vec<String>) -> Vec<String> {
    let frozen = frozen_ids(s);
    if frozen.is_empty() {
        return ids;
    }
    let mut out = ids.clone();
    let mut seen: HashSet<String> = ids.iter().cloned().collect();
    for id in &ids {
        if let Some(h) = holder_of_page(s.tabs.get(id))
            && seen.insert(h.to_owned())
        {
            out.push(h.to_owned());
        }
    }
    for f in frozen {
        if holder_of_page(s.tabs.get(&f)).is_some_and(|h| seen.contains(h))
            && seen.insert(f.clone())
        {
            out.push(f);
        }
    }
    out
}

fn swap_ids(ids: &mut [String], a: &str, b: &str) {
    for x in ids.iter_mut() {
        if x == a {
            *x = b.to_owned();
        } else if x == b {
            *x = a.to_owned();
        }
    }
}

fn swap_window(w: &mut BrowserWindow, a: &str, b: &str) {
    swap_ids(&mut w.tab_ids, a, b);
    for id in w.active_tab_ids.values_mut() {
        if id == a {
            *id = b.to_owned();
        } else if id == b {
            *id = a.to_owned();
        }
    }
}

/// `swapPinPage`: moves the page of copy `id` from its holder to the copy, and returns the holder id.
pub fn swap_pin_page(s: &BrowserState, id: &str) -> Option<(BrowserState, String)> {
    let copy = s.tabs.get(id)?.clone();
    let holder = holder_of(s, id)?;
    let (from, to) = (holder.window_id.clone(), copy.window_id.clone());
    let (a, b) = (holder.id.clone(), copy.id.clone());
    let one_window = from == to;
    let holder_side = |w: &str, p: &str| w == from && (!one_window || p == holder.profile_id);
    let copy_side = |w: &str, p: &str| w == to && (!one_window || p == copy.profile_id);
    let mut next = s.clone();
    for w in [&from, &to] {
        if let Some(win) = next.windows.get_mut(w) {
            swap_window(win, &a, &b);
        }
        if one_window {
            break;
        }
    }
    next.tabs.insert(
        a.clone(),
        Tab {
            window_id: to.clone(),
            profile_id: copy.profile_id.clone(),
            page: with_navigation_at(&holder),
            ..holder.clone()
        },
    );
    next.tabs.insert(
        b.clone(),
        Tab {
            url: holder.url.clone(),
            title: holder.title.clone(),
            favicon: holder.favicon.clone(),
            muted: holder.muted,
            window_id: from.clone(),
            profile_id: holder.profile_id.clone(),
            page: frozen_on(&copy, &a),
            ..copy.clone()
        },
    );
    for t in s.tabs.values() {
        if t.id == a || t.id == b {
            continue;
        }
        let Some(opener) = t.opener_id.as_deref() else {
            continue;
        };
        let swapped = if holder_side(&t.window_id, &t.profile_id) && opener == a {
            &b
        } else if copy_side(&t.window_id, &t.profile_id) && opener == b {
            &a
        } else {
            continue;
        };
        next.tabs.get_mut(&t.id).expect("listed").opener_id = Some(swapped.clone());
    }
    for g in next.groups.values_mut() {
        let mine_holder = holder_side(&g.window_id, &g.profile_id);
        if !mine_holder && !copy_side(&g.window_id, &g.profile_id) {
            continue;
        }
        swap_ids(&mut g.tab_ids, &a, &b);
        let (mine, theirs) = if mine_holder { (&a, &b) } else { (&b, &a) };
        if g.pinned_opener_id.as_ref() == Some(mine) {
            g.pinned_opener_id = Some(theirs.clone());
        }
    }
    for w in [&from, &to] {
        if let Some(ids) = next.selection.get_mut(w) {
            swap_ids(ids, &a, &b);
        }
        if one_window {
            break;
        }
    }
    Some((next, a))
}

/// `handPagesOutOfProfile`: before a profile goes, each top app page it holds moves to a copy in another profile.
pub fn hand_pages_out_of_profile(s: &BrowserState, profile_id: &str) -> BrowserState {
    let mut next = s.clone();
    for t in s.tabs.values() {
        if t.profile_id != profile_id || !has_page(t) || !is_top_app(t) {
            continue;
        }
        let key = key_of(t);
        let heir = |n: &BrowserState, c: &Tab| {
            c.profile_id != profile_id && holder_of(n, &c.id).is_some_and(|h| h.id == t.id)
        };
        let copy = frozen_copies_of(&next, &t.id)
            .into_iter()
            .find(|c| heir(&next, c))
            .or_else(|| {
                next.tabs
                    .values()
                    .find(|c| key_of(c) == key && heir(&next, c))
                    .cloned()
            });
        if let Some((swapped, _)) = copy.and_then(|c| swap_pin_page(&next, &c.id)) {
            next = swapped;
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{TabPage, TabPin};

    fn pinned(id: &str, window: &str, page: TabPage, at: f64) -> Tab {
        Tab {
            id: id.into(),
            window_id: window.into(),
            profile_id: "p".into(),
            url: "https://a.test/".into(),
            pin: Some(TabPin::Row),
            pin_key: Some("k".into()),
            page,
            last_active_at: crate::kernel::Number(at),
            ..Default::default()
        }
    }

    fn two_windows() -> BrowserState {
        let mut s = BrowserState::default();
        let holder = pinned(
            "h",
            "w1",
            TabPage::Loaded {
                nav: crate::browser::navigation_to("https://a.test/", false),
            },
            2.0,
        );
        let copy = pinned(
            "c",
            "w2",
            TabPage::Frozen {
                holder_id: "h".into(),
                wake: None,
            },
            1.0,
        );
        for (w, t) in [("w1", holder), ("w2", copy)] {
            s.windows.insert(
                w.into(),
                BrowserWindow {
                    id: w.into(),
                    tab_ids: vec![t.id.clone()],
                    ..Default::default()
                },
            );
            s.tabs.insert(t.id.clone(), t);
        }
        s
    }

    #[test]
    fn a_frozen_copy_finds_its_holder_and_takes_the_page() {
        let s = two_windows();
        assert_eq!(holder_of(&s, "c").map(|t| t.id).as_deref(), Some("h"));
        assert_eq!(with_shared_family(&s, vec!["c".into()]), ["c", "h"]);
        let (next, holder) = swap_pin_page(&s, "c").expect("a swap");
        assert_eq!(holder, "h");
        assert_eq!(next.windows["w1"].tab_ids, ["c"]);
        assert_eq!(next.windows["w2"].tab_ids, ["h"]);
        assert_eq!(holder_of_page(next.tabs.get("c")), Some("h"));
        assert!(has_page(&next.tabs["h"]));
    }
}
