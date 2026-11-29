// Ported from ardia apps/browser/src/state/tabs/memorySaver.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the Advanced pane reads from stores that Ria does not have yet. Each item names the Ardia code that
//! replaces it. Writes change the in-memory state, so the pane responds.
//!
//! - [`AdvancedSettings`] and [`placeholder_advanced_settings`]: `useSettings` of state/browser/hooks and
//!   `updateSettings` of state/settings/actions. The placeholder shares the in-memory settings of the Settings form,
//!   so a `SettingToggle` and this pane see one copy.
//! - [`placeholder_keep_site_active`]: `keepSiteActive` of state/tabs/memorySaver (`keepActiveSiteOf` is ported
//!   whole); the platform check `isKeepActiveSiteValid` is a web URL check here.
//! - [`ControlSource`] and [`placeholder_control`]: `useControlServer` of state/app/programControl,
//!   `setProgramControl` of state/app/programControlSetting, and `useCommandInstall` and
//!   `installCommandInBackground` of state/app/linuxCommandInstall.
//! - [`placeholder_plugin_programs`] and [`relink_programs`]: `usePluginsWithPrograms`, `usePluginPrograms` and
//!   `relinkPrograms` of state/plugins, and `failClosed` of state/plugins/programRegistry.
//! - [`placeholder_automation_rules`], [`approve_automation_rule`] and [`remove_automation_rule`]:
//!   state/automation/approvalRows.
//! - [`placeholder_passkey_access`] and [`request_passkey_access`]: state/engines/passkeys.
//! - [`PROTECTED_VIDEO_SITES`]: `PROTECTED_VIDEO_SITES` of state/engines/engines, ported whole.
//! - [`open_system_settings`]: `Linking.openURL` of React Native.
//! - [`show_webkit_limits`] and [`ABOUT_ENGINES_TITLE`]: components/settings/panes/WebKitLimitsSheet, the About
//!   Engines sheet of settings-general, which is not built yet.
//!
//! `RIA_ADVANCED_STATE` seeds the placeholders once, for a proof render: a comma list of `dark`, `light`, `custom`
//! (a Memory Saver with no preset), `chromium-only`, `passkeys` (entitled, not asked yet), `programs-failed`,
//! `install-failed` (control on, the command install failed), `registry-unreadable` and `no-rules`. The sheet scenes
//! (`add-site`, `site-error`, `add-rule`, `edit-rule`, `rule-error`, `differ`) are read in `mod.rs`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use ria_state::app::State as InstallState;
use ria_state::plugins::ProgramsState;
use ria_state::settings::{
    Settings, SettingsAppearance, SettingsEngineMode, SettingsMemorySaverMode,
    SettingsUnloadProfilesAfter, SettingsWebsiteEnginesValue,
};
use ria_state::shared::url_parts::web_url;

use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};

/// Every setting the pane reads, and the writes it makes.
pub trait AdvancedSettings {
    /// The settings, as `useSettings` gives them.
    fn settings(&self) -> Settings;
    /// `updateSettings`: change the settings.
    fn update(&self, change: &mut dyn FnMut(&mut Settings));
}

/// The in-memory settings of the Settings form.
pub struct PlaceholderAdvanced;

impl AdvancedSettings for PlaceholderAdvanced {
    fn settings(&self) -> Settings {
        seed_once();
        placeholder_settings()
    }
    fn update(&self, change: &mut dyn FnMut(&mut Settings)) {
        seed_once();
        update_placeholder_settings(change);
    }
}

/// The settings source of the pane.
pub fn placeholder_advanced_settings() -> PlaceholderAdvanced {
    PlaceholderAdvanced
}

/// `updateSettings` through the pane's source.
pub fn update_settings(change: impl FnOnce(&mut Settings)) {
    let mut change = Some(change);
    placeholder_advanced_settings().update(&mut |s| {
        if let Some(change) = change.take() {
            change(s);
        }
    });
}

/// The tokens of `RIA_ADVANCED_STATE`.
pub fn scene() -> Vec<String> {
    std::env::var("RIA_ADVANCED_STATE")
        .unwrap_or_default()
        .split(',')
        .map(|t| t.trim().to_owned())
        .collect()
}

/// Whether `RIA_ADVANCED_STATE` has `token`.
pub fn in_scene(token: &str) -> bool {
    scene().iter().any(|t| t == token)
}

thread_local! {
    static SEEDED: Cell<bool> = const { Cell::new(false) };
    static CONTROL: RefCell<Control> = RefCell::new(Control::seeded());
    static PROGRAMS: RefCell<PluginPrograms> = RefCell::new(PluginPrograms::seeded());
    static RULES: RefCell<AutomationRules> = RefCell::new(AutomationRules::seeded());
    static PASSKEYS: Cell<PasskeyAccess> = Cell::new(PasskeyAccess::seeded());
}

/// Seed the settings once: two kept sites, two engine rules, and the settings of the scene.
fn seed_once() {
    if SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let scene = scene();
    update_placeholder_settings(|s| {
        s.keep_active_sites = vec!["youtube.com".to_owned(), "docs.google.com".to_owned()];
        s.website_engines = HashMap::from([
            (
                "https://netflix.com".to_owned(),
                SettingsWebsiteEnginesValue::Webkit,
            ),
            (
                "https://github.com".to_owned(),
                SettingsWebsiteEnginesValue::Chromium,
            ),
        ]);
        for token in &scene {
            match token.as_str() {
                "dark" => s.appearance = SettingsAppearance::Dark,
                "light" => s.appearance = SettingsAppearance::Light,
                "custom" => {
                    s.memory_saver = true;
                    s.memory_saver_mode = SettingsMemorySaverMode::Maximum;
                    s.load_profiles_when_opened = false;
                    s.unload_profiles_after = SettingsUnloadProfilesAfter::V1h;
                }
                "chromium-only" => s.engine_mode = SettingsEngineMode::Chromium,
                "install-failed" => s.cli_control = true,
                _ => {}
            }
        }
    });
}

/// `keepActiveSiteOf` (memorySaver.ts:36-39): the scheme and host in lower case, without a lone trailing `/`.
pub fn keep_active_site_of(typed: &str) -> String {
    let typed = typed.trim();
    let (scheme, rest) = typed.split_at(scheme_len(typed));
    let (host, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let tail = if tail == "/" { "" } else { tail };
    format!("{}{}{tail}", scheme.to_lowercase(), host.to_lowercase())
}

/// The length of a leading `[a-z][\w+.-]*://`, case-insensitive; 0 without one.
pub fn scheme_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_alphabetic) {
        return 0;
    }
    let name = 1 + bytes[1..]
        .iter()
        .take_while(|&&b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'.' | b'-'))
        .count();
    if text[name..].starts_with("://") {
        name + 3
    } else {
        0
    }
}

/// `keepSiteActive` (memorySaver.ts:41-47): `None` when the site is kept, else the error to show.
pub fn placeholder_keep_site_active(typed: &str) -> Option<String> {
    let site = keep_active_site_of(typed);
    // shortcut: a web URL with a dotted host stands in for the native `isKeepActiveSiteValid`; call it when the
    // performance bridge lands.
    let with_scheme = if scheme_len(&site) > 0 {
        site.clone()
    } else {
        format!("https://{site}")
    };
    let valid = web_url(&with_scheme).is_some_and(|p| p.host.contains('.'));
    if site.is_empty() || site.contains(char::is_whitespace) || !valid {
        return Some("Enter a site, like youtube.com.".to_owned());
    }
    update_settings(|s| {
        if !s.keep_active_sites.contains(&site) {
            s.keep_active_sites.push(site);
        }
    });
    None
}

/// `stopKeepingSiteActive` (memorySaver.ts:49-52).
pub fn stop_keeping_site_active(site: &str) {
    update_settings(|s| s.keep_active_sites.retain(|kept| kept != site));
}

/// `ControlStatus["state"]` of state/app/programControl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerState {
    On,
    Off,
    External,
}

/// The control server's status, as `useControlServer` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlServer {
    pub state: ServerState,
    pub reason: Option<String>,
    pub connections: u32,
}

/// The control server, the command install and the writes the pane makes to them.
pub trait ControlSource {
    /// `useControlServer((s) => s.server)`.
    fn server(&self) -> Option<ControlServer>;
    /// `useCommandInstall()`.
    fn install(&self) -> InstallState;
    /// `setProgramControl` (programControlSetting.ts:7).
    fn set_program_control(&self, on: bool);
    /// `installCommandInBackground("settings")`.
    fn install_command(&self);
}

struct Control {
    server: Option<ControlServer>,
    install: InstallState,
}

impl Control {
    /// No server until control turns on; the command not installed, or failed in the `install-failed` scene.
    fn seeded() -> Control {
        let mut install = InstallState::default();
        if in_scene("install-failed") {
            install.error =
                Some("Couldn't write /usr/local/bin/ardia: permission denied.".to_owned());
        }
        Control {
            server: None,
            install,
        }
    }
}

/// The in-memory control server and command install.
pub struct PlaceholderControl;

impl ControlSource for PlaceholderControl {
    fn server(&self) -> Option<ControlServer> {
        CONTROL.with(|c| c.borrow().server.clone())
    }
    fn install(&self) -> InstallState {
        CONTROL.with(|c| c.borrow().install.clone())
    }
    fn set_program_control(&self, on: bool) {
        update_settings(|s| s.cli_control = on);
        CONTROL.with(|c| {
            c.borrow_mut().server = Some(ControlServer {
                state: if on {
                    ServerState::On
                } else {
                    ServerState::Off
                },
                reason: None,
                connections: 0,
            })
        });
    }
    fn install_command(&self) {
        CONTROL.with(|c| {
            let install = &mut c.borrow_mut().install;
            install.installing = None;
            install.error = None;
            install.installed_version = Some(env!("CARGO_PKG_VERSION").to_owned());
            install.bin_path = Some("/usr/local/bin/ardia".to_owned());
        });
    }
}

/// The control source of the pane.
pub fn placeholder_control() -> PlaceholderControl {
    PlaceholderControl
}

/// A plugin that puts programs on PATH: its name, title and programs state.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginWithPrograms {
    pub name: String,
    pub title: String,
    pub programs: Option<ProgramsState>,
}

struct PluginPrograms {
    plugins: Vec<PluginWithPrograms>,
    registry_unreadable: bool,
}

/// The programs of the official Command Line plugin, on PATH.
fn linked_cli() -> ProgramsState {
    ProgramsState::Linked {
        hash: "placeholder".to_owned(),
        linked: vec!["ardia".to_owned()],
        refused: HashMap::new(),
        bin_dir: "~/.ardia/bin".to_owned(),
        adoption: None,
    }
}

impl PluginPrograms {
    fn seeded() -> PluginPrograms {
        let programs = if in_scene("programs-failed") {
            ProgramsState::Failed {
                hash: "placeholder".to_owned(),
                reason: "~/.ardia/bin/ardia is a file that Ria didn't make.".to_owned(),
            }
        } else {
            linked_cli()
        };
        PluginPrograms {
            plugins: vec![PluginWithPrograms {
                name: "cli".to_owned(),
                title: "Command Line".to_owned(),
                programs: Some(programs),
            }],
            registry_unreadable: in_scene("registry-unreadable"),
        }
    }
}

/// `usePluginsWithPrograms()` with each plugin's `usePluginPrograms`, and `useProgramRegistry(s => s.failClosed)`.
pub fn placeholder_plugin_programs() -> (Vec<PluginWithPrograms>, bool) {
    PROGRAMS.with(|p| {
        let p = p.borrow();
        (p.plugins.clone(), p.registry_unreadable)
    })
}

/// `relinkPrograms(name)`: the placeholder links the plugin's programs at once.
pub fn relink_programs(name: &str) {
    PROGRAMS.with(|p| {
        for plugin in p.borrow_mut().plugins.iter_mut().filter(|p| p.name == name) {
            plugin.programs = Some(linked_cli());
        }
    });
}

/// `AutomationRuleRow` of state/automation/approvalRows: the key, name and summary of a rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationRuleRow {
    pub key: String,
    pub name: String,
    pub summary: String,
}

struct AutomationRules {
    pending: Vec<AutomationRuleRow>,
    approved: Vec<AutomationRuleRow>,
}

impl AutomationRules {
    fn seeded() -> AutomationRules {
        if in_scene("no-rules") {
            return AutomationRules {
                pending: Vec::new(),
                approved: Vec::new(),
            };
        }
        let rule = |key: &str, name: &str, summary: &str| AutomationRuleRow {
            key: key.to_owned(),
            name: name.to_owned(),
            summary: summary.to_owned(),
        };
        AutomationRules {
            pending: vec![rule(
                "hooks:linear",
                "Open Linear in Work",
                "hooks.json: links to linear.app open in the Work profile.",
            )],
            approved: vec![rule(
                "config:launch",
                "Open the inbox at launch",
                "config.json: opens mail.google.com when Ria starts.",
            )],
        }
    }
}

/// `useAutomationRules()`: the pending and the approved rules.
pub fn placeholder_automation_rules() -> (Vec<AutomationRuleRow>, Vec<AutomationRuleRow>) {
    RULES.with(|r| {
        let r = r.borrow();
        (r.pending.clone(), r.approved.clone())
    })
}

/// `approveAutomationRule(row)`.
pub fn approve_automation_rule(key: &str) {
    RULES.with(|r| {
        let mut r = r.borrow_mut();
        if let Some(i) = r.pending.iter().position(|rule| rule.key == key) {
            let rule = r.pending.remove(i);
            r.approved.push(rule);
        }
    });
}

/// `removeAutomationRule(row)`: a pending rule is removed, an approved one revoked.
pub fn remove_automation_rule(key: &str) {
    RULES.with(|r| {
        let mut r = r.borrow_mut();
        r.pending.retain(|rule| rule.key != key);
        r.approved.retain(|rule| rule.key != key);
    });
}

/// `PasskeyAccessStatus` of platform/webkit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasskeyAccessStatus {
    EntitlementRequired,
    DeviceNotConfigured,
    NotDetermined,
    Authorized,
    Denied,
}

/// `PasskeyAccess` of platform/webkit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasskeyAccess {
    pub entitled: bool,
    pub status: PasskeyAccessStatus,
}

impl PasskeyAccess {
    /// Ria has no browser passkey entitlement; the `passkeys` scene has one that was not asked yet.
    fn seeded() -> PasskeyAccess {
        if in_scene("passkeys") {
            PasskeyAccess {
                entitled: true,
                status: PasskeyAccessStatus::NotDetermined,
            }
        } else {
            PasskeyAccess {
                entitled: false,
                status: PasskeyAccessStatus::EntitlementRequired,
            }
        }
    }
}

/// `getPasskeyAccess()`.
pub fn placeholder_passkey_access() -> PasskeyAccess {
    PASSKEYS.with(Cell::get)
}

/// `requestPasskeyAccess()`: the placeholder is allowed at once.
pub fn request_passkey_access() {
    PASSKEYS.with(|p| {
        p.set(PasskeyAccess {
            entitled: true,
            status: PasskeyAccessStatus::Authorized,
        })
    });
}

/// `Linking.openURL(url)` for a System Settings URL.
pub fn open_system_settings(url: &str) {
    eprintln!("ria-ui: open {url} (placeholder: System Settings does not open)");
}

/// `ABOUT_ENGINES_TITLE` (WebKitLimitsSheet.tsx:10).
pub const ABOUT_ENGINES_TITLE: &str = "About Engines";

/// `showWebKitLimits(from)` (WebKitLimitsSheet.tsx): the About Engines sheet of settings-general.
pub fn show_webkit_limits(from: &str) {
    eprintln!(
        "ria-ui: show the About Engines sheet from {from} (placeholder: settings-general draws it)"
    );
}

/// `PROTECTED_VIDEO_SITES` (state/engines/engines.ts:69-101).
pub const PROTECTED_VIDEO_SITES: &[&str] = &[
    "netflix.com",
    "disneyplus.com",
    "max.com",
    "hbomax.com",
    "primevideo.com",
    "hulu.com",
    "tv.apple.com",
    "music.apple.com",
    "open.spotify.com",
    "peacocktv.com",
    "paramountplus.com",
    "crunchyroll.com",
    "hotstar.com",
    "jiohotstar.com",
    "v.qq.com",
    "audible.com",
    "audible.co.uk",
    "audible.ca",
    "audible.com.au",
    "audible.de",
    "audible.fr",
    "audible.it",
    "audible.es",
    "audible.co.jp",
    "audible.in",
    "audible.com.br",
    "canalplus.com",
    "mycanal.fr",
    "tv.youtube.com",
    "osnplus.com",
    "anghami.com",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_site_keeps_its_path_and_drops_a_lone_slash() {
        assert_eq!(keep_active_site_of("  YouTube.com/ "), "youtube.com");
        assert_eq!(
            keep_active_site_of("HTTPS://Docs.Google.com/Doc?x=1"),
            "https://docs.google.com/Doc?x=1"
        );
        assert_eq!(keep_active_site_of("[*.]Example.com"), "[*.]example.com");
    }

    #[test]
    fn a_bad_site_is_refused_and_a_good_one_kept_once() {
        assert!(placeholder_keep_site_active("not a site").is_some());
        assert!(placeholder_keep_site_active("").is_some());
        assert_eq!(placeholder_keep_site_active("Example.org/"), None);
        assert_eq!(placeholder_keep_site_active("example.org"), None);
        let kept = placeholder_advanced_settings().settings().keep_active_sites;
        assert_eq!(kept.iter().filter(|s| *s == "example.org").count(), 1);
    }
}
