// Ported from ardia apps/browser/src/components/settings/panes/Plugins.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginList`, `PluginRow` and the status texts that the list and the plugin page share.
//!
//! Changes from Ardia: the how-to text also shows with the `how` seed of `RIA_PLUGINS_STATE`, for a proof render.

use ria_state::plugins::{PluginListing, PluginManifest, ProcessState, ProgramsState};
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{El, col, el};

use super::official_plugins::{official_plugins_section, plugins_below_official};
use super::placeholder::{PluginSource, UNSAVED, placeholder_plugins, seeded};
use super::{PluginsUi, go_to_plugins, knob, set_on, ui_mut};
use crate::host::Host;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::SettingId;
use crate::ui::controls::{Lit, Push, Switch, TextButton, TextLook};
use crate::ui::primitives::symbol;
use crate::ui::theme::{WeightName, use_theme};

thread_local! {
    static HOW_LIT: Lit = Lit::new(false);
}

/// `PluginList` (Plugins.tsx:52-70).
pub fn plugin_list<S: Host>(ui: &PluginsUi) -> El {
    let theme = use_theme();
    let order = plugins_below_official();
    let show_folder = Push::new(format!("Show in {}", PLATFORM_TERMS.file_manager))
        .build(&theme, |_: &mut S| placeholder_plugins().show_folder());
    let rows: Vec<Option<El>> = if order.is_empty() {
        vec![none_yet::<S>(ui.how || seeded("how"))]
    } else {
        order.iter().map(|name| plugin_row::<S>(name)).collect()
    };
    col()
        .children(official_plugins_section::<S>(ui))
        .children(
            SectionHeader::new()
                .anchor(SettingId::PluginsPlugins)
                .action(show_folder)
                .build::<S>(),
        )
        .children(group(Some(SettingId::PluginsPlugins), rows))
}

/// The empty row: "None yet", and the how-to text once "How to add one" is pressed (Plugins.tsx:60-66).
fn none_yet<S: Host>(how: bool) -> Option<El> {
    let mut row = Row::<S>::new().title("None yet");
    if how {
        row = row.description(format!(
            "Put a plugin's folder in {}, or run ardia plugins install <folder>.",
            placeholder_plugins().folder_path()
        ));
    } else {
        let theme = use_theme();
        let button = HOW_LIT.with(|lit| {
            TextButton::new("How to add one")
                .look(TextLook::Link)
                .build(&theme, lit, |s: &mut S| ui_mut(s).how = true)
        });
        row = row.child(button);
    }
    row.build()
}

/// `processText` (Plugins.tsx:72-80).
pub fn process_text(process: Option<&ProcessState>, on_demand: bool) -> Option<String> {
    let ready = || on_demand.then(|| "Ready (on demand)".to_owned());
    let Some(process) = process else {
        return ready();
    };
    Some(match process {
        ProcessState::Running { .. } => "Running".to_owned(),
        ProcessState::Starting { .. } => "Starting…".to_owned(),
        ProcessState::Waiting { failures, .. } => {
            let crashes = if failures.0 == 1.0 {
                "a crash".to_owned()
            } else {
                format!("{} crashes", failures.0)
            };
            format!("Restarting after {crashes}…")
        }
        ProcessState::Crashed { reason } => {
            format!("Its program crashed ({reason}) and was stopped")
        }
        ProcessState::Failed { reason } => format!("Its program couldn't start: {reason}"),
        ProcessState::Exited => {
            return ready().or_else(|| Some("Its program finished".to_owned()));
        }
    })
}

/// `programsText` (Plugins.tsx:82-89).
pub fn programs_text(programs: Option<&ProgramsState>) -> Option<String> {
    match programs? {
        ProgramsState::Linking { .. } => Some("Putting its commands on PATH…".to_owned()),
        ProgramsState::Failed { reason, .. } => {
            Some(format!("Its commands couldn't go on PATH: {reason}"))
        }
        ProgramsState::Linked {
            refused,
            linked,
            bin_dir,
            ..
        } => {
            if !refused.is_empty() {
                let mut reasons: Vec<&str> = refused.values().map(String::as_str).collect();
                reasons.sort_unstable();
                return Some(reasons.join("; "));
            }
            (!linked.is_empty()).then(|| format!("{} is on PATH ({bin_dir})", linked.join(", ")))
        }
    }
}

/// `canRelink` (state/plugins/programs.ts:113-114).
pub fn can_relink(programs: Option<&ProgramsState>) -> bool {
    match programs {
        Some(ProgramsState::Failed { .. }) => true,
        Some(ProgramsState::Linked {
            refused, adoption, ..
        }) => {
            !refused.is_empty()
                || adoption
                    .is_some_and(|a| a != ria_state::plugins::ProgramsStateLinkedAdoption::Retrying)
        }
        _ => false,
    }
}

/// `originText` (Plugins.tsx:91-94).
pub fn origin_text(listing: Option<&PluginListing>) -> Option<String> {
    let listing = listing?;
    if listing.ignores_user_folder == Some(true) {
        return Some(format!(
            "Official (the folder of the same name in {} is ignored)",
            placeholder_plugins().folder_path()
        ));
    }
    (listing.official == Some(true)).then(|| "Official".to_owned())
}

/// What `statusOf` reads of a plugin (Plugins.tsx:96).
pub struct Status<'a> {
    pub manifest: Option<&'a PluginManifest>,
    pub problems: &'a [String],
    pub active: bool,
    pub review: bool,
    pub process: Option<&'a ProcessState>,
    pub unsaved: bool,
}

/// `statusOf` (Plugins.tsx:96-102). `describe` puts the manifest's description first.
pub fn status_of(status: &Status, describe: bool) -> String {
    let Some(m) = status.manifest else {
        let problems = status
            .problems
            .iter()
            .take(2)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        return if problems.is_empty() {
            "This plugin can't load".to_owned()
        } else {
            problems
        };
    };
    if status.unsaved && !status.active {
        return UNSAVED.to_owned();
    }
    if status.review {
        return "Its plugin.json changed. Review it to turn it back on.".to_owned();
    }
    let running = status
        .active
        .then(|| process_text(status.process, m.main.is_some()))
        .flatten();
    [describe.then(|| m.description.clone()), running]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Join the shown parts with " · ", as `[...].filter(Boolean).join(" · ")`.
pub fn joined(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A plugin's toggle (Plugins.tsx:129, :242): off and disabled with no manifest; asks first while off.
pub fn plugin_toggle<S: Host>(
    name: &str,
    title: &str,
    active: bool,
    has_manifest: bool,
    on_with: bool,
) -> El {
    let mut switch = Switch::new(active)
        .disabled(!has_manifest)
        .label(format!("Turn on {title}"));
    if !active {
        switch = switch.asks_first();
    }
    let name = name.to_owned();
    switch.build(
        &use_theme(),
        &knob(&format!("plugin:{name}")),
        move |s: &mut S, on| set_on(s, &name, on || on_with),
    )
}

/// The symbol of a plugin row or a consent line, in an 18-point box (`ICON`, Plugins.tsx:294).
pub fn row_icon(name: &str, size: f32) -> El {
    let theme = use_theme();
    el().size(18.0, 18.0)
        .center()
        .child(symbol(name, size, WeightName::Regular, theme.roles.icon))
}

/// `PluginRow` (Plugins.tsx:113-131).
fn plugin_row<S: Host>(name: &str) -> Option<El> {
    let plugins = placeholder_plugins();
    let listing = plugins.listing(name);
    let active = plugins.active(name);
    let review = plugins.needs_review(name);
    let process = plugins.process(name);
    let m = listing.as_ref().and_then(|l| l.manifest.as_ref());
    let status = Status {
        manifest: m,
        problems: listing.as_ref().map_or(&[][..], |l| l.problems.as_slice()),
        active,
        review,
        process: process.as_ref(),
        unsaved: plugins.unsaved(name),
    };
    let title = match m {
        Some(m) => match &m.version {
            Some(v) => format!("{} {v}", m.title),
            None => m.title.clone(),
        },
        None => name.to_owned(),
    };
    let icon = m
        .and_then(|m| {
            m.icon
                .clone()
                .or_else(|| m.page.as_ref().map(|p| p.icon.clone()))
        })
        .unwrap_or_else(|| "puzzlepiece".to_owned());
    let press = name.to_owned();
    Row::<S>::new()
        .title(title)
        .description(joined([
            origin_text(listing.as_ref()),
            Some(status_of(&status, true)),
        ]))
        .icon(row_icon(&icon, 14.0))
        .on_press(move |s: &mut S| go_to_plugins(s, Some(&press)))
        .child(plugin_toggle::<S>(
            name,
            m.map_or(name, |m| m.title.as_str()),
            active,
            m.is_some(),
            plugins.enabled(name) && review,
        ))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_state::kernel::Number;

    #[test]
    fn process_text_names_the_crashes() {
        let waiting = |n| ProcessState::Waiting {
            until: Number(0.0),
            failures: Number(n),
        };
        assert_eq!(
            process_text(Some(&waiting(1.0)), false).unwrap(),
            "Restarting after a crash…"
        );
        assert_eq!(
            process_text(Some(&waiting(3.0)), false).unwrap(),
            "Restarting after 3 crashes…"
        );
        assert_eq!(process_text(None, true).unwrap(), "Ready (on demand)");
        assert_eq!(process_text(None, false), None);
        assert_eq!(
            process_text(Some(&ProcessState::Exited), false).unwrap(),
            "Its program finished"
        );
    }

    #[test]
    fn a_plugin_without_a_manifest_shows_its_first_two_problems() {
        let problems = ["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let status = Status {
            manifest: None,
            problems: &problems,
            active: false,
            review: false,
            process: None,
            unsaved: false,
        };
        assert_eq!(status_of(&status, true), "a; b");
    }
}
