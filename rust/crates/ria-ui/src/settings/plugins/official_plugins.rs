// Ported from ardia apps/browser/src/components/settings/panes/OfficialPlugins.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports state/plugins/officialView.ts.

//! The Official plugins section of the Plugins pane: one row per official plugin, its install states and the first
//! command chip.
//!
//! Changes from Ardia:
//! - `useInstall`'s attempt comes from the placeholder store ([`PluginSource::attempt`]); the download progress
//!   (`useOfficialFetch`), the older-install line (`useLegacyInstalls`) and the telemetry counts are not built.
//! - "Copied" shows for 2 s after the press; the label turns back on the next frame drawn after that.

use std::time::{Duration, Instant};

use ria_state::plugins::{
    OfficialPlugin, OfficialPluginState, ProgramsState, ProgramsStateLinkedAdoption,
};
use rune::{El, Tx, col, el, row, text};

use super::placeholder::{OfficialAttempt, PluginSource, placeholder_plugins};
use super::{PluginsUi, go_to_plugins, ui_mut};
use crate::host::Host;
use crate::plugins::consent::ask;
use crate::plugins::consent::fixture::ConsentOwner;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::{SettingId, find_setting};
use crate::ui::controls::Push;
use crate::ui::primitives::{Content, IconTile, Text, TileSize, spinner};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, font, use_theme, with_mono};

/// `COPIED_FOR_MS` (OfficialPlugins.tsx:17).
const COPIED_FOR: Duration = Duration::from_millis(2000);

/// The note beside an official plugin's title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficialNote {
    Installed,
    ComingSoon,
}

/// The button of an official plugin's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficialAction {
    Install,
    Again,
    Update,
}

/// `OfficialView` (officialView.ts:11-20).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfficialView {
    pub shown: bool,
    pub note: Option<OfficialNote>,
    pub status: Option<String>,
    pub failed: bool,
    pub busy: bool,
    pub action: Option<OfficialAction>,
    pub opens: bool,
    pub first_command: Option<String>,
}

/// `installedLabel` (officialView.ts:22).
pub fn installed_label(plugin: &OfficialPlugin) -> String {
    match &plugin.version {
        Some(version) => format!("Installed · {version}"),
        None => "Installed".to_owned(),
    }
}

/// `officialTitle` (officialView.ts).
pub fn official_title(plugin: &OfficialPlugin) -> &str {
    if plugin.title.is_empty() {
        &plugin.name
    } else {
        &plugin.title
    }
}

/// `officialInSettings` (officialView.ts): the plugin shows in Settings.
fn in_settings(plugin: &OfficialPlugin) -> bool {
    plugin.state != OfficialPluginState::Unsupported
}

fn failed_with(base: OfficialView, status: String, action: OfficialAction) -> OfficialView {
    OfficialView {
        status: Some(status),
        failed: true,
        action: Some(action),
        ..base
    }
}

fn busy_with(base: OfficialView, status: &str) -> OfficialView {
    OfficialView {
        status: Some(status.to_owned()),
        busy: true,
        ..base
    }
}

/// `installedView` (officialView.ts:31-50).
fn installed_view(
    plugin: &OfficialPlugin,
    programs: Option<&ProgramsState>,
    attempt: Option<&OfficialAttempt>,
) -> OfficialView {
    let base = OfficialView {
        shown: true,
        note: Some(OfficialNote::Installed),
        opens: true,
        ..OfficialView::default()
    };
    if matches!(attempt, Some(OfficialAttempt::Installing))
        || matches!(programs, Some(ProgramsState::Linking { .. }))
    {
        return busy_with(base, "Installing…");
    }
    if let Some(ProgramsState::Failed { reason, .. }) = programs {
        return failed_with(
            base,
            format!("Not on your PATH: {reason}"),
            OfficialAction::Again,
        );
    }
    if let Some(update) = &plugin.update {
        if let Some(OfficialAttempt::Failed(reason)) = attempt {
            return failed_with(base, reason.clone(), OfficialAction::Update);
        }
        return OfficialView {
            status: Some(format!(
                "Version {update} is ready. Review what it gets to update."
            )),
            action: Some(OfficialAction::Update),
            ..base
        };
    }
    if let Some(ProgramsState::Linked {
        refused,
        adoption,
        linked,
        ..
    }) = programs
    {
        if !refused.is_empty() {
            let mut reasons: Vec<&str> = refused.values().map(String::as_str).collect();
            reasons.sort_unstable();
            return failed_with(
                base,
                format!("Not on your PATH: {}", reasons.join("; ")),
                OfficialAction::Again,
            );
        }
        match adoption {
            Some(ProgramsStateLinkedAdoption::Retrying) => {
                return busy_with(base, "Waiting for the old install to finish updating…");
            }
            Some(ProgramsStateLinkedAdoption::Busy) => {
                return failed_with(
                    base,
                    "The old install is busy updating. Try again in a moment.".to_owned(),
                    OfficialAction::Again,
                );
            }
            Some(ProgramsStateLinkedAdoption::Failed) => {
                return failed_with(
                    base,
                    "The old install couldn't be switched over to it.".to_owned(),
                    OfficialAction::Again,
                );
            }
            None => {}
        }
        if !linked.is_empty() {
            return OfficialView {
                first_command: plugin.example.clone(),
                ..base
            };
        }
    }
    if let Some(OfficialAttempt::Failed(reason)) = attempt {
        return failed_with(base, reason.clone(), OfficialAction::Again);
    }
    base
}

/// `officialView` (officialView.ts:54-65).
pub fn official_view(
    plugin: &OfficialPlugin,
    programs: Option<&ProgramsState>,
    attempt: Option<&OfficialAttempt>,
) -> OfficialView {
    match plugin.state {
        OfficialPluginState::Unsupported => return OfficialView::default(),
        OfficialPluginState::ComingSoon => {
            return OfficialView {
                shown: true,
                note: Some(OfficialNote::ComingSoon),
                ..OfficialView::default()
            };
        }
        OfficialPluginState::Installed => return installed_view(plugin, programs, attempt),
        OfficialPluginState::Available => {}
    }
    let base = OfficialView {
        shown: true,
        opens: true,
        ..OfficialView::default()
    };
    match attempt {
        Some(OfficialAttempt::Asking) => OfficialView { busy: true, ..base },
        Some(OfficialAttempt::Installing) => busy_with(base, "Installing…"),
        Some(OfficialAttempt::Failed(reason)) => {
            failed_with(base, reason.clone(), OfficialAction::Again)
        }
        None => OfficialView {
            action: Some(OfficialAction::Install),
            ..base
        },
    }
}

/// `usePluginsBelowOfficial` (OfficialPlugins.tsx:19-23): the installed plugins that the official section does not
/// show.
pub fn plugins_below_official() -> Vec<String> {
    let plugins = placeholder_plugins();
    let official = plugins.official();
    plugins
        .order()
        .into_iter()
        .filter(|name| !official.iter().any(|o| &o.name == name && in_settings(o)))
        .collect()
}

/// `OfficialPluginsSection` (OfficialPlugins.tsx:25-40): nothing when no official plugin shows in Settings.
pub fn official_plugins_section<S: Host>(ui: &PluginsUi) -> Vec<El> {
    let shown: Vec<OfficialPlugin> = placeholder_plugins()
        .official()
        .into_iter()
        .filter(in_settings)
        .collect();
    if shown.is_empty() {
        return Vec::new();
    }
    SectionHeader::new()
        .anchor(SettingId::PluginsOfficial)
        .no_description()
        .build::<S>()
        .into_iter()
        .chain(group(None, shown.iter().map(|p| official_row::<S>(ui, p))))
        .collect()
}

/// `useInstall`'s `install` (OfficialPlugins.tsx:53-63): the install asks for approval in the consent sheet.
fn install<S: Host>(s: &mut S, name: &str) {
    placeholder_plugins().install_official(name);
    ask(s, ConsentOwner::Settings);
}

/// The title of an official row, with the "installed" label once installed.
fn official_title_node(plugin: &OfficialPlugin, view: &OfficialView) -> El {
    let title = row()
        .gap(space::S)
        .items_center()
        .child(Text::new(official_title(plugin)).build());
    if view.note != Some(OfficialNote::Installed) {
        return title;
    }
    title.child(
        Text::new(installed_label(plugin))
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .build(),
    )
}

/// The status or blurb under an official row's title: red and selectable when it failed.
fn official_description(plugin: &OfficialPlugin, view: &OfficialView) -> El {
    let line = view.status.clone().unwrap_or_else(|| plugin.blurb.clone());
    if view.failed {
        Text::new(line)
            .size(TypeSize::Caption)
            .tone(|r| r.destructive)
            .lines(4)
            .build()
            .selectable(true)
    } else {
        Text::new(line)
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .lines(2)
            .build()
    }
}

/// `OfficialPluginRow` (OfficialPlugins.tsx:69-117).
fn official_row<S: Host>(ui: &PluginsUi, plugin: &OfficialPlugin) -> Option<El> {
    let plugins = placeholder_plugins();
    let programs = plugins.programs(&plugin.name);
    let attempt = plugins.attempt(&plugin.name);
    let view = official_view(plugin, programs.as_ref(), attempt.as_ref());
    let mut row_ = Row::<S>::new()
        .title(Content::Node(official_title_node(plugin, &view)))
        .icon(
            IconTile::new(TileSize::L)
                .symbol(plugin.icon.clone())
                .build(),
        );
    // `officialPluginAnchor` (pluginRows.ts:5).
    if let Some(entry) = find_setting(&format!("plugins.{}", plugin.name)) {
        row_ = row_.anchor(entry.id);
    }
    if view.opens {
        let name = plugin.name.clone();
        row_ = row_.on_press(move |s: &mut S| go_to_plugins(s, Some(&name)));
    }
    if view.note != Some(OfficialNote::ComingSoon) {
        row_ = row_.description(Content::Node(
            col()
                .mt(space::XXS)
                .child(official_description(plugin, &view)),
        ));
    }
    for part in official_trailing::<S>(ui, plugin, &view) {
        row_ = row_.child(part);
    }
    row_.build()
}

/// The parts at the end of an official row: spinner, "Coming soon", first command and the install button.
fn official_trailing<S: Host>(
    ui: &PluginsUi,
    plugin: &OfficialPlugin,
    view: &OfficialView,
) -> Vec<El> {
    let mut parts = Vec::new();
    if view.busy && view.status.is_some() {
        parts.push(el().size(14.0, 14.0).center().child(spinner(14.0)));
    }
    if view.note == Some(OfficialNote::ComingSoon) {
        parts.push(
            Text::new("Coming soon")
                .size(TypeSize::Small)
                .tone(|r| r.text_tertiary)
                .build(),
        );
    }
    if let Some(command) = &view.first_command {
        parts.push(first_command::<S>(ui, command));
    }
    let button = match view.action {
        Some(OfficialAction::Install) => Some(("Install…", false)),
        _ if view.busy && view.status.is_none() => Some(("Install…", true)),
        Some(OfficialAction::Again) => Some(("Try Again", false)),
        Some(OfficialAction::Update) => Some(("Update…", false)),
        None => None,
    };
    if let Some((title, disabled)) = button {
        let name = plugin.name.clone();
        parts.push(
            Push::new(title)
                .disabled(disabled || view.busy)
                .build(&use_theme(), move |s: &mut S| install(s, &name)),
        );
    }
    parts
}

/// `FirstCommand` (OfficialPlugins.tsx:120-141): the command in mono and a Copy button that says "Copied" for 2 s.
fn first_command<S: Host>(ui: &PluginsUi, command: &str) -> El {
    let theme = use_theme();
    let copied = ui.copied.is_some_and(|at| at.elapsed() < COPIED_FOR);
    let copy = command.to_owned();
    row()
        .gap(space::M)
        .items_center()
        .child(
            text(command.to_owned())
                .font(with_mono(font(TypeSize::Small)))
                .color(theme.roles.text_secondary)
                .selectable(true),
        )
        .child(
            Push::new(if copied { "Copied" } else { "Copy" })
                .build(&theme, |_: &mut S| {})
                .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                    ui_mut(s).copied = Some(Instant::now());
                    tx.copy(copy.clone());
                    tx.wake_after(COPIED_FOR);
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(state: OfficialPluginState) -> OfficialPlugin {
        OfficialPlugin {
            name: "cli".to_owned(),
            state,
            example: Some("ardia tabs list".to_owned()),
            ..OfficialPlugin::default()
        }
    }

    #[test]
    fn an_available_plugin_steps_through_its_install() {
        let p = plugin(OfficialPluginState::Available);
        assert_eq!(
            official_view(&p, None, None).action,
            Some(OfficialAction::Install)
        );
        let asking = official_view(&p, None, Some(&OfficialAttempt::Asking));
        assert!(asking.busy && asking.status.is_none());
        let failed = official_view(&p, None, Some(&OfficialAttempt::Failed("No disk".into())));
        assert_eq!(
            (failed.failed, failed.action),
            (true, Some(OfficialAction::Again))
        );
        assert!(!official_view(&plugin(OfficialPluginState::Unsupported), None, None).shown);
    }

    #[test]
    fn an_installed_plugin_with_linked_programs_offers_its_first_command() {
        let linked = ProgramsState::Linked {
            hash: String::new(),
            linked: vec!["ardia".to_owned()],
            refused: Default::default(),
            bin_dir: String::new(),
            adoption: None,
        };
        let view = official_view(&plugin(OfficialPluginState::Installed), Some(&linked), None);
        assert_eq!(view.first_command.as_deref(), Some("ardia tabs list"));
        assert_eq!(view.note, Some(OfficialNote::Installed));
    }
}
