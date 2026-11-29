// Ported from ardia apps/browser/src/components/settings/panes/AirTrafficSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The parts of `AirTrafficSheet.tsx` that the Automations pane shares (AirTrafficSheet.tsx:10-54): the labels, the
//! profile options and the app and group pickers.
//!
//! Changes from Ardia:
//! - `GroupPicker` and `AppPicker` are the builders [`group_picker`] and [`app_picker`]; each takes the `id` of its
//!   pop-up, unique in the window.
//! - `AppPicker`'s `onChange` gets an [`AppPick`] in place of `SourceApp | null | "other"`.

use std::cell::RefCell;
use std::collections::HashSet;

use ria_state::air_traffic::{AirTrafficRuleOpen, LinkCondition, SourceApp};
use rune::El;

use super::placeholder::{
    pickable_apps, placeholder_route_groups, placeholder_source_apps, source_app_key,
};
use crate::settings::form::placeholder::ProfileSummary;
use crate::ui::controls::{PickOption, PopUp};
use crate::ui::theme::use_theme;

/// `OPEN_LABELS` (AirTrafficSheet.tsx:10).
pub const OPEN_LABELS: [(AirTrafficRuleOpen, &str); 3] = [
    (AirTrafficRuleOpen::Tab, "New tab"),
    (AirTrafficRuleOpen::Window, "New window"),
    (AirTrafficRuleOpen::LittleArdia, "Little Ardia"),
];

/// `OPEN_OPTIONS` (AirTrafficSheet.tsx:11-15), in the order of [`OPEN_LABELS`].
pub const OPEN_OPTIONS: [PickOption; 3] = [
    option("tab", OPEN_LABELS[0].1),
    option("window", OPEN_LABELS[1].1),
    option("littleArdia", OPEN_LABELS[2].1),
];

/// `USED_LAST` (AirTrafficSheet.tsx:16).
pub const USED_LAST: &str = "Profile you used last";
/// The value of the "Profile you used last" choice (AirTrafficSheet.tsx:17).
pub const USED_LAST_VALUE: &str = "";
const ANY: &str = "any";
const OTHER: &str = "other";
/// The value of the "None" group (AirTrafficSheet.tsx:25).
pub const NO_GROUP: &str = "";
/// `CLOSED_GROUP` (AirTrafficSheet.tsx:26).
pub const CLOSED_GROUP: &str = "A closed tab group";

pub(super) const fn option(value: &'static str, title: &'static str) -> PickOption {
    PickOption {
        value,
        title,
        separator_before: false,
    }
}

/// The label of `open`.
pub fn open_label(open: AirTrafficRuleOpen) -> &'static str {
    OPEN_LABELS
        .iter()
        .find(|(o, _)| *o == open)
        .map_or("", |(_, label)| *label)
}

/// The pop-up value of `open`.
pub fn open_value(open: AirTrafficRuleOpen) -> &'static str {
    let index = OPEN_LABELS
        .iter()
        .position(|(o, _)| *o == open)
        .unwrap_or(0);
    OPEN_OPTIONS[index].value
}

/// The open choice of a pop-up value; an unknown value is a new tab.
pub fn open_of(value: &str) -> AirTrafficRuleOpen {
    let index = OPEN_OPTIONS
        .iter()
        .position(|o| o.value == value)
        .unwrap_or(0);
    OPEN_LABELS[index].0
}

/// `conditionLabel` (AirTrafficSheet.tsx:21-22).
pub fn condition_label(when: &LinkCondition) -> String {
    match when {
        LinkCondition::Any => "any link".to_owned(),
        LinkCondition::Site { host } => host.clone(),
        LinkCondition::Pattern { pattern } => pattern.clone(),
        LinkCondition::Contains { text } => format!("containing “{text}”"),
        LinkCondition::Equals { text } => format!("exactly {text}"),
    }
}

/// `fromLabel` (AirTrafficSheet.tsx:23).
pub fn from_label(from: Option<&SourceApp>) -> String {
    from.map_or_else(|| "Any app".to_owned(), |app| format!("From {}", app.name))
}

thread_local! {
    static INTERNED: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// `text` as a `&'static str`, leaked once for each distinct text.
// shortcut: leaks each distinct app key, profile id and group key once because the kit `PopUp` takes static option text; drop it when `PopUp` takes owned text.
pub(super) fn intern(text: &str) -> &'static str {
    INTERNED.with(|set| {
        let mut set = set.borrow_mut();
        if let Some(known) = set.get(text) {
            return *known;
        }
        let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
        set.insert(leaked);
        leaked
    })
}

/// `GroupPicker` (AirTrafficSheet.tsx:28-37): "None", "A closed tab group" when `value` is gone, then the profile's
/// open groups.
pub fn group_picker<S: 'static>(
    id: &'static str,
    profile_id: &str,
    value: &str,
    on_change: impl Fn(&mut S, &'static str) + 'static,
) -> El {
    let groups = placeholder_route_groups(profile_id);
    let value = intern(value);
    let known = value.is_empty() || groups.iter().any(|g| g.key == value);
    let mut options = vec![option(NO_GROUP, "None")];
    if !known {
        options.push(option(value, CLOSED_GROUP));
    }
    options.extend(groups.iter().enumerate().map(|(i, g)| PickOption {
        separator_before: i == 0,
        ..option(g.key, g.name)
    }));
    PopUp::new(id, value, options)
        .min_width(180.0)
        .accessibility_label("Tab group")
        .build(&use_theme(), on_change)
}

/// `profileOptions` (AirTrafficSheet.tsx:39-41): `used_last`, then the profiles.
pub fn profile_options(profiles: &[ProfileSummary], used_last: &'static str) -> Vec<PickOption> {
    let mut options = vec![option(USED_LAST_VALUE, used_last)];
    options.extend(profiles.iter().enumerate().map(|(i, p)| PickOption {
        separator_before: i == 0,
        ..option(p.id, p.name)
    }));
    options
}

/// What an [`app_picker`] reports.
#[derive(Clone, Debug, PartialEq)]
pub enum AppPick {
    Any,
    App(SourceApp),
    /// "Other…": the app is typed.
    Other,
}

/// `AppPicker` (AirTrafficSheet.tsx:43-54): `any_title`, the recent apps, the common apps, then "Other…" when
/// `other` is set. `extras` join the recent apps, so a rule's own app is always listed.
pub fn app_picker<S: 'static>(
    id: &'static str,
    value: Option<&SourceApp>,
    any_title: &'static str,
    other: bool,
    extras: &[Option<SourceApp>],
    on_change: impl Fn(&mut S, AppPick) + 'static,
) -> El {
    let mut wanted = vec![value.cloned()];
    wanted.extend_from_slice(extras);
    let (recent, common) = pickable_apps(&placeholder_source_apps(), &wanted);
    let by_key: Vec<(&'static str, SourceApp)> = recent
        .iter()
        .chain(&common)
        .map(|app| (intern(&source_app_key(app)), app.clone()))
        .collect();
    let mut options = vec![option(ANY, any_title)];
    for list in [&recent, &common] {
        options.extend(list.iter().enumerate().map(|(i, app)| PickOption {
            separator_before: i == 0,
            ..option(intern(&source_app_key(app)), intern(&app.name))
        }));
    }
    if other {
        options.push(option(OTHER, "Other…").separator());
    }
    let value = value.map_or(ANY, |app| intern(&source_app_key(app)));
    PopUp::new(id, value, options)
        .min_width(180.0)
        .build(&use_theme(), move |s: &mut S, key| {
            let pick = match key {
                ANY => AppPick::Any,
                OTHER => AppPick::Other,
                key => by_key
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map_or(AppPick::Any, |(_, app)| AppPick::App(app.clone())),
            };
            on_change(s, pick);
        })
}
