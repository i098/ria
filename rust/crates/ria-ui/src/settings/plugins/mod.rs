// Ported from ardia apps/browser/src/components/settings/panes/Plugins.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings Plugins pane (issue #277): the screens of the routes `settings-plugins` and `settings-plugin=<name>`.
//!
//! Changes from Ardia:
//! - Until the Settings window draws its panes, each route draws the pane alone on the Settings window fill, in the
//!   theme of the Appearance setting (`RIA_APPEARANCE_STATE=dark` shows dark mode).
//! - The place is the Settings window's nav: a row press goes to the plugin's page there, as
//!   `goToSettingsPane("plugins", null, name)` does. `settings-plugin=<name>` opens the page of `name` until the nav
//!   goes to the Plugins pane.
//! - The `useState` of `PluginList`, the value rows and `FirstCommand` is [`PluginsUi`] on the host state.
//! - The consent sheet, the remove confirm and the plugin log belong to their owners: a request opens the consent
//!   sheet through [`crate::plugins::consent::ask`]; remove and the log go to the placeholder store.

pub mod official_plugins;
pub mod password_manager_plugin;
pub mod placeholder;
pub mod plugin_list;
pub mod plugin_page;
pub mod value_rows;

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use ria_state::settings::SettingsAppearance;
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{Cx, El, ScrollSpec, TextEdit, col};

use crate::host::Host;
use crate::plugins::consent::ask;
use crate::plugins::consent::fixture::ConsentOwner;
use crate::settings::appearance::placeholder::{
    AppearanceSettingsSource, placeholder_appearance_settings,
};
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{
    Row, SectionHeader, begin_frame, group, use_settings_colors, with_settings_pane,
};
use crate::settings::index::{SettingId, SettingsPane};
use crate::ui::controls::Knob;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};
use placeholder::{PluginSource, placeholder_plugins, plugins_available};

/// The pane's own state: the `useState` of `PluginList`, the value rows and `FirstCommand`.
#[derive(Clone, Default)]
pub struct PluginsUi {
    /// `how` of `PluginList`: the how-to text shows.
    pub how: bool,
    /// The text of each edited field, keyed `<plugin>:<row>`; a field with none shows its saved value.
    pub drafts: HashMap<String, TextEdit>,
    /// The failure of each secret row's last write, keyed as the drafts.
    pub secret_problems: HashMap<String, String>,
    /// When the first command was copied (`FirstCommand`'s `copied`).
    pub copied: Option<Instant>,
}

thread_local! {
    static KNOBS: RefCell<HashMap<String, Knob>> = RefCell::new(HashMap::new());
}

/// The knob of the toggle `key`, kept across frames so that the toggle slides (kit A-019).
fn knob(key: &str) -> Knob {
    KNOBS.with(|k| k.borrow_mut().entry(key.to_owned()).or_default().clone())
}

fn ui_mut<S: Host>(s: &mut S) -> &mut PluginsUi {
    &mut s.ui_mut().plugins_pane
}

/// `goToSettingsPane("plugins", null, detail)`.
fn go_to_plugins<S: Host>(s: &mut S, detail: Option<&str>) {
    s.ui_mut()
        .settings
        .nav
        .go_to(SettingsPane::Plugins, None, detail.map(str::to_owned));
}

/// `setOn` (Plugins.tsx:104-111): turn on an approved plugin, else ask for approval in the consent sheet; or turn it
/// off.
fn set_on<S: Host>(s: &mut S, name: &str, on: bool) {
    let plugins = placeholder_plugins();
    if !on {
        plugins.disable(name);
    } else if !plugins.enable(name) {
        plugins.request_consent(name);
        ask(s, ConsentOwner::Settings);
    }
}

/// `PluginsPane` (Plugins.tsx:36-39): the list, or the page of the place's detail.
pub fn plugins_pane<S: Host>(ui: &PluginsUi, detail: Option<&str>) -> El {
    if !plugins_available() {
        return unavailable_page::<S>();
    }
    match detail {
        Some(name) => plugin_page::plugin_page::<S>(ui, name),
        None => plugin_list::plugin_list::<S>(ui),
    }
}

/// `UnavailablePage` (Plugins.tsx:41-50).
fn unavailable_page<S: Host>() -> El {
    let row = Row::<S>::new()
        .title("Plugins aren't here yet")
        .description(format!(
            "Plugins aren't available on {} yet.",
            PLATFORM_TERMS.os
        ))
        .build();
    col()
        .children(
            SectionHeader::new()
                .anchor(SettingId::PluginsPlugins)
                .build::<S>(),
        )
        .children(group(None, [row]))
}

/// The screen of the route `settings-plugins`: the list, or the page that the Settings nav holds.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let place = &state.ui().settings.nav.place;
    let detail = (place.pane == SettingsPane::Plugins)
        .then(|| place.detail.clone())
        .flatten();
    framed(state, detail.as_deref(), cx)
}

/// The screen of the route `settings-plugin=<name>`: the page of `name`, until the Settings nav goes to the pane.
pub fn page_view<S: Host>(state: &S, name: &str, cx: &mut Cx<S>) -> El {
    let place = &state.ui().settings.nav.place;
    if place.pane == SettingsPane::Plugins {
        let detail = place.detail.clone();
        return framed(state, detail.as_deref(), cx);
    }
    framed(state, Some(name), cx)
}

/// The pane in the pane column of the Settings window, on its fill and in the theme of the Appearance setting.
fn framed<S: Host>(state: &S, detail: Option<&str>, cx: &mut Cx<S>) -> El {
    let dark = match placeholder_appearance_settings().settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    let ui = &state.ui().plugins_pane;
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Plugins, || {
            col()
                .key("settings-plugins")
                .w_full()
                .h_full()
                .fill(use_settings_colors().window_fill)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .key(format!("plugins:{}", detail.unwrap_or("")))
                        .w_full()
                        .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                        .padding(space::XXL)
                        .pb(settings_layout::PANE_BOTTOM)
                        .child(plugins_pane::<S>(ui, detail)),
                )
        })
    })
}
