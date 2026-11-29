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

use ria_state::plugins::{PluginManifest, ProgramsState};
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

    let state_title = state_title(active, review);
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
        .and_then(|m| program_row::<S>(name, m));
    let commands_row = m
        .filter(|m| active && !m.programs.is_empty())
        .and_then(|m| commands_row::<S>(name, m, programs.as_ref()));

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
    page = page.children(gets_or_problems::<S>(name, m.is_some(), &listing.problems));

    page = page.children(group(
        None,
        [remove_row::<S>(name, listing.official == Some(true))],
    ));

    let intro = m.map(|m| m.description.as_str()).filter(|d| !d.is_empty());
    pane_sub_page(intro, page)
}

/// The title of the state row (Plugins.tsx:236).
fn state_title(active: bool, review: bool) -> &'static str {
    if active {
        "On"
    } else if review {
        "Changed since you turned it on"
    } else {
        "Off"
    }
}

/// "What it gets" for a plugin with a manifest, else its problems (Plugins.tsx:268-282).
fn gets_or_problems<S: Host>(name: &str, has_manifest: bool, problems: &[String]) -> Vec<El> {
    let (title, rows): (&str, Vec<Option<El>>) = if has_manifest {
        let lines = placeholder_plugins()
            .consent_lines(name)
            .into_iter()
            .map(|line| {
                Row::<S>::new()
                    .title(line.text)
                    .icon(row_icon(line.icon, 13.0))
                    .build()
            });
        ("What it gets", lines.collect())
    } else {
        let rows = problems
            .iter()
            .map(|p| Row::<S>::new().title(p.clone()).build());
        ("Problems", rows.collect())
    };
    SectionHeader::new()
        .title(title)
        .build::<S>()
        .into_iter()
        .chain(group(None, rows))
        .collect()
}

/// The row of a plugin's program or code, with Show Log and Restart (Plugins.tsx:242-249).
fn program_row<S: Host>(name: &str, m: &PluginManifest) -> Option<El> {
    let theme = use_theme();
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
}

/// The row of a plugin's commands, with Try Again when they can be linked again (Plugins.tsx:250-253).
fn commands_row<S: Host>(
    name: &str,
    m: &PluginManifest,
    programs: Option<&ProgramsState>,
) -> Option<El> {
    let row_title = if m.programs.len() == 1 {
        "Its command"
    } else {
        "Its commands"
    };
    let line = programs_text(programs).unwrap_or_else(|| {
        m.programs
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    });
    let mut row = Row::<S>::new().title(row_title).description(line);
    if can_relink(programs) {
        let relink = name.to_owned();
        row = row.child(
            Push::new("Try Again").build(&use_theme(), move |_: &mut S| {
                placeholder_plugins().relink(&relink)
            }),
        );
    }
    row.build()
}

/// The Remove row (Plugins.tsx:283-287).
fn remove_row<S: Host>(name: &str, official: bool) -> Option<El> {
    let remove_text = if official {
        "Removes its download and its commands on your PATH. Its data stays.".to_owned()
    } else {
        format!("Moves the plugin to the {}.", PLATFORM_TERMS.trash)
    };
    let removed = name.to_owned();
    Row::<S>::new()
        .title("Remove")
        .description(remove_text)
        .child(Push::new("Remove…").kind(PushKind::Destructive).build(
            &use_theme(),
            move |s: &mut S| {
                // `confirmRemove` (Plugins.tsx:218-220).
                if placeholder_plugins().remove(&removed) {
                    go_to_plugins(s, None);
                }
            },
        ))
        .build()
}
