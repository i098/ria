// Ported from ardia apps/browser/src/components/settings/panes/Plugins.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginPage` (Plugins.tsx:222-291): one plugin's state, program, commands, settings, password manager, what it
//! gets or its problems, and Remove.
//!
//! Changes from Ardia:
//! - "What it gets" lists the placeholder store's consent lines (`PluginSource::consent_lines`).
//! - Remove goes to the plugins owner's confirm (`removePluginAfterConfirm`); the placeholder store removes at once,
//!   and the pane goes back to the list.

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{El, col, el};

use super::password_manager_plugin::password_manager_details;
use super::placeholder::{PluginSource, placeholder_plugins};
use super::plugin_list::{
    Status, can_relink, joined, origin_text, plugin_toggle, programs_text, row_icon, status_of,
};
use super::value_rows::value_row;
use super::{PluginsUi, go_to_plugins};
use crate::host::Host;
use crate::settings::form::{Row, SectionHeader, group, pane_sub_page};
use crate::ui::controls::{Push, PushKind};
use crate::ui::theme::use_theme;

/// `PluginPage` (Plugins.tsx:222-291).
pub fn plugin_page<S: Host>(ui: &PluginsUi, name: &str) -> El {
    let theme = use_theme();
    let plugins = placeholder_plugins();
    let Some(listing) = plugins.listing(name) else {
        return pane_sub_page(Some("This plugin isn't installed any more."), el());
    };
    let active = plugins.active(name);
    let review = plugins.needs_review(name);
    let process = plugins.process(name);
    let programs = plugins.programs(name);
    let m = listing.manifest.as_ref();
    let status = Status {
        manifest: m,
        problems: &listing.problems,
        active,
        review,
        process: process.as_ref(),
        unsaved: plugins.unsaved(name),
    };
    let title = m.map_or(name, |m| m.title.as_str());

    let state_title = if active {
        "On"
    } else if review {
        "Changed since you turned it on"
    } else {
        "Off"
    };
    let mut state_row = Row::<S>::new().title(state_title).child(plugin_toggle::<S>(
        name,
        title,
        active,
        m.is_some(),
        false,
    ));
    let state_text = joined([origin_text(Some(&listing)), Some(status_of(&status, false))]);
    if !state_text.is_empty() {
        state_row = state_row.description(state_text);
    }

    let program_row = m
        .filter(|m| active && (m.process.is_some() || (m.main.is_some() && process.is_some())))
        .and_then(|m| {
            let (row_title, line) = match &m.process {
                Some(p) => ("Its program", p.run.join(" ")),
                None => (
                    "Its code",
                    m.main
                        .as_ref()
                        .map(|main| main.entry.clone())
                        .unwrap_or_default(),
                ),
            };
            let (log, restart) = (name.to_owned(), name.to_owned());
            Row::<S>::new()
                .title(row_title)
                .description(line)
                .child(Push::new("Show Log").build(&theme, move |_: &mut S| {
                    placeholder_plugins().show_log(&log)
                }))
                .child(Push::new("Restart").build(&theme, move |_: &mut S| {
                    placeholder_plugins().restart(&restart)
                }))
                .build()
        });

    let commands_row = m
        .filter(|m| active && !m.programs.is_empty())
        .and_then(|m| {
            let row_title = if m.programs.len() == 1 {
                "Its command"
            } else {
                "Its commands"
            };
            let line = programs_text(programs.as_ref()).unwrap_or_else(|| {
                m.programs
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            let mut row = Row::<S>::new().title(row_title).description(line);
            if can_relink(programs.as_ref()) {
                let relink = name.to_owned();
                row = row.child(Push::new("Try Again").build(&theme, move |_: &mut S| {
                    placeholder_plugins().relink(&relink)
                }));
            }
            row.build()
        });

    let mut page = col().children(group(None, [state_row.build(), program_row, commands_row]));

    if let Some(m) = m.filter(|m| active && !m.settings.rows.is_empty()) {
        let values = plugins.values(name);
        page = page
            .children(SectionHeader::new().title("Settings").build::<S>())
            .children(group(
                None,
                m.settings
                    .rows
                    .iter()
                    .map(|row| value_row::<S>(ui, name, row, &values)),
            ));
    }
    if m.is_some_and(|m| m.password_manager.is_some()) && active {
        page = page.children(password_manager_details::<S>(name));
    }
    if m.is_some() {
        let lines = plugins.consent_lines(name).into_iter().map(|line| {
            Row::<S>::new()
                .title(line.text)
                .icon(row_icon(line.icon, 13.0))
                .build()
        });
        page = page
            .children(SectionHeader::new().title("What it gets").build::<S>())
            .children(group(None, lines));
    } else {
        page = page
            .children(SectionHeader::new().title("Problems").build::<S>())
            .children(group(
                None,
                listing
                    .problems
                    .iter()
                    .map(|p| Row::<S>::new().title(p.clone()).build()),
            ));
    }

    let remove_text = if listing.official == Some(true) {
        "Removes its download and its commands on your PATH. Its data stays.".to_owned()
    } else {
        format!("Moves the plugin to the {}.", PLATFORM_TERMS.trash)
    };
    let removed = name.to_owned();
    let remove = Row::<S>::new()
        .title("Remove")
        .description(remove_text)
        .child(
            Push::new("Remove…")
                .kind(PushKind::Destructive)
                .build(&theme, move |s: &mut S| {
                    // `confirmRemove` (Plugins.tsx:218-220).
                    if placeholder_plugins().remove(&removed) {
                        go_to_plugins(s, None);
                    }
                }),
        )
        .build();
    page = page.children(group(None, [remove]));

    let intro = m.map(|m| m.description.as_str()).filter(|d| !d.is_empty());
    pane_sub_page(intro, page)
}
