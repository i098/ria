// Ported from ardia apps/browser/src/components/settings/panes/ShareDiagnostics.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The crash report details page of Settings › General (issue #273), and the share toggle of the General pane.
//!
//! - [`share_diagnostics_toggle`]: `ShareDiagnosticsToggle`, for the General pane.
//! - [`crash_report_details`]: `CrashReportDetails`, the body of the place General › `crashDetails`.
//! - [`view`]: the screen of the route `settings-crash-details`: the page at the width of a Settings pane, with the
//!   Settings sheet slot over it.
//! - [`reset_id_sheet`] and [`whats_sent`]: the sheets. [`placeholder`]: the stores Ria does not have yet.
//!
//! Changes from Ardia:
//! - `ShareDiagnosticsSection` has no port: nothing in Ardia calls it.
//! - `identityFor` keeps no cache; `anonymous_identity` is cheap and pure.
//! - The status of View My Data lives in this module, as Rune keeps no `useState`. The placeholder export is
//!   synchronous, so the button is never seen disabled while busy.
//! - `RIA_CRASH_DETAILS_SCENE` (see [`placeholder`]) can also open a sheet as the page first lays out: `reset`,
//!   `reset-done` (after the reset) or `whats-sent`.

pub mod placeholder;
pub mod reset_id_sheet;
pub mod whats_sent;

use std::cell::{Cell, RefCell};

use ria_core::identity::anonymous_identity::{AnonymousIdentity, anonymous_identity};
use rune::{Cx, El, ScrollSpec, Tx, col};

use crate::host::Host;
use crate::pages::layout::{local_clock, time_label};
use crate::report::source::format_day;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{
    Row, SectionHeader, anonymous_avatar, group, pane_sub_page, use_settings_colors,
    with_settings_pane,
};
use crate::settings::index::{SettingId, SettingsPane};
use crate::ui::controls::{Knob, Push, Switch};
use crate::ui::theme::{space, use_theme};
use placeholder::{
    SHARING_OFF_TITLE, identity_copy, local_copy, scene, sharing_copy, watch_copy, with_telemetry,
};

/// `AVATAR_SIZE` (ShareDiagnostics.tsx:16).
const AVATAR_SIZE: f32 = 28.0;

thread_local! {
    static TOGGLE_KNOB: Knob = Knob::default();
    /// `status` of `KeptOnThisMac` (ShareDiagnostics.tsx:83): the result of the last View My Data.
    static EXPORT_STATUS: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The scene's sheet was opened.
    static SCENE_DONE: Cell<bool> = const { Cell::new(false) };
}

/// `identityFor` (state/telemetry/privacy.ts:16-20).
pub fn identity_for(install_id: &str) -> AnonymousIdentity {
    anonymous_identity(install_id)
}

/// `shortInstallId` (state/telemetry/identity.ts:29): the first 8 characters.
pub fn short_install_id(id: &str) -> String {
    id.chars().take(8).collect()
}

/// `longDate` (ShareDiagnostics.tsx:18): `December 13 at 3:05 PM` in local time.
pub fn long_date(ms: i64) -> String {
    let clock = local_clock();
    let local = ms + clock.offset_ms(ms);
    format!(
        "{} at {}",
        format_day(local as f64),
        time_label(ms, &*clock)
    )
}

/// `ShareDiagnosticsToggle` (ShareDiagnostics.tsx:20-27): the share row of General, with its toggle (kit A-019).
pub fn share_diagnostics_toggle<S: 'static>() -> Option<El> {
    let sharing = with_telemetry(|t| t.sharing());
    let knob = TOGGLE_KNOB.with(Knob::clone);
    let toggle = Switch::new(sharing).label(sharing_copy::TOGGLE).build(
        &use_theme(),
        &knob,
        |_: &mut S, on| with_telemetry(|t| t.set_sharing(on, "settings")),
    );
    Row::<S>::new()
        .anchor(SettingId::GeneralShareDiagnostics)
        .description(sharing_copy::SUMMARY)
        .child(toggle)
        .build()
}

/// `WatchRow` (ShareDiagnostics.tsx:61-69).
fn watch_row<S: 'static>(report: &str, until: i64, turned_sharing_on: bool) -> Option<El> {
    let until = long_date(until);
    let detail = if turned_sharing_on {
        watch_copy::row_detail(report, &until)
    } else {
        watch_copy::row_detail_already_sharing(report, &until)
    };
    let stop = Push::new(watch_copy::STOP)
        .build(&use_theme(), |_: &mut S| with_telemetry(|t| t.stop_watch()));
    Row::<S>::new()
        .title(watch_copy::ROW_TITLE)
        .description(detail)
        .child(stop)
        .build()
}

/// `IdentityRow` (ShareDiagnostics.tsx:71-80).
fn identity_row<S: Host>(install_id: Option<&str>) -> Option<El> {
    let Some(install_id) = install_id else {
        return Row::<S>::new()
            .title(identity_copy::NO_ID)
            .description(identity_copy::NO_ID_DETAIL)
            .build();
    };
    let AnonymousIdentity { name, avatar } = identity_for(install_id);
    let reset = Push::new(identity_copy::RESET).build(&use_theme(), |s: &mut S| {
        reset_id_sheet::show::<S>(&mut s.ui_mut().settings)
    });
    Row::<S>::new()
        .icon(anonymous_avatar(&avatar, AVATAR_SIZE))
        .title(identity_copy::appear_as(&name))
        .description(identity_copy::id_detail(&short_install_id(install_id)))
        .child(reset)
        .build()
}

/// `save` (ShareDiagnostics.tsx:85-90).
fn view_my_data() {
    let lines = with_telemetry(|t| t.view_my_data());
    let status = lines.map_or_else(
        || local_copy::EXPORT_FAILED.to_owned(),
        local_copy::exported,
    );
    EXPORT_STATUS.with(|s| *s.borrow_mut() = Some(status));
}

/// `KeptOnThisMac` (ShareDiagnostics.tsx:82-101).
fn kept_on_this_mac<S: 'static>() -> Vec<El> {
    let status = EXPORT_STATUS.with(|s| s.borrow().clone());
    let save = Push::new(local_copy::VIEW_DATA).build(&use_theme(), |_: &mut S| view_my_data());
    let row = Row::<S>::new()
        .title(local_copy::VIEW_DATA)
        .description(status.unwrap_or_else(|| local_copy::VIEW_DATA_DETAIL.to_owned()))
        .child(save)
        .build();
    SectionHeader::new()
        .title(local_copy::TITLE)
        .description(local_copy::SUMMARY)
        .build::<S>()
        .into_iter()
        .chain(group(None, [row]))
        .collect()
}

/// `CrashReportDetails` (ShareDiagnostics.tsx:41-59).
pub fn crash_report_details<S: Host>() -> El {
    let (watch, install_id) = with_telemetry(|t| {
        let watch = t
            .watch_report()
            .zip(t.watch_until())
            .map(|(report, until)| (report, until, t.watch_turned_sharing_on()));
        (watch, t.install_id())
    });
    let identity = SectionHeader::new()
        .title("Your anonymous ID")
        .description(sharing_copy::DAILY_COUNT_SHORT)
        .build::<S>();
    let rows = group(
        None,
        [
            watch.and_then(|(report, until, on)| watch_row::<S>(&report, until, on)),
            identity_row::<S>(install_id.as_deref()),
        ],
    );
    let sent = SectionHeader::new()
        .title(sharing_copy::WHATS_SENT)
        .description(format!(
            "Only while “{}” is on, except what’s under “{SHARING_OFF_TITLE}” and “{}”.",
            sharing_copy::TOGGLE,
            sharing_copy::KEPT_ON_THIS_MAC
        ))
        .build::<S>();
    col()
        .w_full()
        .children(identity)
        .children(rows)
        .children(kept_on_this_mac::<S>())
        .children(sent)
        .children(whats_sent::whats_sent_groups::<S>())
        .child(whats_sent::footnote().mt(space::L))
}

/// Open the sheet of the scene once, as the page first lays out.
fn open_scene_sheet<S: Host>(s: &mut S, _rect: [f32; 4], tx: &mut Tx) {
    if SCENE_DONE.replace(true) {
        tx.live_only();
        return;
    }
    let ui = &mut s.ui_mut().settings;
    match scene().as_str() {
        "reset" => reset_id_sheet::show::<S>(ui),
        "reset-done" => {
            reset_id_sheet::show::<S>(ui);
            reset_id_sheet::reset();
        }
        "whats-sent" => whats_sent::show_whats_sent_sheet::<S>(ui),
        _ => tx.live_only(),
    }
}

/// The screen of the route `settings-crash-details`: `PaneSubPage` of `CrashReportDetails` (General.tsx:35-39) in
/// a Settings pane column, with the Settings sheet slot over it.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let page = with_settings_pane(SettingsPane::General, || {
        pane_sub_page(None, crash_report_details::<S>())
    });
    let column = col()
        .w_full()
        .max_w(settings_layout::PANE_MAX_WIDTH)
        .px(space::XXXL)
        .child(page);
    let pane = col()
        .key("settings-crash-details")
        .w_full()
        .h_full()
        .items_center()
        .pb(settings_layout::PANE_BOTTOM)
        .fill(use_settings_colors().window_fill)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_layout_tx(open_scene_sheet::<S>)
        .child(column);
    let mut root = col().w_full().h_full().child(pane);
    if let Some(sheet) = &state.ui().settings.sheet {
        root = root.child(col().absolute(0.0, 0.0).w_full().h_full().child(sheet()));
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_short_id_is_the_first_8_characters() {
        assert_eq!(
            short_install_id("3f9a6c2e-7c1e-4d2a-9b3f-5a1d0e8b7c42"),
            "3f9a6c2e"
        );
        assert_eq!(short_install_id("abc"), "abc");
    }
}
