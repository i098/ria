// Ported from ardia apps/browser/src/components/sidebar/HoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The live screen of `Route::MeetingAlert`: the meeting alert over the page, and a strip of the triggers of the
//! live cards: the pinned calendar with its badge, a meeting group with its countdown, and the live items.
//!
//! Changes from Ardia:
//! - The sidebar rows are not built yet, so this screen draws one trigger per live card with the sidebar kit.
//!   Hovering a trigger opens its card, as `HoverCard.tsx:66-68` maps the hover target to `CalendarPreview` or
//!   `LiveItemCard`. The card opens at `hover_card_at` of the trigger row, as every sidebar hover card does.
//! - The card stays open while the pointer is anywhere in the strip or the card, and closes when it leaves both.
//! - The scene row selects the calendar states that need a store change in Ardia: no events, not connected,
//!   blocked and loading. Each scene is a change of the placeholder state only.

use ria_state::browser::SidebarSide;
use ria_state::kernel::Number;
use rune::{Cx, El, col, el, row};

use crate::host::Host;
use crate::sidebar::kit::hover::{HoverCardFrame, hover_card_at, hover_fade};
use crate::sidebar::kit::row::{sidebar_list_row, sidebar_row_label};
use crate::ui::controls::{Lit, Pill};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, radius};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use fixture::{Anchor, CalendarAccess, Hover, dismiss_hover, live_fixture, reset, update};

pub mod calendar_preview;
pub mod fixture;
pub mod live_item_card;
pub mod meeting_alert;
pub mod meeting_countdown;
pub mod next_meeting_badge;
pub mod tokens;

/// The pinned URL of the calendar tab of the placeholder.
const CALENDAR_URL: &str = "https://calendar.google.com/calendar/u/0/r";
const STRIP_WIDTH: f32 = 240.0;
const ROW: f32 = 36.0;
const TOP: f32 = 52.0;
const TILE: f32 = 36.0;

/// A calendar state that the scene row selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Seed,
    NoEvents,
    NotConnected,
    Blocked,
    Loading,
}

impl Scene {
    const ALL: [Scene; 5] = [
        Scene::Seed,
        Scene::NoEvents,
        Scene::NotConnected,
        Scene::Blocked,
        Scene::Loading,
    ];

    fn title(self) -> &'static str {
        match self {
            Scene::Seed => "Seed",
            Scene::NoEvents => "No events",
            Scene::NotConnected => "Not connected",
            Scene::Blocked => "Blocked",
            Scene::Loading => "Loading",
        }
    }
}

/// Put the placeholder in `scene`, from the seed state.
pub fn select_scene(scene: Scene) {
    reset();
    update(|f| {
        let c = &mut f.calendar;
        match scene {
            Scene::Seed => {}
            Scene::NoEvents => c.events.clear(),
            Scene::NotConnected => c.access = CalendarAccess::NotDetermined,
            Scene::Blocked => c.access = CalendarAccess::Denied,
            Scene::Loading => {
                c.events.clear();
                c.last_fetch = None;
                c.loading = true;
            }
        }
        f.hover = Some(Hover::Calendar);
    });
}

/// Open the card of `hover`, as a hover of its sidebar row does.
pub fn hover(target: Hover) {
    update(|f| f.hover = Some(target));
}

thread_local! {
    static LITS: std::cell::RefCell<std::collections::HashMap<&'static str, Lit>> = Default::default();
}

/// The hover flag of the kit button `key`, kept across view runs as a screen keeps it (A-005).
fn lit(key: &'static str) -> Lit {
    LITS.with(|l| l.borrow_mut().entry(key).or_default().clone())
}

/// The screen of `Route::MeetingAlert`.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let fixture = live_fixture();
    let ids: Vec<String> = fixture
        .items
        .iter()
        .map(|(folder, item)| format!("live|{folder}|{}", item.id))
        .collect();
    let card = fixture
        .hover
        .as_ref()
        .and_then(|h| hover_card::<S>(h, &ids, &fixture));
    let strip = el()
        .w_full()
        .h_full()
        .on_hover_change(|_: &mut S, hovered, _| {
            if !hovered {
                dismiss_hover();
            }
        })
        .child(triggers::<S>(&fixture, &ids))
        .children(card);
    el().key("live")
        .w_full()
        .h_full()
        .child(strip)
        .children(meeting_alert::meeting_alert::<S>())
}

/// The rectangle of a trigger row in the window.
fn trigger_anchor(y: f32, height: f32) -> Anchor {
    Anchor {
        x: Number(space::M as f64),
        y: Number(y as f64),
        width: Number((STRIP_WIDTH - 2.0 * space::M) as f64),
        height: Number(height as f64),
    }
}

/// The card of `target`, at the place of a sidebar hover card beside its trigger (`HoverCard.tsx:66-68`).
fn hover_card<S: 'static>(
    target: &Hover,
    ids: &[String],
    fixture: &fixture::LiveFixture,
) -> Option<El> {
    let (body, width, anchor) = match target {
        Hover::Calendar => (
            calendar_preview::calendar_preview_body::<S>("tab-calendar"),
            calendar_preview::WIDTH,
            trigger_anchor(TOP, TILE),
        ),
        Hover::Item(id) => {
            let (body, width) = live_item_card::live_item_body::<S>(id)?;
            let index = fixture.meeting_groups.len() + ids.iter().position(|i| i == id)?;
            (
                body,
                width,
                trigger_anchor(TOP + TILE + space::L + ROW * index as f32, ROW),
            )
        }
    };
    let at = hover_card_at(
        &anchor,
        HoverCardFrame {
            side: SidebarSide::Left,
            window_width: fixture.window.width,
            sidebar_edge: STRIP_WIDTH,
        },
    );
    let theme = use_theme();
    // The surface of the card waits for the kit popover of #226; until then it is a plain panel.
    let surface = col()
        .w(width)
        .padding(space::ML)
        .radius(radius(RadiusName::Panel))
        .fill(theme.panel)
        .border(1.0, theme.panel_border)
        .child(body);
    Some(
        el().key("live-hover-card")
            .absolute(at.x, at.top)
            .child(hover_fade(true, surface)),
    )
}

/// The strip of triggers: the pinned calendar, one meeting group, the live items and the scene row.
fn triggers<S: 'static>(fixture: &fixture::LiveFixture, ids: &[String]) -> El {
    let theme = use_theme();
    let calendar = el()
        .key("pinned-calendar")
        .size(TILE, TILE)
        .radius(radius(RadiusName::Tile))
        .fill(theme.card)
        .hover(theme.row_hover)
        .justify_center()
        .items_center()
        .on_hover_change(|_: &mut S, on, _| {
            if on {
                hover(Hover::Calendar);
            }
        })
        .child(symbol("calendar", 16.0, WeightName::Medium, theme.icon))
        .children(next_meeting_badge::next_meeting_badge(Some(CALENDAR_URL)));

    let groups = fixture.meeting_groups.iter().map(|g| {
        let countdown = meeting_countdown::use_meeting_countdown(&g.group_id);
        let title = Text::new(g.title.clone())
            .size(TypeSize::Small)
            .weight(WeightName::Semibold)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build();
        row()
            .key(format!("group-{}", g.group_id))
            .h(ROW)
            .px(space::M)
            .items_center()
            .justify_between()
            .child(meeting_countdown::wiggling(title, &countdown))
            .children(
                countdown
                    .label
                    .as_deref()
                    .map(|l| meeting_countdown::meeting_time_label(l, countdown.urgent)),
            )
    });

    let items = fixture.items.iter().zip(ids).map(|((_, item), id)| {
        let target = id.clone();
        let icon = symbol(
            if item.pr.is_some() {
                "arrow.triangle.pull"
            } else {
                "doc.text"
            },
            12.0,
            WeightName::Medium,
            theme.icon,
        )
        .mr(space::S);
        let label = sidebar_row_label(
            &item.title,
            theme.text_primary,
            WeightName::Medium,
            false,
            false,
        );
        sidebar_list_row(ROW, None, space::S, [icon, label.grow(1.0).shrink()])
            .key(format!("item-{id}"))
            .hover(theme.row_hover)
            .on_hover_change(move |_: &mut S, on, _| {
                if on {
                    hover(Hover::Item(target.clone()));
                }
            })
    });

    let scenes = row()
        .gap(space::S)
        .mt(space::L)
        .children(Scene::ALL.map(|scene| {
            Pill::chip(scene.title()).build(&theme, move |_: &mut S| select_scene(scene))
        }));

    col()
        .key("live-triggers")
        .w(STRIP_WIDTH)
        .pt(TOP)
        .px(space::M)
        .gap(0.0)
        .child(row().h(TILE + space::L).items_start().child(calendar))
        .children(groups)
        .children(items)
        .child(scenes.flex_wrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scene_puts_the_calendar_in_its_state_and_opens_its_preview() {
        select_scene(Scene::NoEvents);
        let f = live_fixture();
        assert!(f.calendar.events.is_empty() && f.calendar.access.connected());
        assert_eq!(f.hover, Some(Hover::Calendar));
        select_scene(Scene::Blocked);
        assert!(live_fixture().calendar.access.blocked());
        select_scene(Scene::Loading);
        let c = live_fixture().calendar;
        assert!(c.loading && c.last_fetch.is_none());
        select_scene(Scene::Seed);
        assert!(!live_fixture().calendar.events.is_empty());
    }
}
