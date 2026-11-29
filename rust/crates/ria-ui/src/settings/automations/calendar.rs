// Ported from ardia apps/browser/src/components/settings/panes/CalendarSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `CalendarSection`: calendar access, meeting alerts, the countdown and the active calendars.
//!
//! Changes from Ardia:
//! - The calendar rows' `shown` rules read `env.calendar_access`, so the section writes the access it shows there.

use ria_state::kernel::Number;
use ria_state::live::{CalendarSettings, CalendarSettingsAlertCondition};
use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{El, col, el, row};

use super::placeholder::{
    CalendarAccess, CalendarSource, CalendarState, SystemCalendar, auto_group_meeting_tabs,
    placeholder_calendar, set_auto_group_meeting_tabs,
};
use super::{knob, toggle};
use crate::host::Host;
use crate::settings::form::placeholder::update_placeholder_env;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::SettingId;
use crate::settings::theme::theme_controls::hex_color;
use crate::ui::controls::{Checkbox, ClickModifiers, PickOption, PopUp, Push, PushKind};
use crate::ui::primitives::{Text, empty_state};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, use_theme};

/// `ALERT_LEADS` (meetings.ts:198-206).
const ALERT_LEADS: [(&str, &str); 7] = [
    ("never", "Never"),
    ("start", "At Meeting Start"),
    ("1", "One Minute Before"),
    ("2", "Two Minutes Before"),
    ("3", "Three Minutes Before"),
    ("5", "Five Minutes Before"),
    ("10", "Ten Minutes Before"),
];
/// `COUNTDOWN_OFF` (CalendarSection.tsx:12).
const COUNTDOWN_OFF: &str = "off";
/// `COUNTDOWN_OPTIONS` (CalendarSection.tsx:13-16): "Off", then `COUNTDOWN_LEADS` with `countdownLeadTitle`.
const COUNTDOWN_OPTIONS: [(&str, &str); 6] = [
    (COUNTDOWN_OFF, "Off"),
    ("5", "5 Minutes Before"),
    ("10", "10 Minutes Before"),
    ("15", "15 Minutes Before"),
    ("30", "30 Minutes Before"),
    ("60", "1 Hour Before"),
];
const BLOCKED: &str = "Ardia isn't allowed to read your calendars. Allow it in System Settings › Privacy & Security › Calendars.";
/// The popups' `minWidth` (CalendarSection.tsx:64).
const POP_UP_WIDTH: f32 = 170.0;
/// `CALENDAR_COLOR` (CalendarSection.tsx:126).
const DOT: f32 = 10.0;

fn options(list: &[(&'static str, &'static str)], separator_at: usize) -> Vec<PickOption> {
    list.iter()
        .enumerate()
        .map(|(i, &(value, title))| {
            let option = PickOption::new(value, title);
            if i == separator_at {
                option.separator()
            } else {
                option
            }
        })
        .collect()
}

fn privacy_button<S: Host>() -> El {
    Push::new("Open System Settings").build(&use_theme(), |_: &mut S| {
        placeholder_calendar().borrow().open_privacy()
    })
}

/// `CalendarSection` (CalendarSection.tsx:18-21): nothing where the platform has no calendar.
pub fn calendar_section<S: Host>() -> Option<El> {
    if !PLATFORM_FEATURES.calendar {
        return None;
    }
    let source = placeholder_calendar();
    let source = source.borrow();
    let state = source.state();
    let settings = &state.settings;
    let theme = use_theme();
    let connected = state.access.connected();
    update_placeholder_env(|env| env.calendar_access = connected);

    let alert = PopUp::new(
        "automations-meeting-alert",
        ALERT_LEADS
            .iter()
            .find(|(value, _)| *value == settings.alert_lead)
            .map_or("", |&(value, _)| value),
        options(&ALERT_LEADS, 1),
    )
    .min_width(POP_UP_WIDTH)
    .build(&theme, |_: &mut S, lead| {
        placeholder_calendar()
            .borrow_mut()
            .update_settings(&|s| s.alert_lead = lead.to_owned())
    });
    let condition_value = match settings.alert_condition {
        CalendarSettingsAlertCondition::Always => "always",
        CalendarSettingsAlertCondition::ActiveOnly => "activeOnly",
    };
    let mut condition = PopUp::new(
        "automations-alert-condition",
        condition_value,
        vec![
            PickOption::new("always", "Always"),
            PickOption::new("activeOnly", "Only When Active"),
        ],
    )
    .min_width(POP_UP_WIDTH);
    if settings.alert_lead == "never" {
        condition = condition.disabled();
    }
    let condition = condition.build(&theme, |_: &mut S, value| {
        let condition = if value == "activeOnly" {
            CalendarSettingsAlertCondition::ActiveOnly
        } else {
            CalendarSettingsAlertCondition::Always
        };
        placeholder_calendar()
            .borrow_mut()
            .update_settings(&|s| s.alert_condition = condition)
    });
    let preview = toggle::<S>(
        &knob("calendar-preview"),
        settings.show_preview,
        "Show calendar preview",
        |_, on| {
            placeholder_calendar()
                .borrow_mut()
                .update_settings(&|s| s.show_preview = on)
        },
    );
    let countdown = countdown_pop_up::<S>(settings);
    let group_tabs = toggle::<S>(
        &knob("group-meeting-tabs"),
        auto_group_meeting_tabs(),
        "Group tabs for meetings",
        |_, on| set_auto_group_meeting_tabs(on),
    );

    let rows = [
        access_row::<S>(state),
        Row::<S>::new()
            .anchor(SettingId::AutomationsMeetingAlert)
            .child(alert)
            .build(),
        Row::<S>::new()
            .anchor(SettingId::AutomationsMeetingAlertCondition)
            .child(condition)
            .build(),
        Row::<S>::new()
            .anchor(SettingId::AutomationsCalendarPreview)
            .child(preview)
            .build(),
        Row::<S>::new()
            .anchor(SettingId::AutomationsCountdown)
            .child(countdown)
            .build(),
        Row::<S>::new()
            .anchor(SettingId::AutomationsGroupMeetingTabs)
            .child(group_tabs)
            .build(),
    ];
    let mut section = col()
        .w_full()
        .children(
            SectionHeader::new()
                .title("Calendar")
                .description("Pin a calendar to see your day, a countdown and meeting alerts. Uses the Calendar app's accounts.")
                .build::<S>(),
        )
        .children(group(None, rows));

    if connected {
        section = section.children(active_calendars::<S>(state));
    }
    Some(section)
}

/// The calendar access row (CalendarSection.tsx:23-48): the state, and a way to connect or unblock.
fn access_row<S: Host>(state: &CalendarState) -> Option<El> {
    let theme = use_theme();
    let connected = state.access.connected();
    let blocked = state.access.blocked();
    let count = state.calendars.len();
    let description = match state.access {
        CalendarAccess::Fixture => "Development build: using calendar-fixture.json".to_owned(),
        _ if connected => match count {
            1 => "Connected · 1 calendar".to_owned(),
            n => format!("Connected · {n} calendars"),
        },
        _ if blocked => state
            .request_error
            .clone()
            .unwrap_or_else(|| BLOCKED.to_owned()),
        _ => state
            .request_error
            .clone()
            .unwrap_or_else(|| "Not connected".to_owned()),
    };
    let mut access = Row::<S>::new()
        .anchor(SettingId::AutomationsCalendarAccess)
        .description(description);
    if blocked {
        access = access.child(privacy_button::<S>());
    } else if !connected {
        let mut buttons = row().gap(space::S);
        if state.request_error.is_some() {
            buttons = buttons.child(privacy_button::<S>());
        }
        let title = if state.requesting {
            "Connecting…"
        } else {
            "Connect Calendar…"
        };
        buttons = buttons.child(
            Push::new(title)
                .kind(PushKind::Primary)
                .disabled(state.requesting)
                .build(&theme, |_: &mut S| {
                    placeholder_calendar().borrow_mut().connect()
                }),
        );
        access = access.child(buttons);
    }
    access.build()
}

/// The countdown pop-up (CalendarSection.tsx:74-86): "Off", or the lead of the countdown.
fn countdown_pop_up<S: Host>(settings: &CalendarSettings) -> El {
    let lead = settings.countdown_lead.0.to_string();
    let value = if settings.show_time_to_next {
        COUNTDOWN_OPTIONS
            .iter()
            .find(|(value, _)| *value == lead)
            .map_or(COUNTDOWN_OFF, |&(value, _)| value)
    } else {
        COUNTDOWN_OFF
    };
    PopUp::new(
        "automations-countdown",
        value,
        options(&COUNTDOWN_OPTIONS, 1),
    )
    .min_width(POP_UP_WIDTH)
    .accessibility_label("Countdown to next meeting")
    .build(&use_theme(), |_: &mut S, value| {
        let lead: Option<f64> = value.parse().ok();
        placeholder_calendar()
            .borrow_mut()
            .update_settings(&|s| match lead {
                Some(minutes) => {
                    s.show_time_to_next = true;
                    s.countdown_lead = Number(minutes);
                }
                None => s.show_time_to_next = false,
            })
    })
}

/// The active calendars of a connected calendar (CalendarSection.tsx:95-104), or "No calendars found".
fn active_calendars<S: Host>(state: &CalendarState) -> Vec<El> {
    if state.calendars.is_empty() {
        return vec![el().w_full().mt(space::L).child(empty_state(
            "calendar",
            "No calendars found",
            Some("Add accounts in the Calendar app."),
        ))];
    }
    let hidden = &state.settings.hidden_calendar_ids;
    let (owned, others): (Vec<&SystemCalendar>, Vec<&SystemCalendar>) =
        state.calendars.iter().partition(|c| c.owned);
    SectionHeader::new()
        .title("Active calendars")
        .description("Meetings from unchecked calendars don't show or alert.")
        .build::<S>()
        .into_iter()
        .chain(group(
            None,
            [
                calendar_list::<S>("My Calendars", &owned, hidden),
                calendar_list::<S>("Other Calendars", &others, hidden),
            ],
        ))
        .collect()
}

/// `CalendarList` (CalendarSection.tsx:106-122): nothing for no calendars.
fn calendar_list<S: Host>(
    title: &str,
    calendars: &[&SystemCalendar],
    hidden: &[String],
) -> Option<El> {
    if calendars.is_empty() {
        return None;
    }
    let theme = use_theme();
    let rows = calendars.iter().filter_map(|c| {
        let id = c.id.clone();
        let check = Checkbox::new(!hidden.contains(&c.id))
            .label(c.title.clone())
            .build(
                &theme,
                Some(move |_: &mut S, on: bool, _: ClickModifiers| {
                    placeholder_calendar().borrow_mut().set_hidden(&id, !on)
                }),
            );
        let dot = el()
            .size(DOT, DOT)
            .radius(radius(RadiusName::Hair))
            .fill(hex_color(&c.color));
        Row::<S>::new()
            .icon(dot)
            .title(check)
            .description(c.account.clone())
            .build()
    });
    Some(
        col()
            .w_full()
            .py(space::S)
            .child(
                el().ml(space::L).mb(space::XXS).child(
                    Text::new(title)
                        .size(TypeSize::Caption)
                        .weight(WeightName::Semibold)
                        .tone(|r| r.text_secondary)
                        .build(),
                ),
            )
            .children(rows),
    )
}
