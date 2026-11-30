// Ported from ardia apps/browser/src/state/tabs/tabLive.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The live values of a tab (loading, back and forward, audio, theme color), kept outside the saved state.
//!
//! Changes from Ardia:
//! - The values live in a `thread_local`: the `AppState` runs on the main thread only.
//! - `bindLiveToBrowser` is [`after_tabs_change`], which `apply` calls after each tabs action. `apply` is synchronous, so
//!   the `writtenUnpublished` bookkeeping of zustand's publish gap has nothing to track and is left out.
//! - `watchLive` is left out: a screen listens through [`on_live_change`], and `liveReachOf` goes with `watchLive`.
//! - A listener that panics is not caught; Ardia's `heedFailure` keeps the first error only to throw it again.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::UpdateLivePatch;
use super::page_session::{has_page, holder_of_page, is_asleep, navigation_of};
use crate::browser::{BrowserState, Tab, TabLive, changed_ids};

pub type LiveListener = Rc<dyn Fn(&str, &TabLive, &TabLive)>;

#[derive(Default)]
struct Live {
    values: HashMap<String, TabLive>,
    announced: HashMap<String, TabLive>,
    unannounced: Vec<String>,
    listeners: Vec<(u64, LiveListener)>,
    next_listener: u64,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::default();
}

/// `liveOf`.
pub fn live_of(tab_id: &str) -> TabLive {
    LIVE.with_borrow(|l| l.values.get(tab_id).cloned().unwrap_or_default())
}

/// `shownLiveOf`: the live values of the tab whose page this tab shows.
pub fn shown_live_of(s: &BrowserState, tab_id: &str) -> TabLive {
    live_of(holder_of_page(s.tabs.get(tab_id)).unwrap_or(tab_id))
}

fn store_and_stage(tab_id: &str, next: TabLive) {
    LIVE.with_borrow_mut(|l| {
        if next == TabLive::default() {
            l.values.remove(tab_id);
        } else {
            l.values.insert(tab_id.to_owned(), next);
        }
        if !l.unannounced.iter().any(|t| t == tab_id) {
            l.unannounced.push(tab_id.to_owned());
        }
    });
}

/// `drainLive`: tell the listeners about each staged change.
pub fn drain_live() {
    loop {
        let next = LIVE.with_borrow_mut(|l| {
            if l.unannounced.is_empty() {
                return None;
            }
            let tab_id = l.unannounced.remove(0);
            let next = l.values.get(&tab_id).cloned().unwrap_or_default();
            let prev = l.announced.get(&tab_id).cloned().unwrap_or_default();
            if next == prev {
                return Some(None);
            }
            if next == TabLive::default() {
                l.announced.remove(&tab_id);
            } else {
                l.announced.insert(tab_id.clone(), next.clone());
            }
            let listeners: Vec<LiveListener> = l.listeners.iter().map(|(_, f)| f.clone()).collect();
            Some(Some((tab_id, next, prev, listeners)))
        });
        match next {
            None => return,
            Some(None) => {}
            Some(Some((tab_id, next, prev, listeners))) => {
                for listener in listeners {
                    listener(&tab_id, &next, &prev);
                }
            }
        }
    }
}

fn stage_replace(tab_id: &str, next: TabLive) {
    if next != live_of(tab_id) {
        store_and_stage(tab_id, next);
    }
}

/// `replaceLive`.
pub fn replace_live(tab_id: &str, next: TabLive) {
    stage_replace(tab_id, next);
    drain_live();
}

/// `stageLive`: merge a patch over the live values of a tab that exists.
pub fn stage_live(s: &BrowserState, tab_id: &str, patch: &UpdateLivePatch) {
    if !s.tabs.contains_key(tab_id) {
        return;
    }
    let prev = live_of(tab_id);
    let next = TabLive {
        is_loading: patch.is_loading.unwrap_or(prev.is_loading),
        can_go_back: patch.can_go_back.unwrap_or(prev.can_go_back),
        can_go_forward: patch.can_go_forward.unwrap_or(prev.can_go_forward),
        playing_audio: patch.playing_audio.unwrap_or(prev.playing_audio),
        theme_color: patch
            .theme_color
            .clone()
            .or_else(|| prev.theme_color.clone()),
    };
    if next != prev {
        store_and_stage(tab_id, next);
    }
}

/// `setLive`.
pub fn set_live(s: &BrowserState, tab_id: &str, patch: &UpdateLivePatch) {
    stage_live(s, tab_id, patch);
    drain_live();
}

/// `forgetLive`.
pub fn forget_live<'a>(ids: impl IntoIterator<Item = &'a String>) {
    for id in ids {
        stage_replace(id, TabLive::default());
    }
    drain_live();
}

fn reloaded_elsewhere(tab: &Tab, was: &Tab) -> bool {
    (tab.window_id != was.window_id || tab.profile_id != was.profile_id)
        && navigation_of(Some(tab)).map(|n| n.seq) != navigation_of(Some(was)).map(|n| n.seq)
}

/// The store subscription of `bindLiveToBrowser`: forget the values of gone, sleeping or moved tabs, and give a tab that
/// takes back its page the values of the page's holder.
pub fn after_tabs_change(s: &BrowserState, prev: &HashMap<String, Tab>) {
    if LIVE.with_borrow(|l| l.values.is_empty()) || s.tabs == *prev {
        return;
    }
    let mut gone: HashSet<String> = HashSet::new();
    for id in changed_ids(&s.tabs, prev) {
        let tab = s.tabs.get(&id);
        let was = prev.get(&id);
        match (tab, was) {
            (None, _) => {
                gone.insert(id);
            }
            (Some(tab), was) if is_asleep(Some(tab)) && !is_asleep(was) => {
                gone.insert(id);
            }
            (Some(tab), Some(was)) if reloaded_elsewhere(tab, was) => {
                gone.insert(id);
            }
            (Some(tab), was) => {
                if let Some(held_by) = holder_of_page(was).filter(|_| has_page(tab)) {
                    stage_replace(&id, live_of(held_by));
                }
            }
        }
    }
    forget_live(&gone);
}

/// `onLiveChange`: the returned function removes the listener.
pub fn on_live_change(listener: LiveListener) -> impl FnOnce() {
    let id = LIVE.with_borrow_mut(|l| {
        l.next_listener += 1;
        l.listeners.push((l.next_listener, listener));
        l.next_listener
    });
    move || LIVE.with_borrow_mut(|l| l.listeners.retain(|(k, _)| *k != id))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::browser::make_tab;

    #[test]
    fn a_patch_reaches_the_listener_once_and_a_closed_tab_forgets_it() {
        let mut s = BrowserState::default();
        s.tabs.insert(
            "t".into(),
            make_tab("t".into(), "w", "p", "https://a.test/", None, 0.0),
        );
        let seen = Rc::new(Cell::new(0));
        let counter = seen.clone();
        let stop = on_live_change(Rc::new(move |_, _, _| counter.set(counter.get() + 1)));
        let loading = UpdateLivePatch {
            is_loading: Some(true),
            ..Default::default()
        };
        set_live(&s, "t", &loading);
        set_live(&s, "t", &loading);
        set_live(&s, "gone", &loading);
        assert_eq!(seen.get(), 1);
        assert!(live_of("t").is_loading);
        let prev = std::mem::take(&mut s.tabs);
        after_tabs_change(&s, &prev);
        assert_eq!(live_of("t"), TabLive::default());
        assert_eq!(seen.get(), 2);
        stop();
    }
}
