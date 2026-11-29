// Ported from ardia apps/browser/src/components/settings/panes/AirTrafficSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The link routing rule sheet (issue #269): add or edit a rule that sends links from other apps to a profile.
//!
//! Changes from Ardia:
//! - The sheet is the overlay route `settings-air-traffic`. [`open`] is the "Add Rule…", pencil and "Edit…" of the
//!   Automations pane; [`close`] is `closeSettingsSheet`.
//! - `RIA_AIR_TRAFFIC_SCENE` launches a state of the sheet: `edit` (the placeholder rule), `other` (a typed app),
//!   `pattern` (a pattern condition) or `error` (a site that is not one, saved once).

pub mod pickers;
pub mod placeholder;
pub mod rule_sheet;

pub use pickers::{
    AppPick, CLOSED_GROUP, OPEN_LABELS, OPEN_OPTIONS, USED_LAST, app_picker, condition_label,
    from_label, group_picker, profile_options,
};
pub use rule_sheet::RuleSheet;

use ria_state::air_traffic::AirTrafficRule;
use rune::{Cx, El, TextEdit};

use crate::host::Host;
use crate::route::Route;
use placeholder::placeholder_rule_store;

/// The window's rule sheet.
#[derive(Clone)]
pub struct AirTrafficUi {
    pub sheet: RuleSheet,
}

impl Default for AirTrafficUi {
    /// The sheet in the state `RIA_AIR_TRAFFIC_SCENE` names; an Add sheet without one.
    fn default() -> Self {
        let scene = std::env::var("RIA_AIR_TRAFFIC_SCENE").unwrap_or_default();
        let store = placeholder_rule_store();
        let rule = (scene == "edit")
            .then(|| store.borrow().rules.first().cloned())
            .flatten();
        let mut sheet = RuleSheet::new(rule);
        match scene.as_str() {
            "other" => sheet.pick_app(AppPick::Other),
            "pattern" => {
                sheet.kind = "pattern";
                sheet.text = TextEdit::new("*github*");
            }
            "error" => {
                sheet.kind = "site";
                sheet.text = TextEdit::new("github com");
                sheet.save(&mut *store.borrow_mut());
            }
            _ => {}
        }
        AirTrafficUi { sheet }
    }
}

/// The screen of the route `settings-air-traffic`.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    rule_sheet::view::<S>(&state.ui().air_traffic.sheet)
}

/// Open the sheet: an Add sheet, or an Edit sheet of `rule`.
pub fn open<S: Host>(state: &mut S, rule: Option<AirTrafficRule>) {
    let ui = state.ui_mut();
    ui.air_traffic.sheet = RuleSheet::new(rule);
    ui.open(Route::SettingsAirTraffic);
}

/// `closeSettingsSheet`: close the sheet. The next open starts fresh, as Ardia mounts a new sheet.
pub fn close<S: Host>(state: &mut S) {
    let ui = state.ui_mut();
    ui.overlays
        .retain(|shown| *shown != Route::SettingsAirTraffic);
    ui.air_traffic.sheet = RuleSheet::new(None);
}

fn sheet_mut<S: Host>(state: &mut S) -> &mut RuleSheet {
    &mut state.ui_mut().air_traffic.sheet
}
