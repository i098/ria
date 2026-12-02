// Ported from ardia apps/browser/src/state/settings/cleanUpAfter.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the Tabs pane reads from stores that Ria does not have yet. Each item names the Ardia code that replaces it.
//!
//! - [`TabsSettingsSource`] and [`placeholder_tabs_settings`]: `useSettings` and `useTabLayout` of
//!   state/browser/hooks, and `updateSettings`, `chooseTabLayout`, `chooseSidebarSide`, `chooseScrollToolbar` of
//!   state/settings/actions. The placeholder shares the in-memory settings of the Settings form, so a
//!   `SettingToggle` and this pane see one copy. The tab layout is the `tabLayout` setting; Ardia also switches
//!   each open window.
//! - [`clean_up_choices`]: `cleanUpChoices` of state/settings/cleanUpAfter, ported whole.
//! - [`valid_custom_new_tab_url`]: `customNewTabUrl` of state/settings/settings, for a page that opens in a new tab.
//! - `durationMinutes` and `durationParts` of lib/time are `ria_state::shared::time`, already on main.
//!
//! `RIA_TABS_STATE` seeds the placeholders once, for a proof render: a comma list of `top`, `right`,
//! `minimalism`, `dark` and `light`. The scenes of the pane itself (`invalid-url`, `clean-up-sheet`,
//! `clean-up-error`) are read in `mod.rs`.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use ria_core::identity::telemetry_wire::js_number_to_string;
use ria_core::omnibox::omnibox::fixup_url;
use ria_core::url::app_urls::{AppUrlRoute, app_url_route};
use ria_state::settings::{Settings, SettingsAppearance, SettingsSidebarSide, SettingsTabLayout};
use ria_state::shared::legacy::from_legacy_url;
use ria_state::shared::time::duration_title;

use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};

/// Every setting the pane reads, the tab layout, and the writes it makes.
pub trait TabsSettingsSource {
    /// The settings, as `useSettings` gives them.
    fn settings(&self) -> Settings;
    /// `useTabLayout`: the layout of the window.
    fn tab_layout(&self) -> SettingsTabLayout;
    /// `updateSettings`: change the settings.
    fn update(&self, change: &mut dyn FnMut(&mut Settings));
}

/// The in-memory settings of the Settings form.
pub struct PlaceholderTabs;

impl TabsSettingsSource for PlaceholderTabs {
    fn settings(&self) -> Settings {
        seed_once();
        placeholder_settings()
    }
    fn tab_layout(&self) -> SettingsTabLayout {
        self.settings().tab_layout
    }
    fn update(&self, change: &mut dyn FnMut(&mut Settings)) {
        seed_once();
        update_placeholder_settings(change);
    }
}

/// The settings source of the pane; Ardia defaults until a write changes them.
pub fn placeholder_tabs_settings() -> PlaceholderTabs {
    PlaceholderTabs
}

/// `updateSettings` through the pane's source.
pub fn update_settings(change: impl FnOnce(&mut Settings)) {
    let mut change = Some(change);
    placeholder_tabs_settings().update(&mut |s| {
        if let Some(change) = change.take() {
            change(s);
        }
    });
}

/// `chooseTabLayout` (state/settings/actions.ts:46-51), without the switch of each open window.
pub fn choose_tab_layout(layout: SettingsTabLayout) {
    update_settings(|s| s.tab_layout = layout);
}

/// `chooseSidebarSide` (state/settings/actions.ts:60-62).
pub fn choose_sidebar_side(side: SettingsSidebarSide) {
    update_settings(|s| s.sidebar_side = side);
}

/// `chooseScrollToolbar` (state/settings/actions.ts:29-32), without the pick telemetry.
pub fn choose_scroll_toolbar(hides: bool) {
    update_settings(|s| s.hide_toolbar_while_scrolling = hides);
}

thread_local! {
    static SEEDED: Cell<bool> = const { Cell::new(false) };
    static INTERNED: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// Apply `RIA_TABS_STATE` once.
fn seed_once() {
    if SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let state = std::env::var("RIA_TABS_STATE").unwrap_or_default();
    update_placeholder_settings(|s| {
        for token in state.split(',').map(str::trim) {
            match token {
                "top" => s.tab_layout = SettingsTabLayout::Top,
                "right" => s.sidebar_side = SettingsSidebarSide::Right,
                "minimalism" => s.minimalism_mode = true,
                "dark" => s.appearance = SettingsAppearance::Dark,
                "light" => s.appearance = SettingsAppearance::Light,
                _ => {}
            }
        }
    });
}

/// The scene tokens of `RIA_TABS_STATE`.
pub fn scene() -> Vec<String> {
    std::env::var("RIA_TABS_STATE")
        .unwrap_or_default()
        .split(',')
        .map(|t| t.trim().to_owned())
        .collect()
}

/// `text` as a `&'static str`, leaked once for each distinct text.
// shortcut: leaks each distinct clean-up choice once because the kit `PopUp` takes static option text; drop it when `PopUp` takes owned text.
pub fn intern(text: &str) -> &'static str {
    INTERNED.with(|set| {
        let mut set = set.borrow_mut();
        if let Some(known) = set.get(text) {
            return *known;
        }
        let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
        set.insert(leaked);
        leaked
    })
}

/// `DAILY_CLEAN_UP_MINUTES` (cleanUpAfter.ts:8).
pub const DAILY_CLEAN_UP_MINUTES: f64 = 24.0 * 60.0;

/// `CLEAN_UP_PRESETS` (cleanUpAfter.ts:10-15).
const CLEAN_UP_PRESETS: [(f64, &str); 4] = [
    (12.0 * 60.0, "12 hours"),
    (24.0 * 60.0, "24 hours"),
    (7.0 * 24.0 * 60.0, "7 days"),
    (30.0 * 24.0 * 60.0, "30 days"),
];

/// `CUSTOM_CLEAN_UP` (cleanUpAfter.ts:17).
pub const CUSTOM_CLEAN_UP: &str = "custom";

/// `cleanUpChoices` (cleanUpAfter.ts:19-25): the presets and `minutes` in order as `(value, title)`, with
/// "Custom…" after the first preset.
pub fn clean_up_choices(minutes: f64) -> Vec<(String, String)> {
    let mut sorted: Vec<(f64, String)> = CLEAN_UP_PRESETS
        .iter()
        .map(|&(m, title)| (m, title.to_owned()))
        .collect();
    if !CLEAN_UP_PRESETS.iter().any(|&(m, _)| m == minutes) {
        sorted.push((minutes, duration_title(minutes)));
    }
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let custom = sorted
        .iter()
        .position(|&(m, _)| m == CLEAN_UP_PRESETS[0].0)
        .map_or(0, |i| i + 1);
    let mut choices: Vec<(String, String)> = sorted
        .into_iter()
        .map(|(m, title)| (js_number_to_string(m), title))
        .collect();
    choices.insert(custom, (CUSTOM_CLEAN_UP.to_owned(), "Custom…".to_owned()));
    choices
}

/// `customNewTabUrl` (state/settings/settings.ts:256-260) of a page-opening setting: whether `text` names a page
/// that a new tab can open.
pub fn valid_custom_new_tab_url(text: &str) -> bool {
    fixup_url(&from_legacy_url(text.trim())).is_some_and(|url| opens_as_new_tab(&url))
}

/// `opensAsNewTab` (state/settings/settings.ts:262).
fn opens_as_new_tab(url: &str) -> bool {
    let strip = |prefix: &str| {
        url.get(..prefix.len())
            .filter(|head| head.eq_ignore_ascii_case(prefix))
            .map(|_| &url[prefix.len()..])
    };
    // `/^https?:\/\/[^/?#]/i`
    let web = strip("https://")
        .or_else(|| strip("http://"))
        .and_then(|rest| rest.chars().next())
        .is_some_and(|c| !matches!(c, '/' | '?' | '#'));
    web || url == "about:blank" || matches!(app_url_route(url), Ok(Some(AppUrlRoute::Page(_))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(choices: &[(String, String)]) -> Vec<&str> {
        choices.iter().map(|(v, _)| v.as_str()).collect()
    }

    #[test]
    fn custom_follows_the_first_preset_and_an_own_value_sorts_in() {
        assert_eq!(
            values(&clean_up_choices(DAILY_CLEAN_UP_MINUTES)),
            ["720", "custom", "1440", "10080", "43200"]
        );
        let own = clean_up_choices(90.0);
        assert_eq!(
            values(&own),
            ["90", "720", "custom", "1440", "10080", "43200"]
        );
        assert_eq!(own[0].1, "90 minutes");
        assert_eq!(
            values(&clean_up_choices(2.0 * 1440.0)),
            ["720", "custom", "1440", "2880", "10080", "43200"]
        );
    }

    #[test]
    fn only_web_pages_and_blank_open_as_a_new_tab() {
        assert!(valid_custom_new_tab_url("  https://example.com/start "));
        assert!(!valid_custom_new_tab_url("ftp://example.com"));
        assert!(!opens_as_new_tab("https:///path"));
        assert!(opens_as_new_tab("HTTP://example.com"));
        assert!(opens_as_new_tab("about:blank"));
    }
}
