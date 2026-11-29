// Ported from ardia apps/browser/src/components/settings/panes/SiteSettings.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SitesPage` (SiteSettings.tsx:57-122): the global defaults, the sites of the profile and their zoom levels.

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{El, col};

use super::placeholder::with_source;
use super::{percent, site_favicon, site_label};
use crate::host::Host;
use crate::route::Route;
use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};
use crate::settings::form::{Row, SectionHeader, group, profile_sub_page, use_selected_profile};
use crate::ui::controls::{Knob, Push, Switch};
use crate::ui::theme::use_theme;

const BLOCK_AUTOPLAY: &str = "Block autoplay on every site";
const BLOCK_NOTIFICATIONS: &str = "Block requests to send notifications";

thread_local! {
    static AUTOPLAY_KNOB: Knob = Knob::default();
    static NOTIFICATIONS_KNOB: Knob = Knob::default();
}

/// The "All sites" section (SiteSettings.tsx:69-95): nothing when the platform answers neither.
fn all_sites<S: 'static>() -> Vec<El> {
    if !PLATFORM_FEATURES.blocks_autoplay && !PLATFORM_FEATURES.answers_permission_requests {
        return Vec::new();
    }
    let theme = use_theme();
    let settings = placeholder_settings();
    let autoplay = PLATFORM_FEATURES.blocks_autoplay.then(|| {
        let toggle = AUTOPLAY_KNOB.with(|knob| {
            Switch::new(settings.block_autoplay_everywhere)
                .label(BLOCK_AUTOPLAY)
                .build(&theme, knob, |_: &mut S, on| {
                    update_placeholder_settings(|s| s.block_autoplay_everywhere = on)
                })
        });
        Row::<S>::new()
            .title(BLOCK_AUTOPLAY)
            .description("Sites you allow in Site Controls still autoplay. Chromium tabs only.")
            .child(toggle)
            .build()
    });
    let notifications = PLATFORM_FEATURES.answers_permission_requests.then(|| {
        let toggle = NOTIFICATIONS_KNOB.with(|knob| {
            Switch::new(settings.block_notification_requests)
                .label(BLOCK_NOTIFICATIONS)
                .build(&theme, knob, |_: &mut S, on| {
                    update_placeholder_settings(|s| s.block_notification_requests = on)
                })
        });
        Row::<S>::new()
            .title(BLOCK_NOTIFICATIONS)
            .description("Sites that ask are blocked. Sites you already allowed keep sending them.")
            .child(toggle)
            .build()
    });
    SectionHeader::new()
        .title("All sites")
        .description("Defaults for every site. These apply in every profile.")
        .build::<S>()
        .into_iter()
        .chain(group(None, [autoplay.flatten(), notifications.flatten()]))
        .collect()
}

/// `SitesPage` (SiteSettings.tsx:57-122).
pub fn sites_page<S: Host>() -> El {
    let profile = use_selected_profile(None);
    let (origins, levels) = with_source(|s| (s.origins(&profile), s.zoom_levels(&profile)));
    let site_rows: Vec<Option<El>> = match origins {
        None => vec![Row::<S>::new().title(" ").description(" ").build()],
        Some(origins) if origins.is_empty() => vec![
            Row::<S>::new()
                .title("No sites yet")
                .description("Sites appear here after you allow or block something for them.")
                .build(),
        ],
        Some(origins) => origins
            .into_iter()
            .map(|origin| {
                Row::<S>::new()
                    .icon(site_favicon(&origin, 16.0))
                    .title(site_label(&origin))
                    .on_press(move |s: &mut S| {
                        s.ui_mut().open(Route::SettingsSite {
                            origin: origin.clone(),
                        });
                    })
                    .build()
            })
            .collect(),
    };
    let mut page = col()
        .w_full()
        .children(all_sites::<S>())
        .children(
            SectionHeader::new()
                .title("Sites")
                .description("Sites you allowed or blocked something for in this profile.")
                .build::<S>(),
        )
        .children(group(None, site_rows));
    if !levels.is_empty() {
        let theme = use_theme();
        let rows = levels.into_iter().map(|(host, level)| {
            let reset = {
                let (profile, host) = (profile.clone(), host.clone());
                Push::new("Reset").build(&theme, move |_: &mut S| {
                    with_source(|s| s.set_zoom(&profile, &host, 1.0))
                })
            };
            Row::<S>::new()
                .icon(site_favicon(&format!("https://{host}"), 16.0))
                .title(host)
                .description(percent(level))
                .child(reset)
                .build()
        });
        page = page
            .children(SectionHeader::new().title("Zoom levels").build::<S>())
            .children(group(None, rows));
    }
    profile_sub_page(page)
}
