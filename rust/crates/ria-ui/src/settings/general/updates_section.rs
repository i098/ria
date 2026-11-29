// Ported from ardia apps/browser/src/components/settings/panes/UpdatesSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `UpdatesSection`: auto-install, the update channel and the version row.
//!
//! Changes from Ardia:
//! - The updater is [`super::placeholder::UpdaterSource`]; its writes land at once, so `followUpdater` has nothing to
//!   follow and the reload on app activate is the next frame.
//! - "Last checked" uses `long_date` of the crash details page, the date and time in UTC.
//! - The links open in a new tab of the browser window. The source link points to the Ria repository.

use rune::{El, col, el, row};

use super::placeholder::{
    UpdateChannel, UpdaterState, check_now_control, placeholder_engine_version, switch_check_line,
    with_updater,
};
use super::{APP, knob, lit};
use crate::host::{Host, TabAction};
use crate::settings::crash_details::long_date;
use crate::settings::crash_details::placeholder::sharing_copy;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::{Push, SegmentOption, Segmented, Switch, TextButton, TextLook};
use crate::ui::primitives::{Text, spinner};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, use_theme};

/// `REPOSITORY` (UpdatesSection.tsx:17).
const REPOSITORY: &str = "https://github.com/i098/ria";

fn open<S: Host>(s: &mut S, url: String) {
    s.tab(TabAction::NewTab);
    s.tab(TabAction::Go(url));
}

/// The "Install updates automatically" row and, when the build has channels, the "Update channel" row.
fn live_rows<S: Host>(live: &UpdaterState, ready: bool) -> Vec<Option<El>> {
    let theme = use_theme();
    let auto = setting(SettingId::GeneralAutoUpdate);
    let description = format!(
        "{} {} {}",
        auto.description.as_deref().unwrap_or_default(),
        sharing_copy::UPDATE_CHECKS,
        sharing_copy::SWITCH_FILE
    );
    let toggle = Switch::new(ready && live.automatic_checks && live.automatic_downloads)
        .label(auto.title.clone())
        .disabled(!ready)
        .build(&theme, &knob("general.autoUpdate"), |_: &mut S, on| {
            with_updater(|u| u.set_prefs(Some(on), None))
        });
    let mut rows = vec![
        Row::<S>::new()
            .anchor(SettingId::GeneralAutoUpdate)
            .description(description)
            .child(toggle)
            .build(),
    ];
    let Some(channel) = live.channel else {
        return rows;
    };
    let options = vec![
        SegmentOption::new("stable", "Stable"),
        SegmentOption::new("nightly", "Nightly"),
    ];
    let segments = Segmented::new("general-update-channel", options, channel.key()).build(
        &theme,
        move |_: &mut S, next| {
            let channel = if next == "nightly" {
                UpdateChannel::Nightly
            } else {
                UpdateChannel::Stable
            };
            if ready {
                with_updater(|u| u.set_prefs(None, Some(channel)));
            }
        },
    );
    rows.push(
        Row::<S>::new()
            .anchor(SettingId::GeneralUpdateChannel)
            .child(segments)
            .build(),
    );
    rows
}

/// `VersionDetails` (UpdatesSection.tsx:85-101): the status line, the engine version and the links.
fn version_details<S: Host>(status: Option<String>, app_version: &str) -> El {
    let theme = use_theme();
    let detail = |text: String| {
        Text::new(text)
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .build()
    };
    let mut details = col();
    if let Some(status) = status {
        details = details.child(el().mt(space::XXS).child(detail(status)));
    }
    let engines = format!(
        "Chromium {}",
        placeholder_engine_version().unwrap_or("…".to_owned())
    );
    let source = format!("{REPOSITORY}/tree/v{app_version}");
    let links = row()
        .gap(space::ML)
        .mt(space::XS)
        .child(TextButton::new("Source code").look(TextLook::Link).build(
            &theme,
            &lit("general.sourceCode"),
            move |s: &mut S| open(s, source.clone()),
        ))
        .child(TextButton::new("Licenses").look(TextLook::Link).build(
            &theme,
            &lit("general.licenses"),
            |s: &mut S| open(s, "chrome://credits".to_owned()),
        ));
    details
        .child(el().mt(space::XXS).child(detail(engines).selectable(true)))
        .child(links)
}

/// The spinner and the "Check Now" button of the version row (UpdatesSection.tsx:66-79).
fn check_now_button<S: Host>(state: Option<&UpdaterState>) -> El {
    let check_now = check_now_control(state);
    let mut check = row().items_center().gap(space::M);
    if check_now.checking {
        check = check.child(spinner(14.0));
    }
    let pressable = check_now.pressable;
    check.child(
        Push::new(check_now.title)
            .disabled(check_now.disabled)
            .build(&use_theme(), move |_: &mut S| {
                if pressable {
                    with_updater(|u| u.check_for_updates());
                }
            }),
    )
}

/// `UpdatesSection` (UpdatesSection.tsx:19-83).
pub fn updates_section<S: Host>() -> Vec<El> {
    let state = with_updater(|u| u.state());
    let ready = state.as_ref().is_some_and(|s| s.configured);
    let last_check = match state.as_ref().and_then(|s| s.last_check) {
        Some(at) => format!("Last checked {}.", long_date(at as i64)),
        None => "Not checked yet.".to_owned(),
    };
    let status = ready.then(|| switch_check_line(state.as_ref(), APP).unwrap_or(last_check));
    let app_version = env!("CARGO_PKG_VERSION");
    let version = state.as_ref().map_or(app_version.to_owned(), |s| {
        s.display_version.clone().unwrap_or(s.version.clone())
    });
    let mut header = SectionHeader::new().title("Updates");
    if state.is_some() && !ready {
        header = header.description("Updates aren't set up for this build.");
    }
    let mut rows = state
        .as_ref()
        .map(|live| live_rows::<S>(live, ready))
        .unwrap_or_default();
    let mut version_row = Row::<S>::new()
        .anchor(SettingId::GeneralVersion)
        .title(format!("{APP} {version}"))
        .description(version_details::<S>(status, app_version));
    if state.is_some() {
        version_row = version_row.child(check_now_button::<S>(state.as_ref()));
    }
    rows.push(version_row.build());
    header
        .build::<S>()
        .into_iter()
        .chain(group(None, rows))
        .collect()
}
