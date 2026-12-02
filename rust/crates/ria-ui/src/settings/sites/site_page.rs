// Ported from ardia apps/browser/src/components/settings/panes/SiteSettings.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SitePage` (SiteSettings.tsx:124-185): the settings of one site, its zoom, and its reset and clear buttons.

use std::cell::RefCell;

use rune::{El, col};

use super::placeholder::{
    ClearSiteDataResult, SiteSettingType, SiteSettingValue, effective_setting_value,
    offers_site_setting, with_source,
};
use super::{percent, site_favicon, site_label};
use crate::host::Host;
use crate::settings::form::{Row, SectionHeader, group, profile_sub_page, use_selected_profile};
use crate::ui::controls::{PickOption, PopUp, Push};
use crate::ui::theme::use_theme;

/// `SETTING_LABELS` (SiteSettings.tsx:27-45), with the pop-up id of each row.
const SETTING_LABELS: [(SiteSettingType, &str, &str); 17] = [
    (
        SiteSettingType::Popups,
        "Pop-ups and redirects",
        "site-setting-popups",
    ),
    (SiteSettingType::Camera, "Camera", "site-setting-camera"),
    (
        SiteSettingType::Microphone,
        "Microphone",
        "site-setting-microphone",
    ),
    (
        SiteSettingType::Location,
        "Location",
        "site-setting-location",
    ),
    (
        SiteSettingType::Notifications,
        "Notifications",
        "site-setting-notifications",
    ),
    (SiteSettingType::Sound, "Sound", "site-setting-sound"),
    (
        SiteSettingType::Autoplay,
        "Autoplay",
        "site-setting-autoplay",
    ),
    (
        SiteSettingType::Javascript,
        "JavaScript",
        "site-setting-javascript",
    ),
    (SiteSettingType::Images, "Images", "site-setting-images"),
    (
        SiteSettingType::Clipboard,
        "Clipboard",
        "site-setting-clipboard",
    ),
    (
        SiteSettingType::AutomaticDownloads,
        "Automatic downloads",
        "site-setting-automatic-downloads",
    ),
    (SiteSettingType::Cookies, "Cookies", "site-setting-cookies"),
    (SiteSettingType::Midi, "MIDI devices", "site-setting-midi"),
    (
        SiteSettingType::WindowManagement,
        "Window management",
        "site-setting-window-management",
    ),
    (
        SiteSettingType::LocalFonts,
        "Fonts",
        "site-setting-local-fonts",
    ),
    (
        SiteSettingType::StorageAccess,
        "Embedded content",
        "site-setting-storage-access",
    ),
    (
        SiteSettingType::FileSystem,
        "File editing",
        "site-setting-file-system",
    ),
];

/// `VALUE_OPTIONS` (SiteSettings.tsx:47-52).
fn value_options() -> Vec<PickOption> {
    vec![
        PickOption::new("default", "Default"),
        PickOption::new("allow", "Allow"),
        PickOption::new("block", "Block"),
        PickOption::new("ask", "Ask"),
    ]
}

thread_local! {
    /// `status` (SiteSettings.tsx:127): the result of Clear Site Data, with the origin it belongs to, as Ardia
    /// starts each site page with no status.
    static STATUS: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// The status text of a clear: a failed clear counts as `cookies: false` (SiteSettings.tsx:177-178).
pub fn clear_status(result: Result<ClearSiteDataResult, String>) -> String {
    match result.ok().and_then(|r| r.cookies) {
        None => "Site data cleared.".to_owned(),
        Some(n) => format!(
            "Cleared {n} cookie{} and site data.",
            if n == 1 { "" } else { "s" }
        ),
    }
}

/// Clear Site Data of `origin` and keep its status.
pub fn clear_site_data(profile: &str, origin: &str) {
    let status = clear_status(with_source(|s| s.clear_site_data(profile, origin)));
    STATUS.with(|s| *s.borrow_mut() = Some((origin.to_owned(), status)));
}

/// One row per shown setting type, or the "Nothing to change" row (SiteSettings.tsx:148-160).
fn setting_rows<S: 'static>(profile: &str, origin: &str) -> Vec<Option<El>> {
    // A failed load is an empty settings object (SiteSettings.tsx:133).
    let settings = with_source(|s| s.site_settings(profile, origin)).unwrap_or_default();
    let theme = use_theme();
    let shown: Vec<_> = SETTING_LABELS
        .into_iter()
        .filter(|(kind, ..)| settings.contains_key(kind) && offers_site_setting(*kind))
        .collect();
    if shown.is_empty() {
        return vec![
            Row::<S>::new()
                .title("Nothing to change for this site")
                .build(),
        ];
    }
    shown
        .into_iter()
        .map(|(kind, label, id)| {
            let state = settings[&kind];
            let value = if state.is_default {
                SiteSettingValue::Default
            } else {
                state.value
            };
            let (profile, origin) = (profile.to_owned(), origin.to_owned());
            let popup = PopUp::new(id, value.as_str(), value_options())
                .min_width(100.0)
                .build(&theme, move |_: &mut S, picked| {
                    if let Some(picked) = SiteSettingValue::parse(picked) {
                        with_source(|s| s.set_site_setting(&profile, &origin, kind, picked));
                    }
                });
            let mut row = Row::<S>::new().title(label).child(popup);
            if state.is_default {
                let effective = effective_setting_value(kind, &settings).map_or("", |v| v.as_str());
                row = row.description(format!("Default ({effective})"));
            }
            row.build()
        })
        .collect()
}

/// `SitePage` (SiteSettings.tsx:124-185).
pub fn site_page<S: Host>(origin: &str) -> El {
    let profile = use_selected_profile(None);
    let host = site_label(origin).to_owned();
    let zoom = with_source(|s| s.zoom_levels(&profile).get(&host).copied());
    let status = STATUS.with(|s| {
        s.borrow()
            .as_ref()
            .filter(|(o, _)| o == origin)
            .map(|(_, text)| text.clone())
    });
    let theme = use_theme();
    let zoom_row = zoom.map(|level| {
        let (profile, host) = (profile.clone(), host.clone());
        let reset = Push::new("Reset").build(&theme, move |_: &mut S| {
            with_source(|s| s.set_zoom(&profile, &host, 1.0))
        });
        Row::<S>::new()
            .title("Zoom")
            .description(percent(level))
            .child(reset)
            .build()
    });
    let reset_permissions = {
        let (profile, origin) = (profile.clone(), origin.to_owned());
        Push::new("Reset Permissions").build(&theme, move |_: &mut S| {
            with_source(|s| s.reset_site_settings(&profile, &origin))
        })
    };
    let clear = {
        let (profile, origin) = (profile.clone(), origin.to_owned());
        Push::new("Clear Site Data")
            .build(&theme, move |_: &mut S| clear_site_data(&profile, &origin))
    };
    let this_site = [
        zoom_row.flatten(),
        Row::<S>::new()
            .title("Permissions")
            .description("Puts every permission back to its default.")
            .child(reset_permissions)
            .build(),
        Row::<S>::new()
            .title("Site data")
            .description(status.unwrap_or_else(|| {
                "Cookies and storage this site keeps in this profile.".to_owned()
            }))
            .child(clear)
            .build(),
    ];
    profile_sub_page(
        col()
            .w_full()
            .children(
                SectionHeader::new()
                    .title(host)
                    .no_description()
                    .action(site_favicon(origin, 20.0))
                    .build::<S>(),
            )
            .children(group(None, setting_rows::<S>(&profile, origin)))
            .children(SectionHeader::new().title("This site").build::<S>())
            .children(group(None, this_site)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clear_status_counts_cookies_and_a_failure_counts_none() {
        let cleared = |cookies| clear_status(Ok(ClearSiteDataResult { cookies }));
        assert_eq!(cleared(Some(1)), "Cleared 1 cookie and site data.");
        assert_eq!(cleared(Some(3)), "Cleared 3 cookies and site data.");
        assert_eq!(cleared(None), "Site data cleared.");
        assert_eq!(clear_status(Err("no".into())), "Site data cleared.");
    }
}
