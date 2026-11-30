// Ria original, no Ardia source.

//! The tabs and browser calls of the profiles store, on the tabs world of `app`.
//!
//! The profiles store works on `AppState`; the Ardia functions it calls take a `BrowserState`. Each function here
//! gathers that state, runs the real call and writes the change back.

use crate::browser::view_tab_ids as view_of;
use crate::kernel::{AppState, Effects};
use crate::tabs::page_session::{IDLE, wake_of, with_wake, woken_page};
use crate::tabs::world::{gather, with};
use crate::tabs::{NewTabOptions, page_session, slice, tabs as tab_list};

/// `engineProfile` (`browser/model.ts:26`).
pub fn engine_profile(app: &AppState, profile_id: &str) -> String {
    crate::browser::engine_profile(&app.get::<super::State>().profiles, profile_id)
}

/// `viewTabIds(s, windowId)` (`browser/model.ts:107`).
pub fn view_tab_ids(app: &AppState, window_id: &str) -> Vec<String> {
    view_of(&gather(app), window_id, None)
}

/// The `newTab` store method (`tabs/tabsSlice.ts:29`).
pub fn new_tab(app: &mut AppState, fx: &mut Effects, window_id: &str) -> String {
    with(app, |s| {
        slice::new_tab(s, fx, window_id, &NewTabOptions::default())
    })
}

/// `withNewTab(s, windowId, { profileId, background: true })`, then `apply(next, activated(next, tab))`.
pub fn new_background_tab_activated(app: &mut AppState, window_id: &str, profile_id: &str) {
    with(app, |s| {
        let o = NewTabOptions {
            profile_id: Some(profile_id.to_owned()),
            background: Some(true),
            ..NewTabOptions::default()
        };
        let (next, id) = tab_list::with_new_tab(std::mem::take(s), window_id, &o);
        *s = next;
        if !id.is_empty() {
            slice::activate(s, &id);
        }
    });
}

/// `apply(s, activated(s, id))` (`tabs.ts:128`).
pub fn activate_tab(app: &mut AppState, tab_id: &str) {
    with(app, |s| slice::activate(s, tab_id));
}

/// `removeTabs` (`tabs/tabs.ts`).
pub fn remove_tabs(app: &mut AppState, tab_ids: &[String], record: bool) {
    with(app, |s| {
        *s = tab_list::remove_tabs(std::mem::take(s), tab_ids, record)
    });
}

fn tab_is(app: &AppState, tab_id: &str, f: fn(&crate::browser::Tab) -> bool) -> bool {
    app.get::<crate::tabs::State>()
        .tabs
        .get(tab_id)
        .is_some_and(f)
}

/// `needsPage` (`tabs/pageSession.ts`).
pub fn needs_page(app: &AppState, tab_id: &str) -> bool {
    tab_is(app, tab_id, page_session::needs_page)
}

/// `hasPage` (`tabs/pageSession.ts:13`).
pub fn has_page(app: &AppState, tab_id: &str) -> bool {
    tab_is(app, tab_id, page_session::has_page)
}

/// `updateTab(id, { page: wokenPage(tab) })`.
pub fn wake_tab_page(app: &mut AppState, tab_id: &str) {
    if let Some(t) = app.get_mut::<crate::tabs::State>().tabs.get_mut(tab_id) {
        t.page = woken_page(t);
    }
}

/// `updateTab(id, { page: withWake(IDLE, wakeOf(tab)) })`.
pub fn idle_tab_page(app: &mut AppState, tab_id: &str) {
    if let Some(t) = app.get_mut::<crate::tabs::State>().tabs.get_mut(tab_id) {
        t.page = with_wake(IDLE, wake_of(Some(t)).cloned());
    }
}
