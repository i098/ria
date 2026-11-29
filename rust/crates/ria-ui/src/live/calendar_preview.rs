// Ported from ardia apps/browser/src/components/live/CalendarPreview.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover card of a pinned calendar: today's events, or how to connect the calendar
//! (`components/live/CalendarPreview.tsx`).
//!
//! Changes from Ardia:
//! - The tab is given as its pinned URL, not read from the tab store (`useIsCalendarTab`).
//! - "Connect your calendar" is a Rune text link: only its glyphs take the press, and its hover underline is a
//!   `LinkPaint`, so the note needs no hover state.
//! - The hover fill of an event row is Rune's `.hover` track.

use rune::{El, Link, LinkPaint, Span, col, el, rich, row};

use super::fixture::{
    Attendee, CalendarEvent, DAY, MINUTE, activate, connect_calendar, dismiss_hover,
    is_calendar_url, is_meeting, join_link, join_title, live_fixture, relative_time, short_date,
    start_of_day, time_range,
};
use super::live_item_card::{AVATAR_SIZE, avatar};
use super::tokens::{live_colors, live_type};
use crate::sidebar::kit::icons::refresh_spinner;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Pill, TextButton, TextLook};
use crate::ui::primitives::Text;
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, font, radius, weight};
use crate::ui::theme::tokens::{capsule, space};
use crate::ui::theme::use_theme;

/// The width of the card.
pub const WIDTH: f32 = 300.0;
/// A meeting shows Join from ten minutes before it starts (`JOINABLE_BEFORE_MS`).
const JOINABLE_BEFORE_MS: f64 = 10.0 * MINUTE;
const EVENT_BAR_WIDTH: f32 = 3.0;
const AVATAR_RING: f32 = 1.5;
const UNTITLED: &str = "Untitled event";

/// `useIsCalendarTab` (`CalendarPreview.tsx:18-22`): the tab is a pinned calendar and the preview is on.
pub fn use_is_calendar_tab(pinned_url: Option<&str>) -> bool {
    pinned_url.is_some_and(is_calendar_url) && live_fixture().settings.show_preview
}

/// Today's events that are still to come, all-day ones first (`CalendarPreview.tsx:30-35`): the events that are
/// not cancelled or declined and overlap today, and of those, the ones that have not ended.
pub fn today_events(events: &[CalendarEvent], now: f64) -> (usize, Vec<CalendarEvent>) {
    let start = start_of_day(now);
    let end_of_day = start + DAY - 1.0;
    let today: Vec<&CalendarEvent> = events
        .iter()
        .filter(|e| !e.cancelled && !e.declined && e.start <= end_of_day && e.end > start)
        .collect();
    let upcoming = today.iter().filter(|e| e.end > now);
    let (mut all_day, timed): (Vec<_>, Vec<_>) =
        upcoming.map(|e| (*e).clone()).partition(|e| e.all_day);
    all_day.extend(timed);
    (today.len(), all_day)
}

/// `CalendarPreview` (`CalendarPreview.tsx:26-70`): the body of the card of the pinned calendar `tab_id`.
pub fn calendar_preview_body<S: 'static>(tab_id: &str) -> El {
    let fixture = live_fixture();
    let c = &fixture.calendar;
    // `useNow(15_000)`.
    let now = super::fixture::now_every(15_000.0);
    let connected = c.access.connected();
    let (today, upcoming) = today_events(&c.events, now);

    let body = if !connected {
        sign_in::<S>(c.access.blocked(), c.requesting, c.request_error.as_deref())
    } else if c.last_fetch.is_none() && c.loading {
        empty("Loading events")
    } else if c.error.is_some() && c.last_fetch.is_none() {
        empty("Couldn't load events")
    } else if today == 0 {
        empty("No events today")
    } else if upcoming.is_empty() {
        empty("No more events today")
    } else {
        col().gap(space::XXS).children(upcoming.iter().map(|e| {
            if e.all_day {
                all_day_row(e)
            } else {
                event_row::<S>(e, now, tab_id)
            }
        }))
    };

    let header = row()
        .items_center()
        .mb(space::M)
        .mt(-space::XXS)
        .child(
            Text::new("Today")
                .size(TypeSize::Body)
                .weight(WeightName::Semibold)
                .build(),
        )
        .child(
            Text::new(short_date(now))
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build()
                .ml(space::S),
        )
        .child(el().grow(1.0).shrink())
        .children(connected.then(|| refresh::<S>(c.loading)));
    col().child(header).child(body)
}

/// `Refresh` (`CalendarPreview.tsx:78-84`): the button turns while a fetch runs (A-163).
fn refresh<S: 'static>(spinning: bool) -> El {
    let button = IconButton::new("arrow.clockwise")
        .size(IconSize::S)
        .tooltip("Refresh")
        .build(
            &use_theme(),
            &super::lit("calendar-refresh"),
            |_: &mut S, _| super::fixture::refresh_calendar(),
            None,
        );
    refresh_spinner(spinning, button)
        .mr(-space::S)
        .mt(-space::XS)
        .mb(-space::XS)
}

/// `Empty` (`CalendarPreview.tsx:86-92`).
fn empty(content: &str) -> El {
    rune::text(content.to_owned())
        .font(live_type::empty())
        .color(use_theme().text_secondary)
        .py(space::S)
}

fn detail(content: &str) -> El {
    rune::text(content.to_owned())
        .font(live_type::detail())
        .color(use_theme().text_secondary)
}

/// `OpenSystemSettings` (`CalendarPreview.tsx:102-108`).
fn open_system_settings<S: 'static>() -> El {
    TextButton::new("Open System Settings")
        .look(TextLook::Link)
        .build(
            &use_theme(),
            &super::lit("calendar-settings"),
            |_: &mut S| super::fixture::open_calendar_privacy(),
        )
        .self_start()
}

/// `SignIn` (`CalendarPreview.tsx:110-142`): the blocked note, or the connect link and its failure.
fn sign_in<S: 'static>(blocked: bool, requesting: bool, failure: Option<&str>) -> El {
    let wrap = col().py(space::XS);
    if blocked {
        return wrap
            .child(detail(failure.unwrap_or(
                "Allow Ria in System Settings › Privacy & Security › Calendars to see your meetings here.",
            )))
            .child(open_system_settings::<S>());
    }
    let theme = use_theme();
    let link = if requesting {
        "Connecting…"
    } else {
        "Connect your calendar"
    };
    let content = format!("{link} to see your meetings here and get alerts before they start.");
    let mut note = rich(
        content,
        vec![Span {
            start: 0,
            end: link.len() as u32,
            color: Some(theme.accent),
            ..Span::default()
        }],
    )
    .font(live_type::detail())
    .color(theme.text_secondary);
    if !requesting {
        note = note
            .link(
                Link::new(0..link.len(), "connect").hover(LinkPaint::new().underline(theme.accent)),
            )
            .on_link(|_: &mut S, _, _| connect_calendar());
    }
    let mut wrap = wrap.child(note);
    if let Some(failure) = failure {
        wrap = wrap
            .child(detail(failure).py(space::XS))
            .child(open_system_settings::<S>());
    }
    wrap
}

/// `AllDayRow` (`CalendarPreview.tsx:144-156`).
fn all_day_row(event: &CalendarEvent) -> El {
    row()
        .key(format!("event-{}", event.occurrence))
        .gap(space::M)
        .px(space::XS)
        .h(22.0)
        .items_center()
        .child(
            el().size(7.0, 7.0)
                .radius(radius(RadiusName::Hair))
                .fill(event.color),
        )
        .child(
            Text::new(title_of(event))
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build_fading()
                .h(16.0)
                .grow(1.0)
                .shrink(),
        )
        .child(
            Text::new("All day")
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .build(),
        )
}

fn title_of(event: &CalendarEvent) -> String {
    if event.title.is_empty() {
        UNTITLED.into()
    } else {
        event.title.clone()
    }
}

/// `EventRow` (`CalendarPreview.tsx:162-198`): presses open the calendar; a supported meeting from ten minutes
/// before its start shows Join, else the row shows the other attendees.
fn event_row<S: 'static>(event: &CalendarEvent, now: f64, tab_id: &str) -> El {
    let theme = use_theme();
    let colors = live_colors();
    let link = join_link(event);
    let running = event.start <= now;
    let joinable = link.is_some()
        && is_meeting(event)
        && now >= event.start - JOINABLE_BEFORE_MS
        && now < event.end;
    let others: Vec<Attendee> = event.attendees.iter().filter(|a| !a.me).cloned().collect();
    let past = event.end <= now;

    let range = time_range(event);
    let when = if running {
        "Now".to_owned()
    } else {
        relative_time(event.start, now)
    };
    let caption = format!("{range} · {when}");
    let tab = tab_id.to_owned();
    let mut line = row()
        .key(format!("event-{}", event.occurrence))
        .gap(space::M)
        .py(space::S)
        .px(space::XS)
        .items_center()
        .radius(radius(RadiusName::Tile))
        .hover(theme.row_hover)
        .opacity(if past { 0.5 } else { 1.0 })
        .on_press(move |_: &mut S| {
            dismiss_hover();
            activate(&tab);
        })
        .child(
            el().w(EVENT_BAR_WIDTH)
                .self_stretch()
                .radius(capsule(EVENT_BAR_WIDTH))
                .fill(event.color),
        )
        .child(
            col()
                .gap(space::XXS)
                .grow(1.0)
                .shrink()
                .child(
                    Text::new(title_of(event))
                        .size(TypeSize::Body)
                        .weight(WeightName::Medium)
                        .build_fading()
                        .h(17.0),
                )
                .child(
                    rich(
                        caption,
                        vec![Span {
                            start: range.len() as u32,
                            end: (range.len() + " · ".len() + when.len()) as u32,
                            weight: Some(weight(WeightName::Medium)),
                            color: Some(if running {
                                colors.now
                            } else {
                                theme.text_secondary
                            }),
                            ..Span::default()
                        }],
                    )
                    .font(font(TypeSize::Caption))
                    .color(theme.text_secondary)
                    .truncate(),
                ),
        );
    if !others.is_empty() && !joinable {
        line = line.child(overlapping_avatars(&others));
    }
    if let (true, Some(link)) = (joinable, link) {
        let event = event.clone();
        line = line.child(
            Pill::chip("Join")
                .icon("video.fill")
                .primary(true)
                .build(&use_theme(), move |_: &mut S| {
                    dismiss_hover();
                    super::fixture::join_event(&event, false);
                })
                .help(join_title(Some(link.provider))),
        );
    }
    line
}

/// `OverlappingAvatars` (`CalendarPreview.tsx:206-225`): up to three avatars, each over the last by a third, in a
/// ring of the panel colour, and the count of the rest.
pub fn overlapping_avatars(people: &[Attendee]) -> El {
    let theme = use_theme();
    let shown = &people[..people.len().min(3)];
    let more = people.len() - shown.len();
    row()
        .items_center()
        .children(shown.iter().enumerate().map(|(i, p)| {
            let name = if p.name.is_empty() { &p.email } else { &p.name };
            el().key(format!("avatar-{i}"))
                .ml(if i > 0 { -AVATAR_SIZE * 0.35 } else { 0.0 })
                .radius(AVATAR_SIZE / 2.0 + 1.0)
                .border(AVATAR_RING, theme.panel)
                .child(avatar(name))
        }))
        .children((more > 0).then(|| {
            rune::text(format!("+{more}"))
                .font(live_type::more())
                .color(theme.text_secondary)
                .ml(space::XS)
        }))
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{HOUR, seed_events};
    use super::*;

    #[test]
    fn today_lists_upcoming_events_with_all_day_first() {
        let now = start_of_day(1_795_910_400_000.0) + 12.0 * HOUR;
        let (today, upcoming) = today_events(&seed_events(now), now);
        assert!(today >= upcoming.len());
        let first_timed = upcoming
            .iter()
            .position(|e| !e.all_day)
            .unwrap_or(upcoming.len());
        assert!(
            upcoming[first_timed..].iter().all(|e| !e.all_day),
            "all-day entries come first"
        );
        assert!(
            upcoming
                .iter()
                .all(|e| !e.cancelled && !e.declined && e.end > now)
        );
    }
}
