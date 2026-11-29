// Ported from ardia apps/browser/src/components/live/MeetingAlert.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The alert of a meeting that is about to start, beside the pinned calendar (`components/live/MeetingAlert.tsx`).
//!
//! Changes from Ardia:
//! - `measureRow` is asynchronous in Ardia; the placeholder window holds the measured row of the pinned calendar.
//! - The card is keyed by the occurrence, so a new event mounts a new card and plays the entrance again.
//! - Rune plays an entrance only in a commit that input caused (`El::transition`); an alert that a timer opens
//!   lands at once until the store wakes the window with `Tx::animated`.

use rune::{El, Span, SpringPair, Transition, col, el, rich, row};

use super::calendar_preview::overlapping_avatars;
use super::fixture::{
    AlertWindow, Anchor, Attendee, CalendarEvent, activate, attendees_label, dismiss, guests_label,
    join_event, join_link, join_title, live_fixture, now_every, related_links, relative_time,
    time_range,
};
use super::tokens::{live_colors, live_motion};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Pill, PillSize};
use crate::ui::primitives::Text;
use crate::ui::theme::look::{
    RadiusName, TypeSize, WeightName, font, prose_line_height, radius, weight,
};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// The width of the alert.
pub const WIDTH: f32 = 300.0;
const EDGE: f32 = space::M;
const CALENDAR_DOT: f32 = 8.0;

/// `[left, top]` of the alert (`MeetingAlert.tsx:59-61`): beside the row of the pinned calendar on the side away
/// from the sidebar edge, or the top right of the page when the row is not measured.
pub fn alert_position(window: &AlertWindow, anchor: Option<&Anchor>) -> [f32; 2] {
    match anchor {
        Some(a) => {
            let (x, y, width) = (a.x.0 as f32, a.y.0 as f32, a.width.0 as f32);
            let left = if window.sidebar_right {
                x - EDGE - WIDTH
            } else {
                x + width + EDGE
            };
            [left, EDGE.max(y - 4.0)]
        }
        None => {
            let sidebar = if window.sidebar_right && window.sidebar_shown {
                window.sidebar_width
            } else {
                0.0
            };
            [EDGE.max(window.width - sidebar - WIDTH - 14.0), 52.0]
        }
    }
}

/// `MeetingAlert` (`MeetingAlert.tsx:21-26`): the card of the alert event, in the focused window only.
pub fn meeting_alert<S: 'static>() -> Option<El> {
    let fixture = live_fixture();
    let event = fixture.alert.as_ref()?;
    if !fixture.window.focused {
        return None;
    }
    Some(alert_card::<S>(
        event,
        &fixture.window,
        fixture
            .calendar
            .calendars
            .iter()
            .find(|c| c.id == event.calendar_id)
            .map(|c| c.title.as_str()),
    ))
}

/// `AlertCard` (`MeetingAlert.tsx:28-122`).
fn alert_card<S: 'static>(
    event: &CalendarEvent,
    window: &AlertWindow,
    calendar_name: Option<&str>,
) -> El {
    // `useNow(15_000)`.
    let now = now_every(15_000.0);
    // `measureRow` runs only for a pinned calendar in a shown sidebar.
    let anchor = (window.calendar_tab.is_some() && window.sidebar_shown)
        .then_some(window.calendar_row.as_ref())
        .flatten();
    let [left, top] = alert_position(window, anchor);
    let people: Vec<Attendee> = event.attendees.iter().filter(|a| !a.me).cloned().collect();

    let title = if event.title.is_empty() {
        "Untitled event".to_owned()
    } else {
        event.title.clone()
    };
    let heading = col()
        .gap(space::XXS)
        .child(
            Text::new(title)
                .size(TypeSize::Title)
                .weight(WeightName::Semibold)
                .line_height(prose_line_height::body())
                .lines(2)
                .build(),
        )
        .child(
            Text::new(time_range(event))
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        );

    let guests = (!people.is_empty()).then(|| {
        let who = attendees_label(event);
        row()
            .gap(space::M)
            .items_center()
            .child(overlapping_avatars(&people))
            .child(
                Text::new(if who.is_empty() {
                    guests_label(event)
                } else {
                    who
                })
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .lines(1)
                .build()
                .grow(1.0)
                .shrink(),
            )
    });

    let theme = use_theme();
    // The surface waits for the kit panel of #226 (`radius.sheet`, `shadow.sheet`); until then it is a plain panel.
    let card = col()
        .padding(space::L)
        .gap(space::M)
        .radius(radius(RadiusName::Sheet))
        .fill(theme.panel)
        .border(1.0, theme.panel_border)
        .child(alert_header::<S>(event, now, calendar_name))
        .child(heading)
        .children(guests)
        .child(alert_actions::<S>(event, window.calendar_tab.clone()));

    el().key(format!("meeting-alert-{}", event.occurrence))
        .absolute(left, top)
        .w(WIDTH)
        // A-160: opacity, a rise of 10 points and a scale from 0.97 on `springs.bouncy`; no exit.
        .transition(Transition::asymmetric(
            Transition::offset(0.0, -10.0)
                .combined(Transition::scale(0.97))
                .combined(Transition::opacity())
                .springs(SpringPair::new(
                    live_motion::ALERT_SPRING.rune(),
                    live_motion::ALERT_SPRING.rune(),
                )),
            Transition::none(),
        ))
        .child(card)
}

/// The lead line of the alert (`MeetingAlert.tsx:76-92`): the colour dot, the time and calendar, and Ignore.
fn alert_header<S: 'static>(event: &CalendarEvent, now: f64, calendar_name: Option<&str>) -> El {
    let theme = use_theme();
    let colors = live_colors();
    let running = event.start <= now;
    let when = if running {
        "Now".to_owned()
    } else {
        relative_time(event.start, now)
    };
    let suffix = calendar_name
        .map(|name| format!(" · {name}"))
        .unwrap_or_default();
    let mut caption = font(TypeSize::Caption);
    caption.weight = weight(WeightName::Medium);
    let lead = rich(
        format!("{when}{suffix}"),
        vec![Span {
            start: when.len() as u32,
            end: (when.len() + suffix.len()) as u32,
            weight: Some(weight(WeightName::Regular)),
            color: Some(theme.text_secondary),
            ..Span::default()
        }],
    )
    .font(caption)
    .color(if running {
        colors.now
    } else {
        theme.text_secondary
    })
    .truncate()
    .grow(1.0)
    .shrink();

    let occurrence = event.occurrence.clone();
    let close = IconButton::new("xmark")
        .size(IconSize::Xs)
        .tooltip("Ignore")
        .build(
            &theme,
            &super::lit("alert-ignore"),
            move |_: &mut S, _| dismiss(&occurrence),
            None,
        )
        .mr(-space::XS)
        .mt(-space::XXS);

    row()
        .gap(space::S)
        .items_center()
        .child(
            el().size(CALENDAR_DOT, CALENDAR_DOT)
                .radius(radius(RadiusName::Hair))
                .fill(event.color),
        )
        .child(lead)
        .child(close)
}

/// The buttons of the alert (`MeetingAlert.tsx:98-118`): Join or View Event, then Open All and Join.
fn alert_actions<S: 'static>(event: &CalendarEvent, calendar_tab: Option<String>) -> El {
    let theme = use_theme();
    let link = join_link(event);
    let related = related_links(event);
    let mut actions = col().gap(space::S).mt(space::XXS);
    if let Some(link) = &link {
        let event = event.clone();
        actions = actions.child(
            Pill::chip(join_title(Some(link.provider)))
                .icon("video.fill")
                .primary(true)
                .size(PillSize::L)
                .build(&theme, move |_: &mut S| join_event(&event, false)),
        );
    } else if let Some(tab) = calendar_tab {
        let occurrence = event.occurrence.clone();
        actions = actions.child(
            Pill::chip("View Event")
                .icon("calendar")
                .size(PillSize::L)
                .build(&theme, move |_: &mut S| {
                    activate(&tab);
                    dismiss(&occurrence);
                }),
        );
    }
    if link.is_some() && !related.is_empty() {
        let event = event.clone();
        let links = if related.len() == 1 {
            "1 link".to_owned()
        } else {
            format!("{} links", related.len())
        };
        actions = actions.child(
            Pill::chip("Open All and Join")
                .icon("square.stack")
                .size(PillSize::L)
                .build(&theme, move |_: &mut S| join_event(&event, true))
                .help(format!("Opens {links} from the invitation, then joins")),
        );
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_state::kernel::Number;

    fn window(right: bool) -> AlertWindow {
        AlertWindow {
            focused: true,
            width: 1200.0,
            sidebar_shown: true,
            sidebar_right: right,
            sidebar_width: 240.0,
            calendar_tab: Some("t".into()),
            calendar_row: None,
        }
    }

    #[test]
    fn the_alert_sits_beside_the_row_or_falls_back_to_the_top_right() {
        let row = Anchor {
            x: Number(12.0),
            y: Number(2.0),
            width: Number(216.0),
            height: Number(36.0),
        };
        assert_eq!(
            alert_position(&window(false), Some(&row)),
            [12.0 + 216.0 + 8.0, 8.0]
        );
        assert_eq!(
            alert_position(&window(true), Some(&row)),
            [12.0 - 8.0 - 300.0, 8.0]
        );
        assert_eq!(
            alert_position(&window(false), None),
            [1200.0 - 300.0 - 14.0, 52.0]
        );
        assert_eq!(
            alert_position(&window(true), None),
            [1200.0 - 240.0 - 300.0 - 14.0, 52.0]
        );
    }
}
