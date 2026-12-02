// Ria original, no Ardia source.

//! What the Appearance pane reads from stores that Ria does not have yet. Each item names the Ardia store that
//! replaces it.
//!
//! - [`AppearanceSettingsSource`] and [`placeholder_appearance_settings`]: `useSettings` of state/browser/hooks and
//!   `updateSettings`, `chooseAddressBar`, `chooseCommandBarPlacement` of state/settings/actions. The placeholder
//!   shares the in-memory settings of the Settings form, so a `SettingToggle` and this pane see one copy.
//! - [`placeholder_app_icons`] and [`choose_app_icon`]: `appIconChoices` and `chooseAppIcon` of
//!   state/settings/paneData.
//! - [`placeholder_ctrl_tab_choice`], [`choose_ctrl_tab`], [`ctrl_tab_custom_query`] and [`set_shortcuts_query`]:
//!   `useCtrlTabChoice`, `chooseCtrlTab`, `ctrlTabCustomQuery` of state/commands/commandShortcuts and
//!   `setShortcutsQuery` of state/settings/searchState.
//! - [`placeholder_interface_scale`] and [`choose_interface_scale`]: `useCurrentInterfaceScale` of
//!   state/settings/interfaceScale and `chooseInterfaceScale` of state/settings/actions.
//! - [`placeholder_theme_corner_radius`]: `look.radii.chrome` of state/config/basePalette, before the tab corner rule.
//! - [`window_buttons_choosable`] and [`has_menu_bar`]: lib/windowChrome and lib/platformFeatures.
//! - [`use_sidebar_high_contrast`]: state/sidebar/textLook, with the system "Increase contrast" off.
//!
//! `RIA_APPEARANCE_STATE` seeds the placeholders once, for a proof render: a comma list of `light`, `dark`,
//! `ctrl-tab-custom`, `minimalism`, `scale-<percent>` and `corners-<points>`.

use std::cell::{Cell, RefCell};

use ria_state::commands::CtrlTabPreset;
use ria_state::kernel::Number;
use ria_state::settings::{Settings, SettingsAppearance, SettingsSidebarTextContrast};
use ria_state::shared::interface_scale::stepped_interface_scale;
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use ria_state::shared::theme_look::RADII;
use rune::Color;

use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};
use crate::settings::form::tokens::ink;
use crate::settings::index::placeholder::placeholder_platform;

/// Every setting the pane reads, and the one write it makes.
pub trait AppearanceSettingsSource {
    /// The settings, as `useSettings` gives them.
    fn settings(&self) -> Settings;
    /// `updateSettings`: change the settings.
    fn update(&self, change: &mut dyn FnMut(&mut Settings));
}

/// The in-memory settings of the Settings form.
pub struct PlaceholderAppearance;

impl AppearanceSettingsSource for PlaceholderAppearance {
    fn settings(&self) -> Settings {
        seed_once();
        placeholder_settings()
    }
    fn update(&self, change: &mut dyn FnMut(&mut Settings)) {
        seed_once();
        update_placeholder_settings(change);
    }
}

/// The settings source of the pane; Ardia defaults until a write changes them.
pub fn placeholder_appearance_settings() -> PlaceholderAppearance {
    PlaceholderAppearance
}

/// `updateSettings` through the pane's source.
pub fn update_settings(change: impl FnOnce(&mut Settings)) {
    let mut change = Some(change);
    placeholder_appearance_settings().update(&mut |s| {
        if let Some(change) = change.take() {
            change(s);
        }
    });
}

/// `useCtrlTabChoice`: a preset, or keys the user set in Shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtrlTabChoice {
    Preset(CtrlTabPreset),
    Custom,
}

/// One app icon (`AppIcon` of state/app/appSettings). The preview is a colour until the native icons land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppIcon {
    pub id: &'static str,
    pub name: &'static str,
    pub preview: Option<Color>,
}

/// `appIconChoices`: the icons and the one in use.
#[derive(Clone, Debug, PartialEq)]
pub struct AppIconChoices {
    pub icons: Vec<AppIcon>,
    pub current: Option<&'static str>,
}

thread_local! {
    static SEEDED: Cell<bool> = const { Cell::new(false) };
    static CTRL_TAB: Cell<CtrlTabChoice> = const { Cell::new(CtrlTabChoice::Preset(CtrlTabPreset::Step)) };
    static APP_ICON: Cell<&'static str> = const { Cell::new("default") };
    static SHORTCUTS_QUERY: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Apply `RIA_APPEARANCE_STATE` once.
fn seed_once() {
    if SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let state = std::env::var("RIA_APPEARANCE_STATE").unwrap_or_default();
    for token in state.split(',').map(str::trim) {
        let number = |prefix: &str| {
            token
                .strip_prefix(prefix)
                .and_then(|n| n.parse::<f64>().ok())
        };
        if token == "ctrl-tab-custom" {
            CTRL_TAB.with(|c| c.set(CtrlTabChoice::Custom));
        }
        let scale = number("scale-");
        let corners = number("corners-");
        update_placeholder_settings(|s| {
            match token {
                "dark" => s.appearance = SettingsAppearance::Dark,
                "light" => s.appearance = SettingsAppearance::Light,
                "minimalism" => s.minimalism_mode = true,
                _ => {}
            }
            if let Some(percent) = scale {
                s.interface_scale = Number(stepped_interface_scale(percent / 100.0));
            }
            if let Some(points) = corners {
                s.tab_corner_radius = Some(Number(points));
            }
        });
    }
}

/// Three named icons, so that the picker shows.
pub fn placeholder_app_icons() -> AppIconChoices {
    AppIconChoices {
        icons: vec![
            AppIcon {
                id: "default",
                name: "Default",
                preview: Some(ink("#8E5A9B", 1.0)),
            },
            AppIcon {
                id: "dark",
                name: "Dark",
                preview: Some(ink("#2B2226", 1.0)),
            },
            AppIcon {
                id: "light",
                name: "Light",
                preview: Some(ink("#EDE6EA", 1.0)),
            },
        ],
        current: Some(APP_ICON.with(Cell::get)),
    }
}

/// `chooseAppIcon`.
pub fn choose_app_icon(id: &'static str) {
    APP_ICON.with(|c| c.set(id));
}

pub fn placeholder_ctrl_tab_choice() -> CtrlTabChoice {
    seed_once();
    CTRL_TAB.with(Cell::get)
}

/// `chooseCtrlTab`.
pub fn choose_ctrl_tab(preset: CtrlTabPreset) {
    CTRL_TAB.with(|c| c.set(CtrlTabChoice::Preset(preset)));
}

/// `ctrlTabCustomQuery`: the keys of the custom Ctrl-Tab binding, as the Shortcuts search reads them.
pub fn ctrl_tab_custom_query() -> String {
    PLATFORM_TERMS.switch_tabs_key.to_owned()
}

/// `setShortcutsQuery`: the query that the Shortcuts pane opens with.
pub fn set_shortcuts_query(query: String) {
    SHORTCUTS_QUERY.with(|q| *q.borrow_mut() = query);
}

/// The query that [`set_shortcuts_query`] left, for the Shortcuts pane.
pub fn shortcuts_query() -> String {
    SHORTCUTS_QUERY.with(|q| q.borrow().clone())
}

/// `useCurrentInterfaceScale`: the scale in force.
pub fn placeholder_interface_scale() -> f64 {
    placeholder_appearance_settings()
        .settings()
        .interface_scale
        .0
}

/// `chooseInterfaceScale`: the nearest step of `scale`.
pub fn choose_interface_scale(scale: f64) {
    update_settings(|s| s.interface_scale = Number(stepped_interface_scale(scale)));
}

/// `look.radii.chrome` of the theme, before a custom tab corner radius.
pub fn placeholder_theme_corner_radius() -> f64 {
    RADII
        .iter()
        .find(|(name, _)| *name == "chrome")
        .map_or(0.0, |(_, value)| *value)
}

/// `windowButtonsChoosable` (lib/windowChrome.ts:20).
pub fn window_buttons_choosable() -> bool {
    placeholder_platform().window_buttons_choosable
}

/// `PLATFORM_FEATURES.menuBar`.
pub fn has_menu_bar() -> bool {
    placeholder_platform().features.menu_bar
}

/// `useSidebarHighContrast` (state/sidebar/textLook.ts:7-12): "high", or "auto" while the system asks for more
/// contrast. The placeholder system never asks.
pub fn use_sidebar_high_contrast(settings: &Settings) -> bool {
    const SYSTEM_INCREASE_CONTRAST: bool = false;
    match settings.sidebar_text_contrast {
        SettingsSidebarTextContrast::High => true,
        SettingsSidebarTextContrast::Auto => SYSTEM_INCREASE_CONTRAST,
        SettingsSidebarTextContrast::Standard => false,
    }
}
