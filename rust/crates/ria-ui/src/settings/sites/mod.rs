// Ported from ardia apps/browser/src/components/settings/panes/SiteSettings.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Site settings pages of Settings › Profiles (issue #280): the sites list ([`sites_page`], route
//! `settings-sites`) and one site ([`site_page`], route `settings-site=<origin>`), over the placeholder store
//! ([`placeholder`]).
//!
//! Changes from Ardia:
//! - The pages draw in the window's page or overlay layer on the Settings window colour, until the Settings window
//!   hosts them.
//! - A site row opens `Route::SettingsSite`, not the `site:<origin>` detail of the Settings window.
//! - The store is synchronous, so a write shows at once with no reload, and the sites list never shows its blank
//!   loading row except in the `loading` scene.
//! - `RIA_SITE_SETTINGS_SCENE` (see [`placeholder::PlaceholderSites::for_scene`]) chooses the state at launch, for
//!   the proof screenshots; `cleared` also presses Clear Site Data on the site that shows first.

pub mod placeholder;
pub mod site_page;
pub mod sites_page;

use std::cell::Cell;

use rune::{Cx, El, ScrollSpec, col};

use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::route::Route;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{use_selected_profile, use_settings_colors, with_settings_pane};
use crate::settings::index::SettingsPane;
use crate::ui::theme::{space, use_theme};

thread_local! {
    /// The `cleared` scene pressed Clear Site Data.
    static SCENE_DONE: Cell<bool> = const { Cell::new(false) };
}

/// `siteLabel` (SiteSettings.tsx:54): the origin without `http://` or `https://`.
pub fn site_label(origin: &str) -> &str {
    origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .unwrap_or(origin)
}

/// `percent` (SiteSettings.tsx:55): `1.25` is `125%`.
pub fn percent(level: f64) -> String {
    format!("{}%", (level * 100.0).round())
}

/// `Favicon` of `url` at `size` points.
fn site_favicon(url: &str, size: f32) -> El {
    let mut props = FaviconProps::new(url);
    props.size = size;
    favicon(&*PlaceholderFavicons::themed(use_theme().dark), &props)
}

/// The screen of `settings-sites` and `settings-site`: the site page while `Route::SettingsSite` is the page that
/// shows, else the sites list, at the width of a Settings pane.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let origin = match state.ui().router.current() {
        Route::SettingsSite { origin } => Some(origin),
        _ => None,
    };
    if let Some(origin) = &origin
        && placeholder::scene() == "cleared"
        && !SCENE_DONE.replace(true)
    {
        site_page::clear_site_data(&use_selected_profile(None), origin);
    }
    let page = with_settings_pane(SettingsPane::Profiles, || match &origin {
        Some(origin) => site_page::site_page::<S>(origin),
        None => sites_page::sites_page::<S>(),
    });
    let column = col()
        .w_full()
        .max_w(settings_layout::PANE_MAX_WIDTH)
        .px(space::XXXL)
        .child(page);
    col()
        .key("settings-sites")
        .w_full()
        .h_full()
        .items_center()
        .pb(settings_layout::PANE_BOTTOM)
        .fill(use_settings_colors().window_fill)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(column)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_drop_the_scheme_and_percents_round() {
        assert_eq!(site_label("https://github.com"), "github.com");
        assert_eq!(site_label("http://localhost:3000"), "localhost:3000");
        assert_eq!(site_label("file:///tmp"), "file:///tmp");
        assert_eq!(percent(1.25), "125%");
        assert_eq!(percent(0.9), "90%");
        assert_eq!(percent(1.1), "110%");
    }
}
