// Ported from ardia apps/browser/src/components/settings/panes/Advanced.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings Advanced pane (issue #307) and the screen of the route `settings-advanced`: Browsing, Performance
//! and the Add Site sheet. The other sections are [`web_engine_section`] and [`command_line`].
//!
//! Changes from Ardia:
//! - Until the Settings window draws panes, the route draws the pane alone on the Settings window fill, as the Tabs
//!   route does, and an open sheet covers it there. The `appearance` setting picks the theme.
//! - `showSettingsSheet` and the sheets' `useState` values are [`AdvancedUi::sheet`], a field of
//!   [`crate::host::Ui`], because a text field edits a `TextEdit` of the host state. The sheets have no motion
//!   (rust/ANIMATIONS.md, the settings sheet slot).
//! - `keepSiteActive` answers at once, so the Add button is disabled only while the site is empty.
//! - "Open Chromium Settings" opens `chrome://settings` in a new tab (`TabAction::NewTab`, then `TabAction::Go`),
//!   without Ardia's `focus` and `noteChromeSettingsOpen`: the host has no action for them.
//! - The texts that name the app say "Ria", as `APP` does in the Tabs pane.
//! - `RIA_ADVANCED_STATE` launches a state of the pane (see [`placeholder::scene`]).

pub mod automation_rules;
pub mod command_line;
pub mod passkey_access_row;
pub mod placeholder;
pub mod web_engine_section;

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::settings::{
    Settings, SettingsAppearance, SettingsBatterySaverWhen, SettingsMemorySaverMode,
    SettingsUnloadProfilesAfter,
};
use ria_state::shared::platform_features::PLATFORM_FEATURES;
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{Cx, El, ScrollSpec, TextEdit, Tx, col, el};

use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::{Host, TabAction};
use crate::settings::appearance::appearance::choice_pop_up;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{
    Row, SectionHeader, begin_frame, form_field, group, setting_toggle, use_settings_colors,
    with_settings_pane,
};
use crate::settings::index::{SettingId, SettingsPane};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{
    FieldKeys, IconSize, Knob, Lit, PickOption, PopUp, Push, PushKind, TextField,
};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, line_height, theme_for, use_theme, with_theme_override};
use placeholder::{
    AdvancedSettings, in_scene, placeholder_advanced_settings, placeholder_keep_site_active,
    scheme_len, stop_keeping_site_active, update_settings,
};
use web_engine_section::{RuleSheet, engines_differ_sheet, rule_sheet};

/// The sheet that shows over the pane (`showSettingsSheet`).
#[derive(Clone)]
pub enum AdvancedSheet {
    /// `KeepActiveSiteSheet` (Advanced.tsx:276-304).
    KeepSite(SiteSheet),
    /// `RuleSheet` (WebEngineSection.tsx:89-134).
    Rule(RuleSheet),
    /// `EnginesDifferSheet` (WebEngineSection.tsx:138-157).
    EnginesDiffer,
}

/// The state of the Add Site sheet: `site` and `error` (Advanced.tsx:277-278).
#[derive(Clone, Default)]
pub struct SiteSheet {
    pub site: TextEdit,
    pub error: Option<String>,
}

/// The pane's state in the host: the open sheet.
#[derive(Clone)]
pub struct AdvancedUi {
    pub sheet: Option<AdvancedSheet>,
}

/// The pane as it first shows, or with the sheet that `RIA_ADVANCED_STATE` names: `add-site`, `site-error`,
/// `add-rule`, `edit-rule`, `rule-error` or `differ`.
impl Default for AdvancedUi {
    fn default() -> Self {
        let sheet = if in_scene("add-site") {
            Some(AdvancedSheet::KeepSite(SiteSheet::default()))
        } else if in_scene("site-error") {
            let mut sheet = SiteSheet {
                site: TextEdit::new("not a site"),
                error: None,
            };
            sheet.error = placeholder_keep_site_active(&sheet.site.text);
            Some(AdvancedSheet::KeepSite(sheet))
        } else if in_scene("add-rule") {
            Some(AdvancedSheet::Rule(RuleSheet::new(None)))
        } else if in_scene("edit-rule") {
            let rules = placeholder_advanced_settings().settings().website_engines;
            let first = web_engine_section::sorted_sites(&rules).into_iter().next();
            Some(AdvancedSheet::Rule(RuleSheet::new(
                first.map(|site| (site.clone(), rules[&site])),
            )))
        } else if in_scene("rule-error") {
            let mut sheet = RuleSheet::new(None);
            sheet.address = TextEdit::new("not a site");
            sheet.error = Some(web_engine_section::RULE_ERROR);
            Some(AdvancedSheet::Rule(sheet))
        } else if in_scene("differ") {
            Some(AdvancedSheet::EnginesDiffer)
        } else {
            None
        };
        AdvancedUi { sheet }
    }
}

thread_local! {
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

/// `Button variant="icon" size="m"` with `tooltip`.
pub(crate) fn icon_button<S: 'static>(
    key: &str,
    icon: &'static str,
    tooltip: &str,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    IconButton::new(icon)
        .size(IconSize::M)
        .tooltip(tooltip)
        .build(
            &use_theme(),
            &lit(key),
            move |s: &mut S, _| on_press(s),
            None,
        )
}

/// `NOTE` (Advanced.tsx:306): a caption line under a row's title, secondary or destructive.
pub(crate) fn note(text: impl Into<String>, destructive: bool, selectable: bool) -> El {
    let mut text = Text::new(text)
        .size(TypeSize::Caption)
        .line_height(line_height(TypeSize::Caption));
    text = if destructive {
        text.tone(|r| r.destructive)
    } else {
        text.tone(|r| r.text_secondary)
    };
    el().mt(space::XXS)
        .child(text.build().selectable(selectable))
}

/// `showSettingsSheet(sheet)`.
pub(crate) fn show_sheet<S: Host>(s: &mut S, sheet: AdvancedSheet) {
    s.ui_mut().advanced.sheet = Some(sheet);
}

/// `closeSettingsSheet`.
pub(crate) fn close_sheet<S: Host>(s: &mut S) {
    s.ui_mut().advanced.sheet = None;
}

/// A section header over its group.
pub(crate) fn section<S: 'static>(title: &str, body: Option<El>) -> Vec<El> {
    SectionHeader::new()
        .title(title)
        .build::<S>()
        .into_iter()
        .chain(body)
        .collect()
}

/// `BATTERY_SAVER_DESCRIPTIONS` (Advanced.tsx:26-30).
fn battery_saver_description(when: SettingsBatterySaverWhen) -> String {
    let low_power = PLATFORM_TERMS.low_power_mode;
    match when {
        SettingsBatterySaverWhen::LowBattery => format!(
            "At 20% battery or less, or in {low_power}, busy background tabs pause and animations slow down."
        ),
        SettingsBatterySaverWhen::Unplugged => format!(
            "On battery or in {low_power}, busy background tabs pause and animations slow down."
        ),
        SettingsBatterySaverWhen::Never => {
            "Background tabs and animations run at full speed on battery.".to_owned()
        }
    }
}

/// The Battery Saver choices (Advanced.tsx:125-129).
const BATTERY_SAVER: &[(SettingsBatterySaverWhen, &str)] = &[
    (SettingsBatterySaverWhen::LowBattery, "When battery is low"),
    (SettingsBatterySaverWhen::Unplugged, "When unplugged"),
    (SettingsBatterySaverWhen::Never, "Never"),
];

/// `MemorySaverLevel` (Advanced.tsx:32).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemorySaverLevel {
    Off,
    Moderate,
    Balanced,
    Maximum,
    Custom,
}

/// The presets in order, with their pop-up value and title (Advanced.tsx:39-61).
const MEMORY_SAVER_PRESETS: [(MemorySaverLevel, &str, &str); 4] = [
    (MemorySaverLevel::Off, "off", "Off"),
    (MemorySaverLevel::Moderate, "moderate", "Moderate"),
    (
        MemorySaverLevel::Balanced,
        "balanced",
        "Balanced (recommended)",
    ),
    (MemorySaverLevel::Maximum, "maximum", "Maximum"),
];

/// The pop-up value of "Custom" (Advanced.tsx:103).
const CUSTOM: &str = "custom";

/// The preset of a Memory Saver mode.
fn mode_level(mode: SettingsMemorySaverMode) -> MemorySaverLevel {
    match mode {
        SettingsMemorySaverMode::Moderate => MemorySaverLevel::Moderate,
        SettingsMemorySaverMode::Balanced => MemorySaverLevel::Balanced,
        SettingsMemorySaverMode::Maximum => MemorySaverLevel::Maximum,
    }
}

/// The `unloadProfilesAfter` of a mode's preset (Advanced.tsx:48, :53, :58).
fn preset_unload(mode: SettingsMemorySaverMode) -> SettingsUnloadProfilesAfter {
    match mode {
        SettingsMemorySaverMode::Maximum => SettingsUnloadProfilesAfter::V15m,
        _ => SettingsUnloadProfilesAfter::Never,
    }
}

/// `profilesUnload` (Advanced.tsx:35).
fn profiles_unload(after: &str) -> String {
    if PLATFORM_FEATURES.unloads_idle_profiles {
        format!(" Profiles you aren't using unload after {after}.")
    } else {
        String::new()
    }
}

/// `UNLOAD_AFTER` (Advanced.tsx:63).
fn unload_after_title(after: SettingsUnloadProfilesAfter) -> &'static str {
    match after {
        SettingsUnloadProfilesAfter::Never => "",
        SettingsUnloadProfilesAfter::V5m => "5 minutes",
        SettingsUnloadProfilesAfter::V15m => "15 minutes",
        SettingsUnloadProfilesAfter::V1h => "an hour",
        SettingsUnloadProfilesAfter::V2h => "2 hours",
    }
}

/// The `description()` of a preset (Advanced.tsx:42-57); "Custom" has [`custom_description`].
fn level_description(level: MemorySaverLevel) -> String {
    const LOAD: &str = "Profiles load when you first open them.";
    match level {
        MemorySaverLevel::Off | MemorySaverLevel::Custom => "Tabs stay loaded.".to_owned(),
        MemorySaverLevel::Moderate => {
            format!("Tabs become inactive after a longer period of time. {LOAD}")
        }
        MemorySaverLevel::Balanced => {
            format!("Tabs become inactive after an optimal period of time. {LOAD}")
        }
        MemorySaverLevel::Maximum => format!(
            "Tabs become inactive after a shorter period of time. {LOAD}{}",
            profiles_unload("15 minutes")
        ),
    }
}

/// `memorySaverLevel` (Advanced.tsx:65-69).
pub fn memory_saver_level(s: &Settings) -> MemorySaverLevel {
    if !s.memory_saver {
        return MemorySaverLevel::Off;
    }
    if s.load_profiles_when_opened && s.unload_profiles_after == preset_unload(s.memory_saver_mode)
    {
        mode_level(s.memory_saver_mode)
    } else {
        MemorySaverLevel::Custom
    }
}

/// `customDescription` (Advanced.tsx:71-75).
pub fn custom_description(s: &Settings) -> String {
    let preset = level_description(mode_level(s.memory_saver_mode));
    let tabs = preset.split(". ").next().unwrap_or_default();
    let load = if s.load_profiles_when_opened {
        " Profiles load when you first open them."
    } else {
        " Every profile loads when Ria opens."
    };
    let unload = match s.unload_profiles_after {
        SettingsUnloadProfilesAfter::Never => String::new(),
        after => profiles_unload(unload_after_title(after)),
    };
    format!("{tabs}.{load}{unload} Pick a level to use its settings instead.")
}

/// `updateSettings(MEMORY_SAVER_LEVELS[level].settings)` (Advanced.tsx:109): every setting of the preset at once;
/// "Custom" changes nothing.
pub fn apply_memory_saver_level(s: &mut Settings, level: MemorySaverLevel) {
    let mode = match level {
        MemorySaverLevel::Custom => return,
        MemorySaverLevel::Off => {
            s.memory_saver = false;
            return;
        }
        MemorySaverLevel::Moderate => SettingsMemorySaverMode::Moderate,
        MemorySaverLevel::Balanced => SettingsMemorySaverMode::Balanced,
        MemorySaverLevel::Maximum => SettingsMemorySaverMode::Maximum,
    };
    s.memory_saver = true;
    s.memory_saver_mode = mode;
    s.load_profiles_when_opened = true;
    s.unload_profiles_after = preset_unload(mode);
}

/// `siteUrl` (Advanced.tsx:274): a kept site as a URL for its favicon.
pub(crate) fn site_url(site: &str) -> String {
    if scheme_len(site) > 0 {
        return site.to_owned();
    }
    let bare = site
        .strip_prefix("[*.]")
        .or_else(|| site.strip_prefix("*."))
        .or_else(|| site.strip_prefix('.'))
        .unwrap_or(site);
    format!("https://{bare}")
}

/// A favicon of `url` in the theme of the pane.
pub(crate) fn site_favicon(url: String) -> El {
    favicon(
        &*PlaceholderFavicons::themed(use_theme().dark),
        &FaviconProps::new(url),
    )
}

/// `AdvancedPane` (Advanced.tsx:77-92).
pub fn advanced_pane<S: Host>() -> El {
    let browsing = group(
        None,
        [
            setting_toggle::<S>(SettingId::AdvancedShowFullUrl, None),
            Row::<S>::new()
                .anchor(SettingId::AdvancedChromeSettings)
                .child(
                    Push::new("Open Chromium Settings").build(&use_theme(), |s: &mut S| {
                        s.tab(TabAction::NewTab);
                        s.tab(TabAction::Go("chrome://settings".to_owned()))
                    }),
                )
                .build(),
        ],
    );
    let mut pane = col()
        .w_full()
        .children(section::<S>("Browsing", browsing))
        .children(performance_section::<S>());
    if PLATFORM_FEATURES.web_kit {
        pane = pane.children(web_engine_section::web_engine_section::<S>());
    }
    pane.children(command_line::command_line_section::<S>())
}

/// `PerformanceSection` (Advanced.tsx:94-137).
fn performance_section<S: Host>() -> Vec<El> {
    let s = placeholder_advanced_settings().settings();
    let level = memory_saver_level(&s);
    let mut options: Vec<PickOption> = MEMORY_SAVER_PRESETS
        .iter()
        .map(|&(_, value, title)| PickOption::new(value, title))
        .collect();
    if level == MemorySaverLevel::Custom {
        options.push(PickOption::new(CUSTOM, "Custom"));
    }
    let (value, description) = match MEMORY_SAVER_PRESETS.iter().find(|p| p.0 == level) {
        Some(&(_, value, _)) => (value, level_description(level)),
        None => (CUSTOM, custom_description(&s)),
    };
    let memory_saver = PopUp::new("advanced-memory-saver", value, options)
        .min_width(190.0)
        .build(&use_theme(), |_: &mut S, picked| {
            if let Some(&(level, _, _)) = MEMORY_SAVER_PRESETS.iter().find(|p| p.1 == picked) {
                update_settings(|s| apply_memory_saver_level(s, level));
            }
        });
    let mut sites = if s.memory_saver {
        s.keep_active_sites.clone()
    } else {
        Vec::new()
    };
    sites.sort_by_key(|site| site.to_lowercase());
    let kept = sites.into_iter().map(|site| {
        let removed = site.clone();
        Row::<S>::new()
            .icon(site_favicon(site_url(&site)))
            .title(site.clone())
            .child(icon_button::<S>(
                &format!("keep-site:{site}"),
                "trash",
                "Remove",
                move |_| stop_keeping_site_active(&removed),
            ))
            .build()
    });
    let rows = group(
        None,
        [
            Row::<S>::new()
                .anchor(SettingId::AdvancedMemorySaver)
                .description(description)
                .child(memory_saver)
                .build(),
            Row::<S>::new()
                .anchor(SettingId::AdvancedKeepActiveSites)
                .child(
                    Push::new("Add Site…")
                        .icon("plus")
                        .build(&use_theme(), |s: &mut S| {
                            show_sheet(s, AdvancedSheet::KeepSite(SiteSheet::default()))
                        }),
                )
                .build(),
        ]
        .into_iter()
        .chain(kept)
        .chain([Row::<S>::new()
            .anchor(SettingId::AdvancedBatterySaver)
            .description(battery_saver_description(s.battery_saver_when))
            .child(choice_pop_up::<S, _>(
                "advanced-battery-saver",
                s.battery_saver_when,
                BATTERY_SAVER,
                190.0,
                |when| update_settings(|s| s.battery_saver_when = when),
            ))
            .build()]),
    );
    section::<S>("Performance", rows)
}

/// The Add Site sheet's state while it shows; the handlers run only then.
fn site_sheet_mut<S: Host>(s: &mut S) -> &mut SiteSheet {
    match &mut s.ui_mut().advanced.sheet {
        Some(AdvancedSheet::KeepSite(sheet)) => sheet,
        _ => unreachable!("the Add Site sheet is open"),
    }
}

/// `add` (Advanced.tsx:280-286): an error stays in the sheet; a kept site closes it.
fn add_site<S: Host>(s: &mut S) {
    let sheet = site_sheet_mut(s);
    match placeholder_keep_site_active(&sheet.site.text) {
        Some(problem) => sheet.error = Some(problem),
        None => close_sheet(s),
    }
}

/// `KeepActiveSiteSheet` (Advanced.tsx:276-304).
fn keep_site_sheet<S: Host>(state: &SiteSheet) -> El {
    let theme = use_theme();
    let field = TextField::new(
        &state.site,
        |s: &mut S| &mut site_sheet_mut(s).site,
        "youtube.com",
    )
    .autofocus()
    .keys(FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| add_site(s))),
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| close_sheet(s))),
        ..FieldKeys::default()
    })
    .build(&theme);
    let mut body = col()
        .w_full()
        .child(dialog_title(
            "Add Site",
            None,
            Some(Subtitle::Text(
                "Sites you add will always stay active and memory won't be freed up from them."
                    .to_owned(),
            )),
        ))
        .child(form_field("Site", false, field));
    if let Some(error) = &state.error {
        body = body.child(
            Text::new(error.clone())
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::ML),
        );
    }
    body = body.child(dialog_actions(
        None,
        None,
        vec![
            Push::new("Cancel").build(&theme, close_sheet::<S>),
            Push::new("Add")
                .kind(PushKind::Primary)
                .disabled(state.site.text.trim().is_empty())
                .build(&theme, add_site::<S>),
        ],
    ));
    sheet::<S>(SheetSize::M, true, |s: &mut S, _| close_sheet(s))
        .build("advanced-keep-site-sheet", || body)
}

/// The open sheet of the pane, if any.
pub fn open_sheet<S: Host>(state: &S) -> Option<El> {
    Some(match state.ui().advanced.sheet.as_ref()? {
        AdvancedSheet::KeepSite(sheet) => keep_site_sheet::<S>(sheet),
        AdvancedSheet::Rule(sheet) => rule_sheet::<S>(sheet),
        AdvancedSheet::EnginesDiffer => engines_differ_sheet::<S>(),
    })
}

/// The screen of the route `settings-advanced`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let dark = match placeholder_advanced_settings().settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Advanced, || {
            let pane = col()
                .key("settings-advanced")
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
                        .child(advanced_pane::<S>()),
                );
            let mut root = el().w_full().h_full().child(pane);
            if let Some(sheet) = open_sheet::<S>(state) {
                root = root.child(el().absolute(0.0, 0.0).w_full().h_full().child(sheet));
            }
            root
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_preset_writes_settings_that_read_back_as_it() {
        let mut s = Settings::default();
        for (level, _, _) in MEMORY_SAVER_PRESETS {
            apply_memory_saver_level(&mut s, level);
            assert_eq!(memory_saver_level(&s), level);
        }
        apply_memory_saver_level(&mut s, MemorySaverLevel::Custom);
        assert_eq!(memory_saver_level(&s), MemorySaverLevel::Maximum);
    }

    #[test]
    fn settings_that_match_no_preset_are_custom_and_say_so() {
        let mut s = Settings::default();
        apply_memory_saver_level(&mut s, MemorySaverLevel::Maximum);
        s.load_profiles_when_opened = false;
        s.unload_profiles_after = SettingsUnloadProfilesAfter::V1h;
        assert_eq!(memory_saver_level(&s), MemorySaverLevel::Custom);
        assert_eq!(
            custom_description(&s),
            "Tabs become inactive after a shorter period of time. Every profile loads when Ria opens. \
             Profiles you aren't using unload after an hour. Pick a level to use its settings instead."
        );
    }

    #[test]
    fn a_kept_site_without_a_scheme_gets_https_and_loses_its_wildcard() {
        assert_eq!(site_url("[*.]example.com"), "https://example.com");
        assert_eq!(site_url("*.example.com"), "https://example.com");
        assert_eq!(site_url("http://example.com/a"), "http://example.com/a");
        assert_eq!(site_url("example.com"), "https://example.com");
    }
}
