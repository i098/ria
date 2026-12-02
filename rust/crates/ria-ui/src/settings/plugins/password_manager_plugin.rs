// Ported from ardia apps/browser/src/components/settings/panes/PasswordManagerPlugin.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PasswordManagerDetails`: the profiles that use a password manager plugin, and the way to the Profiles pane.
//!
//! Changes from Ardia: `goToSettingsPane("profiles", null)` is `open_settings`, which also opens the Settings window
//! while the pane draws alone on its route.

use rune::El;

use super::placeholder::profiles_using;
use crate::host::Host;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::SettingsPane;
use crate::settings::window::nav::open_settings;
use crate::ui::controls::Push;
use crate::ui::theme::use_theme;

/// `PasswordManagerDetails` (PasswordManagerPlugin.tsx:7-19).
pub fn password_manager_details<S: Host>(name: &str) -> Vec<El> {
    let using = profiles_using(name);
    let description = if using.is_empty() {
        "No profile uses it yet. Pick it in Settings › Profiles › Passwords.".to_owned()
    } else {
        format!("Used in {}.", using.join(", "))
    };
    let profiles = Push::new("Profiles…").build(&use_theme(), |s: &mut S| {
        open_settings(s.ui_mut(), Some(SettingsPane::Profiles), None, None);
    });
    let row = Row::<S>::new()
        .title("Profiles")
        .description(description)
        .child(profiles)
        .build();
    SectionHeader::new()
        .title("Password manager")
        .build::<S>()
        .into_iter()
        .chain(group(None, [row]))
        .collect()
}
