// Ria original, no Ardia source.

//! The `BrowserState` view of the modules that a tabs action reads.
//!
//! Ardia's tab functions take and return one `BrowserState`. In Ria the data is split over modules (`tabs`, `windows`,
//! `groups`, `splits`, `pins`, ...). [`gather`] copies them into one `BrowserState`, the ported functions run on it as
//! in Ardia, and [`scatter`] writes back only the fields that differ, so the change counters stay exact.

use crate::browser::BrowserState;
use crate::kernel::AppState;
use crate::{groups, history, peek, pins, profiles, settings, splits, tabs, windows};

/// The `BrowserState` of `app`. Fields that no tabs function reads (bookmarks, downloads) stay empty.
pub fn gather(app: &AppState) -> BrowserState {
    let t = app.get::<tabs::State>();
    let w = app.get::<windows::State>();
    let g = app.get::<groups::State>();
    let p = app.get::<pins::State>();
    let pr = app.get::<profiles::State>();
    let st = app.get::<settings::State>();
    BrowserState {
        profiles: pr.profiles.clone(),
        profile_order: pr.profile_order.clone(),
        orphaned_profile_data: pr.orphaned_profile_data.clone(),
        windows: w.windows.clone(),
        window_order: w.window_order.clone(),
        closed_windows: w.closed_windows.clone(),
        parked_pins: w.parked_pins.clone(),
        tabs: t.tabs.clone(),
        closed_tabs: t.closed_tabs.clone(),
        groups: g.groups.clone(),
        closed_groups: g.closed_groups.clone(),
        deleted_groups: g.deleted_groups.clone(),
        selection: p.selection.clone(),
        selection_anchors: p.selection_anchors.clone(),
        pin_choices: p.pin_choices.clone(),
        pin_sync: p.pin_sync.clone(),
        top_apps_merged: p.top_apps_merged.clone(),
        private_site_mutes: t.private_site_mutes.clone(),
        cleaned_tabs: p.cleaned_tabs.clone(),
        private_cleaned_tabs: p.private_cleaned_tabs.clone(),
        splits: app.get::<splits::State>().splits.clone(),
        history: app.get::<history::State>().history.clone(),
        settings: st.settings.clone(),
        settings_meta: st.settings_meta.clone(),
        ui: w.ui.clone(),
        window_ui: w.window_ui.clone(),
        find: w.find.clone(),
        peeks: app.get::<peek::State>().peeks.clone(),
        ..BrowserState::default()
    }
}

/// Writes each field of `next` that a tabs function can change and that differs from `app`.
pub fn scatter(app: &mut AppState, next: BrowserState) {
    macro_rules! put {
        ($m:ty, $($field:ident),+) => {
            $(if next.$field != app.get::<$m>().$field {
                app.get_mut::<$m>().$field = next.$field;
            })+
        };
    }
    put!(tabs::State, tabs, closed_tabs, private_site_mutes);
    put!(
        windows::State,
        windows,
        window_order,
        window_ui,
        find,
        closed_windows
    );
    put!(groups::State, groups);
    put!(splits::State, splits);
    put!(pins::State, selection, pin_choices, pin_sync);
    put!(settings::State, settings);
}

/// Runs `f` on the `BrowserState` of `app` and writes the result back.
pub fn with<R>(app: &mut AppState, f: impl FnOnce(&mut BrowserState) -> R) -> R {
    let mut s = gather(app);
    let out = f(&mut s);
    scatter(app, s);
    out
}
