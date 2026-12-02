// Ported from ardia apps/browser/src/components/settings/panes/Automations.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings Automations pane (issue #294) and the screen of the route `settings-automations`.
//!
//! Changes from Ardia:
//! - Until the Settings window draws panes, the route draws the pane alone on the Settings window fill, as the
//!   Tabs route does. The `appearance` setting picks the theme; the `dark` scene forces dark.
//! - The pane's `useState` values live in [`AutomationsUi`], a field of [`crate::host::Ui`].
//! - `RIA_AUTOMATIONS_STATE` launches a state of the pane (see [`placeholder::scene`]).

pub mod calendar;
pub mod link_routing;
pub mod live_folders;
pub mod placeholder;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use ria_state::air_traffic::SourceApp;
use ria_state::settings::SettingsAppearance;
use rune::{Cx, El, ScrollSpec, TextEdit, col};

use crate::host::Host;
use crate::settings::form::placeholder::placeholder_settings;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{begin_frame, use_settings_colors, with_settings_pane};
use crate::settings::index::SettingsPane;
use crate::ui::controls::{Knob, Lit, Switch};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};

#[derive(Clone)]
/// The pane's own state: the test link and the profile of "Apps that open links".
pub struct AutomationsUi {
    /// The test link's text (LinkRoutingSection.tsx:217).
    pub typed: TextEdit,
    /// The test link's app; `None` is "An unknown app" (LinkRoutingSection.tsx:218).
    pub test_app: Option<SourceApp>,
    /// The profile that "Apps that open links" shows; `None` is the place's profile (LinkRoutingSection.tsx:242).
    pub app_links_profile: Option<String>,
}

impl Default for AutomationsUi {
    /// Empty, or with a link that the Slack rule catches in the `test-link` scene.
    fn default() -> Self {
        let test = placeholder::scene().iter().any(|t| t == "test-link");
        AutomationsUi {
            typed: TextEdit::new(if test { "github.com/ardia" } else { "" }),
            test_app: test.then(|| SourceApp {
                bundle_id: Some("com.tinyspeck.slackmacgap".to_owned()),
                name: "Slack".to_owned(),
            }),
            app_links_profile: None,
        }
    }
}

thread_local! {
    static SCENE_APPLIED: Cell<bool> = const { Cell::new(false) };
    static KNOBS: RefCell<HashMap<String, Knob>> = RefCell::new(HashMap::new());
    static LITS: RefCell<HashMap<String, Lit>> = RefCell::new(HashMap::new());
}

/// The switch knob of `key`, kept across frames.
pub(crate) fn knob(key: &str) -> Knob {
    KNOBS.with(|k| k.borrow_mut().entry(key.to_owned()).or_default().clone())
}

/// The hover handle of the icon button `key`, kept across frames.
pub(crate) fn lit(key: &str) -> Lit {
    LITS.with(|l| l.borrow_mut().entry(key.to_owned()).or_default().clone())
}

/// A `Toggle` (kit switch) with `label` as its accessibility label.
pub(crate) fn toggle<S: 'static>(
    knob: &Knob,
    value: bool,
    label: &str,
    on_change: impl Fn(&mut S, bool) + 'static,
) -> El {
    Switch::new(value)
        .label(label)
        .build(&use_theme(), knob, on_change)
}

/// `AutomationsPane` (Automations.tsx:7-15): Calendar, Live folders and Link routing for the place's profile.
pub fn automations_pane<S: Host>(ui: &AutomationsUi, profile_id: Option<&str>) -> El {
    col()
        .w_full()
        .children(calendar::calendar_section::<S>())
        .child(live_folders::live_folders_section::<S>())
        .child(link_routing::link_routing_section::<S>(ui, profile_id))
}

/// The screen of the route `settings-automations`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let scene = placeholder::scene();
    if !SCENE_APPLIED.replace(true) {
        placeholder::apply_scene(&scene);
    }
    let dark = scene.iter().any(|t| t == "dark")
        || match placeholder_settings().appearance {
            SettingsAppearance::Auto => cx.system_dark(),
            SettingsAppearance::Light => false,
            SettingsAppearance::Dark => true,
        };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    let ui = &state.ui().automations;
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Automations, || {
            col()
                .key("settings-automations")
                .w_full()
                .h_full()
                .fill(use_settings_colors().window_fill)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .w_full()
                        .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                        .padding(space::XXL)
                        .pb(settings_layout::PANE_BOTTOM)
                        .child(automations_pane::<S>(ui, None)),
                )
        })
    })
}
