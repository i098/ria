// Ported from ardia apps/browser/src/components/settings/panes/Advanced.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Command line and automation section of the Advanced pane (Advanced.tsx:139-271): the programs rows where the
//! platform has plugins, else the "ardia command" row, then the control pill toggle and the automation rules.
//!
//! Changes from Ardia:
//! - The server, the command install and the plugin programs come from the placeholders of [`super::placeholder`].
//! - A plugin's refused programs show in name order: a `HashMap` keeps no insertion order.
//! - The registry error ends "Reinstall Ria.": Ardia also names its site, ardia.dev.

use ria_state::app::State as InstallState;
use ria_state::app::describe_command_install;
use ria_state::plugins::{ProgramsState, ProgramsStateLinkedAdoption};
use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{El, col};

use super::automation_rules::automation_rule_rows;
use super::placeholder::{
    AdvancedSettings, ControlServer, ControlSource, PluginWithPrograms, ServerState,
    placeholder_advanced_settings, placeholder_control, placeholder_plugin_programs,
    relink_programs,
};
use super::{knob, note, section};
use crate::host::Host;
use crate::route::Route;
use crate::settings::form::{Row, group, setting_toggle};
use crate::settings::index::{SettingId, setting};
use crate::settings::plugins::plugin_list::can_relink;
use crate::ui::controls::{Push, Switch};
use crate::ui::theme::use_theme;

/// The note of a server that another DevTools port holds (Advanced.tsx:174, :229).
const EXTERNAL: &str = "This instance already has a DevTools port from the command line, so the setting leaves it alone.";

/// The note of the "ardia command" row when the server says nothing (Advanced.tsx:235).
const INSTALL_NOTE: &str = "Installs the ardia command and lets it open, read and act in every page you're signed \
                            in to. It stays on after you quit.";

/// `programsLine` (Advanced.tsx:28-39): the status line of a plugin's programs.
pub fn programs_line(programs: Option<&ProgramsState>) -> String {
    match programs {
        Some(ProgramsState::Linked {
            linked,
            refused,
            adoption,
            ..
        }) => {
            if !refused.is_empty() {
                let mut refused: Vec<_> = refused.iter().collect();
                refused.sort();
                return refused
                    .iter()
                    .map(|(name, reason)| format!("{name}: {reason}"))
                    .collect::<Vec<_>>()
                    .join("; ");
            }
            match adoption {
                Some(ProgramsStateLinkedAdoption::Retrying) => {
                    "Waiting for the old install to finish updating…".to_owned()
                }
                Some(ProgramsStateLinkedAdoption::Busy) => {
                    "The old install is busy updating. Try again in a moment.".to_owned()
                }
                Some(ProgramsStateLinkedAdoption::Failed) => {
                    "The old install couldn't be switched over to it.".to_owned()
                }
                None if linked.is_empty() => "Nothing on your PATH.".to_owned(),
                None => format!("On your PATH: {}", linked.join(", ")),
            }
        }
        Some(ProgramsState::Failed { reason, .. }) => format!("Not on your PATH: {reason}"),
        _ => "Putting it on your PATH…".to_owned(),
    }
}

/// The server note (Advanced.tsx:172-181, :226-235) without its last fallback.
fn server_note(on: bool, server: Option<&ControlServer>) -> Option<String> {
    let server = server?;
    if server.state == ServerState::External {
        return Some(EXTERNAL.to_owned());
    }
    if let Some(reason) = server.reason.as_ref().filter(|r| !r.is_empty()) {
        return Some(reason.clone());
    }
    if !on || server.state != ServerState::On {
        return None;
    }
    Some(match server.connections {
        0 => "On. Nothing is connected.".to_owned(),
        1 => "Connected now: 1 session.".to_owned(),
        n => format!("Connected now: {n} sessions."),
    })
}

/// `PluginProgramsRow` (Advanced.tsx:141-158). A press opens the plugin's page in Plugins.
fn plugin_programs_row<S: Host>(plugin: PluginWithPrograms) -> Option<El> {
    let failed = can_relink(plugin.programs.as_ref());
    let line = programs_line(plugin.programs.as_ref());
    let (opened, relinked) = (plugin.name.clone(), plugin.name);
    let mut row = Row::<S>::new()
        .title(plugin.title)
        .on_press(move |s: &mut S| {
            s.ui_mut().open(Route::SettingsPlugin {
                name: opened.clone(),
            });
        })
        .description(note(line, failed, true));
    if failed {
        row = row.child(
            Push::new("Try Again").build(&use_theme(), move |_: &mut S| relink_programs(&relinked)),
        );
    }
    row.build()
}

/// `ProgramControlRow` (Advanced.tsx:160-190).
fn program_control_row<S: Host>(on: bool, server: Option<&ControlServer>) -> Option<El> {
    let mut row = Row::<S>::new().anchor(SettingId::AdvancedProgramControl);
    if let Some(text) = server_note(on, server) {
        row = row.description(text);
    }
    row.child(
        Switch::new(on)
            .label(setting(SettingId::AdvancedProgramControl).title.clone())
            .build(&use_theme(), &knob("program-control"), |_: &mut S, on| {
                placeholder_control().set_program_control(on)
            }),
    )
    .build()
}

/// `ProgramsRows` (Advanced.tsx:192-215).
fn programs_rows<S: Host>(on: bool, server: Option<&ControlServer>) -> Vec<Option<El>> {
    let (plugins, registry_unreadable) = placeholder_plugin_programs();
    let about = if plugins.is_empty() {
        "None of your plugins add commands to your terminal."
    } else {
        "Commands your plugins put in your terminal."
    };
    let mut description = col().child(note(about, false, false));
    if registry_unreadable {
        description = description.child(note(
            "Ria's list of program names kept for its built-in plugins is missing or damaged, so no program goes \
             on PATH. Reinstall Ria.",
            true,
            true,
        ));
    }
    [
        program_control_row::<S>(on, server),
        Row::<S>::new()
            .anchor(SettingId::AdvancedPrograms)
            .description(description)
            .build(),
    ]
    .into_iter()
    .chain(plugins.into_iter().map(plugin_programs_row::<S>))
    .collect()
}

/// The `setOn` of the "ardia command" toggle (Advanced.tsx:236-239): turning it on installs the command when it is
/// missing or failed.
fn set_command_on(on: bool) {
    let control = placeholder_control();
    control.set_program_control(on);
    let install = control.install();
    if on
        && install.installing.is_none()
        && (install.installed_version.is_none() || install.error.is_some())
    {
        control.install_command();
    }
}

/// The "ardia command" row (Advanced.tsx:246-265).
fn command_row<S: Host>(
    on: bool,
    server: Option<&ControlServer>,
    install: &InstallState,
) -> Option<El> {
    let theme = use_theme();
    let failed = install.error.is_some() && install.installing.is_none();
    let note_text = server_note(on, server).unwrap_or_else(|| INSTALL_NOTE.to_owned());
    let mut description = col().child(note(note_text, false, false));
    if on || install.installed_version.is_some() || install.installing.is_some() || failed {
        description = description.child(note(describe_command_install(install), failed, true));
    }
    let mut row = Row::<S>::new()
        .anchor(SettingId::AdvancedArdiaCommand)
        .description(description);
    if failed && on {
        row = row.child(
            Push::new("Try Again")
                .build(&theme, |_: &mut S| placeholder_control().install_command()),
        );
    }
    if on && !failed && install.installed_version.is_some() && install.installing.is_none() {
        row = row.child(
            Push::new("Reinstall")
                .build(&theme, |_: &mut S| placeholder_control().install_command()),
        );
    }
    row.child(Switch::new(on).label("ardia command").build(
        &theme,
        &knob("ardia-command"),
        |_: &mut S, on| set_command_on(on),
    ))
    .build()
}

/// `CommandLineSection` (Advanced.tsx:217-271).
pub fn command_line_section<S: Host>() -> Vec<El> {
    let on = placeholder_advanced_settings().settings().cli_control;
    let control = placeholder_control();
    let server = control.server();
    let rows = if PLATFORM_FEATURES.plugins {
        programs_rows::<S>(on, server.as_ref())
    } else {
        vec![command_row::<S>(on, server.as_ref(), &control.install())]
    };
    let rows = rows
        .into_iter()
        .chain([setting_toggle::<S>(SettingId::AdvancedCompactCliPill, None)])
        .chain(automation_rule_rows::<S>());
    section::<S>("Command line and automation", group(None, rows))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn linked(linked: &[&str], refused: &[(&str, &str)]) -> ProgramsState {
        ProgramsState::Linked {
            hash: String::new(),
            linked: linked.iter().map(|s| s.to_string()).collect(),
            refused: refused
                .iter()
                .map(|(n, r)| (n.to_string(), r.to_string()))
                .collect::<HashMap<_, _>>(),
            bin_dir: String::new(),
            adoption: None,
        }
    }

    #[test]
    fn the_programs_line_names_refusals_before_the_linked_programs() {
        assert_eq!(
            programs_line(Some(&linked(&["ardia"], &[]))),
            "On your PATH: ardia"
        );
        assert_eq!(
            programs_line(Some(&linked(&[], &[]))),
            "Nothing on your PATH."
        );
        assert_eq!(
            programs_line(Some(&linked(&["x"], &[("b", "taken"), ("a", "bad name")]))),
            "a: bad name; b: taken"
        );
        assert_eq!(programs_line(None), "Putting it on your PATH…");
    }

    #[test]
    fn the_server_note_counts_sessions_only_while_on() {
        let server = ControlServer {
            state: ServerState::On,
            reason: None,
            connections: 2,
        };
        assert_eq!(
            server_note(true, Some(&server)).as_deref(),
            Some("Connected now: 2 sessions.")
        );
        assert_eq!(server_note(false, Some(&server)), None);
        let external = ControlServer {
            state: ServerState::External,
            ..server
        };
        assert_eq!(
            server_note(false, Some(&external)).as_deref(),
            Some(EXTERNAL)
        );
    }
}
