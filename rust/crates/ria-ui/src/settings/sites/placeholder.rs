// Ported from ardia apps/browser/src/components/settings/panes/SiteSettings.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the site settings pages read from stores that Ria does not have yet. Each item names the Ardia store that
//! replaces it.
//!
//! - [`SiteSettingsSource`]: `siteOrigins` and `zoomLevels` of state/settings/paneData, and `getSiteSettings`,
//!   `setSiteSetting`, `resetSiteSettings`, `clearSiteData` and `setZoom` of state/site/siteSettings.
//! - [`offers_site_setting`] and [`effective_setting_value`]: state/site/siteControls.
//! - The global defaults (`blockAutoplayEverywhere`, `blockNotificationRequests`) are the Settings form's
//!   placeholder settings; the platform flags are `ria_state::shared::platform_features::PLATFORM_FEATURES`.
//!
//! [`PlaceholderSites`] keeps every value in memory, so each write shows at once.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use ria_state::shared::platform_features::PLATFORM_FEATURES;

use crate::settings::form::placeholder::placeholder_settings;

/// `SiteSettingType`: the types that the site page lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SiteSettingType {
    Popups,
    Camera,
    Microphone,
    Location,
    Notifications,
    Sound,
    Autoplay,
    Javascript,
    Images,
    Clipboard,
    AutomaticDownloads,
    Cookies,
    Midi,
    WindowManagement,
    LocalFonts,
    StorageAccess,
    FileSystem,
}

impl SiteSettingType {
    pub const ALL: [SiteSettingType; 17] = [
        SiteSettingType::Popups,
        SiteSettingType::Camera,
        SiteSettingType::Microphone,
        SiteSettingType::Location,
        SiteSettingType::Notifications,
        SiteSettingType::Sound,
        SiteSettingType::Autoplay,
        SiteSettingType::Javascript,
        SiteSettingType::Images,
        SiteSettingType::Clipboard,
        SiteSettingType::AutomaticDownloads,
        SiteSettingType::Cookies,
        SiteSettingType::Midi,
        SiteSettingType::WindowManagement,
        SiteSettingType::LocalFonts,
        SiteSettingType::StorageAccess,
        SiteSettingType::FileSystem,
    ];

    /// The value the engine uses when the site has none of its own (Chromium's defaults).
    fn engine_default(self) -> SiteSettingValue {
        match self {
            SiteSettingType::Popups => SiteSettingValue::Block,
            SiteSettingType::Sound
            | SiteSettingType::Autoplay
            | SiteSettingType::Javascript
            | SiteSettingType::Images
            | SiteSettingType::Cookies => SiteSettingValue::Allow,
            _ => SiteSettingValue::Ask,
        }
    }
}

/// `SiteSettingValue`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteSettingValue {
    Default,
    Allow,
    Block,
    Ask,
}

impl SiteSettingValue {
    pub const ALL: [SiteSettingValue; 4] = [
        SiteSettingValue::Default,
        SiteSettingValue::Allow,
        SiteSettingValue::Block,
        SiteSettingValue::Ask,
    ];

    /// The value as Ardia writes it: `default`, `allow`, `block` or `ask`.
    pub fn as_str(self) -> &'static str {
        match self {
            SiteSettingValue::Default => "default",
            SiteSettingValue::Allow => "allow",
            SiteSettingValue::Block => "block",
            SiteSettingValue::Ask => "ask",
        }
    }

    pub fn parse(value: &str) -> Option<SiteSettingValue> {
        SiteSettingValue::ALL
            .into_iter()
            .find(|v| v.as_str() == value)
    }
}

/// One entry of `SiteSettings`: the value and whether it is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingState {
    pub value: SiteSettingValue,
    pub is_default: bool,
}

/// `SiteSettings`: the empty map is Ardia's `{}` after a failed load.
pub type SiteSettings = BTreeMap<SiteSettingType, SettingState>;

/// `ClearSiteDataResult`: `cookies` is `None` where Ardia has `false`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClearSiteDataResult {
    pub cookies: Option<u32>,
}

/// The site settings store of a profile. A failed call returns `Err` with its reason.
pub trait SiteSettingsSource {
    /// `siteOrigins`: `None` while the list loads.
    fn origins(&self, profile: &str) -> Option<Vec<String>>;
    /// `zoomLevels`: the zoom level of each host, sorted by host.
    fn zoom_levels(&self, profile: &str) -> BTreeMap<String, f64>;
    fn site_settings(&self, profile: &str, origin: &str) -> Result<SiteSettings, String>;
    fn set_site_setting(
        &mut self,
        profile: &str,
        origin: &str,
        kind: SiteSettingType,
        value: SiteSettingValue,
    );
    fn reset_site_settings(&mut self, profile: &str, origin: &str);
    fn clear_site_data(
        &mut self,
        profile: &str,
        origin: &str,
    ) -> Result<ClearSiteDataResult, String>;
    /// Level 1 removes the host's zoom level.
    fn set_zoom(&mut self, profile: &str, host: &str, level: f64);
}

/// The in-memory store.
// shortcut: one store for every profile, replace when state/site/siteSettings lands.
#[derive(Clone, Debug, Default)]
pub struct PlaceholderSites {
    /// The values each origin set; a type that is not here is the default.
    set: BTreeMap<String, BTreeMap<SiteSettingType, SiteSettingValue>>,
    zooms: BTreeMap<String, f64>,
    cookies: HashMap<String, u32>,
    /// The origins list never finishes loading.
    loading: bool,
    /// Every site call fails.
    failing: bool,
}

/// `placeholder_sites`: three origins, two zoom levels; example.com has set and default values.
pub fn placeholder_sites() -> PlaceholderSites {
    use SiteSettingType as T;
    use SiteSettingValue as V;
    let mut sites = PlaceholderSites::default();
    for (origin, values) in [
        (
            "https://example.com",
            vec![
                (T::Camera, V::Allow),
                (T::Notifications, V::Block),
                (T::Popups, V::Allow),
            ],
        ),
        ("https://github.com", vec![(T::Microphone, V::Block)]),
        ("https://maps.google.com", vec![(T::Location, V::Allow)]),
    ] {
        sites
            .set
            .insert(origin.to_owned(), values.into_iter().collect());
    }
    sites.zooms.insert("example.com".to_owned(), 1.1);
    sites.zooms.insert("github.com".to_owned(), 1.25);
    sites.cookies.insert("https://example.com".to_owned(), 3);
    sites.cookies.insert("https://github.com".to_owned(), 1);
    sites
}

impl PlaceholderSites {
    /// The store of a `RIA_SITE_SETTINGS_SCENE`: `empty` (no sites, no zoom), `loading` (the list never loads) and
    /// `failed` (every site call fails). Any other value is [`placeholder_sites`].
    pub fn for_scene(scene: &str) -> PlaceholderSites {
        match scene {
            "empty" => PlaceholderSites::default(),
            "loading" => PlaceholderSites {
                loading: true,
                ..placeholder_sites()
            },
            "failed" => PlaceholderSites {
                failing: true,
                ..placeholder_sites()
            },
            _ => placeholder_sites(),
        }
    }
}

impl SiteSettingsSource for PlaceholderSites {
    fn origins(&self, _profile: &str) -> Option<Vec<String>> {
        (!self.loading).then(|| {
            self.set
                .iter()
                .filter(|(_, values)| !values.is_empty())
                .map(|(origin, _)| origin.clone())
                .collect()
        })
    }

    fn zoom_levels(&self, _profile: &str) -> BTreeMap<String, f64> {
        self.zooms.clone()
    }

    fn site_settings(&self, _profile: &str, origin: &str) -> Result<SiteSettings, String> {
        if self.failing {
            return Err("placeholder load failure".to_owned());
        }
        let set = self.set.get(origin);
        Ok(SiteSettingType::ALL
            .into_iter()
            .map(|kind| {
                let state = match set.and_then(|s| s.get(&kind)) {
                    Some(&value) => SettingState {
                        value,
                        is_default: false,
                    },
                    None => SettingState {
                        value: kind.engine_default(),
                        is_default: true,
                    },
                };
                (kind, state)
            })
            .collect())
    }

    fn set_site_setting(
        &mut self,
        _profile: &str,
        origin: &str,
        kind: SiteSettingType,
        value: SiteSettingValue,
    ) {
        let values = self.set.entry(origin.to_owned()).or_default();
        if value == SiteSettingValue::Default {
            values.remove(&kind);
        } else {
            values.insert(kind, value);
        }
    }

    fn reset_site_settings(&mut self, _profile: &str, origin: &str) {
        self.set.remove(origin);
    }

    fn clear_site_data(
        &mut self,
        _profile: &str,
        origin: &str,
    ) -> Result<ClearSiteDataResult, String> {
        if self.failing {
            return Err("placeholder clear failure".to_owned());
        }
        Ok(ClearSiteDataResult {
            cookies: Some(self.cookies.remove(origin).unwrap_or(0)),
        })
    }

    fn set_zoom(&mut self, _profile: &str, host: &str, level: f64) {
        if level == 1.0 {
            self.zooms.remove(host);
        } else {
            self.zooms.insert(host.to_owned(), level);
        }
    }
}

/// The value of `RIA_SITE_SETTINGS_SCENE`, empty without it.
pub fn scene() -> String {
    std::env::var("RIA_SITE_SETTINGS_SCENE").unwrap_or_default()
}

thread_local! {
    static SOURCE: Rc<RefCell<dyn SiteSettingsSource>> =
        Rc::new(RefCell::new(PlaceholderSites::for_scene(&scene())));
}

/// Read or write the store the pages show.
pub fn with_source<R>(f: impl FnOnce(&mut dyn SiteSettingsSource) -> R) -> R {
    SOURCE.with(|s| f(&mut *s.borrow_mut()))
}

/// `offersSiteSetting` (siteControls.ts:24).
pub fn offers_site_setting(kind: SiteSettingType) -> bool {
    kind != SiteSettingType::Autoplay || PLATFORM_FEATURES.blocks_autoplay
}

/// `effectiveSettingValue` (siteControls.ts:48-52): autoplay at its default is blocked while
/// `blockAutoplayEverywhere` is on.
pub fn effective_setting_value(
    kind: SiteSettingType,
    settings: &SiteSettings,
) -> Option<SiteSettingValue> {
    let state = settings.get(&kind)?;
    let blocked_by_default = kind == SiteSettingType::Autoplay
        && state.is_default
        && placeholder_settings().block_autoplay_everywhere;
    Some(if blocked_by_default {
        SiteSettingValue::Block
    } else {
        state.value
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_or_default_write_drops_the_site_from_the_list() {
        let mut sites = placeholder_sites();
        let origins = |s: &PlaceholderSites| s.origins("p-1").unwrap();
        assert_eq!(origins(&sites).len(), 3);
        sites.reset_site_settings("p-1", "https://github.com");
        sites.set_site_setting(
            "p-1",
            "https://maps.google.com",
            SiteSettingType::Location,
            SiteSettingValue::Default,
        );
        assert_eq!(origins(&sites), ["https://example.com"]);
        let settings = sites.site_settings("p-1", "https://example.com").unwrap();
        assert_eq!(settings.len(), 17);
        assert!(!settings[&SiteSettingType::Camera].is_default);
        assert!(settings[&SiteSettingType::Microphone].is_default);
    }

    #[test]
    fn clearing_counts_cookies_once_and_zoom_1_removes_the_host() {
        let mut sites = placeholder_sites();
        let clear = |s: &mut PlaceholderSites| s.clear_site_data("p-1", "https://example.com");
        assert_eq!(
            clear(&mut sites),
            Ok(ClearSiteDataResult { cookies: Some(3) })
        );
        assert_eq!(
            clear(&mut sites),
            Ok(ClearSiteDataResult { cookies: Some(0) })
        );
        sites.set_zoom("p-1", "github.com", 1.0);
        assert_eq!(
            sites.zoom_levels("p-1").into_keys().collect::<Vec<_>>(),
            ["example.com"]
        );
    }
}
