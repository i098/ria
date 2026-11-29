// Ported from ardia apps/browser/src/components/onboarding/tour/ToolTour.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ToolTour`: the scrim with a rounded hole over the control of the stop, the pulsing ring round the hole and the
//! coach card beside it.
//!
//! Changes from Ardia:
//! - The fade is a Rune transition of the session's keyed layer: it fades in on insertion and out when the tour
//!   ends, so the outgoing tour stays visible during its exit (A-257). Rune transitions run on springs, so the
//!   250 ms and 150 ms tweens are springs of those lengths, as the onboarding overlay does.
//! - The spotlight and the card are pinned elements under the layer's `springs.smooth` layout spring: Rune lands the
//!   first layout at once and springs later changes (A-258), so no `placed` ref is needed.
//! - The anchor is measured on every build of the view: on entry, on each step and each resize. The placeholder
//!   locator of [`super::anchors`] answers at once, so no result can be stale and no 400 ms timer is needed (A-259).
//!   shortcut: synchronous measure, add the 400 ms re-measure when the anchors read live chrome.
//! - The ring pulses with a Rune opacity loop between 0.45 and 1, 1100 ms each way (A-260).
//! - The pointer passes through the hole and stops on four invisible blockers round it (`box-none`).
//! - The card height comes from the card's last layout; 150 before the first.

use ria_state::browser::SidebarSide;
use ria_state::onboarding::{TourStop, TourStopPlacement};
use rune::{Cx, El, LoopSpec, Spring, SpringPair, Transition, col, el, row, text};

use super::anchors::{Rect, locate_anchor};
use super::{
    TourSession, end_tool_tour, open_video_tour, step_tool_tour, tour, tour_session, video_tour_url,
};
use crate::host::Host;
use crate::onboarding::frame::parts::colors;
use crate::onboarding::frame::tokens::{onboarding_motion, onboarding_type, tour_ring};
use crate::route::Route;
use crate::ui::controls::{Lit, Pill, TextButton, TextLook};
use crate::ui::floating::Panel;
use crate::ui::motion::springs;
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{RadiusName, TypeSize, font, radius, shadow, space, use_theme};
use crate::windows::WindowKind;

/// The key of the layer that holds every tour; its size is the window's.
pub const LAYER: &str = "tool-tour-layer";
const CARD: &str = "tool-tour-card";

const CARD_WIDTH: f32 = 296.0;
const GAP: f32 = 14.0;
const MARGIN: f32 = space::L;
const SCRIM_REACH: f32 = 6000.0;
/// The card height before its first layout (ToolTour.tsx:48).
const CARD_HEIGHT: f32 = 150.0;
/// How far the ring sits outside the hole (ToolTour.tsx:141).
const RING_OUT: f32 = 3.0;
const RING_WIDTH: f32 = 1.5;
/// `radius.tile`, the hole's radius when the stop names none.
const TILE_RADIUS: f32 = 8.0;

/// The hole of the scrim (`Hole`, ToolTour.tsx:38).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

fn everywhere(e: El) -> El {
    e.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// A spring that settles in about `ms` milliseconds.
fn timed(ms: f32) -> Spring {
    Spring::smooth(ms / 1000.0, 0.0)
}

/// `ToolTour` (ToolTour.tsx:24-36): the layer of the window, with the tour when it runs in this window.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let t = tour();
    let session = tour_session();
    let active = state.ui().kind == WindowKind::Browser
        && t.window_id.as_deref() == Some(session.window_id)
        && !t.stops.is_empty();
    let size = cx.layout_size(LAYER).unwrap_or([0.0; 2]);
    let layer = everywhere(el()).key(LAYER);
    if !active || size[0] <= 0.0 {
        return layer;
    }
    let presence = Transition::opacity().springs(SpringPair::new(
        timed(onboarding_motion::TOUR_IN),
        timed(onboarding_motion::TOUR_OUT),
    ));
    let card_height = cx.layout_size(CARD).map_or(CARD_HEIGHT, |s| s[1].round());
    layer.child(
        everywhere(el())
            .key(format!("tool-tour-{}", t.session))
            .transition(presence)
            .motion(springs::SMOOTH.rune())
            .children(tour_view::<S>(
                &session,
                &t.stops,
                t.index,
                size,
                card_height,
            )),
    )
}

/// `Tour` (ToolTour.tsx:40-124): the scrim, the blockers, the ring and the card of the stop.
fn tour_view<S: Host>(
    session: &TourSession,
    stops: &[TourStop],
    index: usize,
    size: [f32; 2],
    card_height: f32,
) -> Vec<El> {
    let index = index.min(stops.len() - 1);
    let stop = &stops[index];
    let target = stop.anchor.and_then(|a| locate_anchor(session, size, a));
    let spot = spotlight(stop, target, size);
    let [card_x, card_y] = place_card(stop, spot, size, card_height, session.side);
    let scrim = el()
        .pin(
            Some(spot.x - SCRIM_REACH),
            Some(spot.y - SCRIM_REACH),
            None,
            None,
        )
        .size(
            spot.width + SCRIM_REACH * 2.0,
            spot.height + SCRIM_REACH * 2.0,
        )
        .radius(spot.radius + SCRIM_REACH)
        .border(SCRIM_REACH, colors().tour_scrim)
        .inert();
    let mut parts = vec![scrim];
    parts.extend(blockers::<S>(spot));
    if stop.anchor.is_some() {
        parts.push(ring(spot));
    }
    parts.push(
        el().key(CARD)
            .pin(Some(card_x), Some(card_y), None, None)
            .w(CARD_WIDTH)
            .child(coach_mark::<S>(stop, index, stops.len())),
    );
    parts
}

/// The four views round the hole that take the pointer (ToolTour.tsx:111-114); the hole lets it through.
fn blockers<S: Host>(spot: Hole) -> [El; 4] {
    let block = |e: El| e.on_press(|_: &mut S| {});
    let (top, left) = (spot.y.max(0.0), spot.x.max(0.0));
    let (bottom, right) = (spot.y + spot.height, spot.x + spot.width);
    [
        block(el().pin(Some(0.0), Some(0.0), Some(0.0), None).h(top)),
        block(el().pin(Some(0.0), Some(bottom.max(0.0)), Some(0.0), Some(0.0))),
        block(
            el().pin(Some(0.0), Some(top), None, None)
                .size(left, spot.height.max(0.0)),
        ),
        block(
            el().pin(Some(right.max(0.0)), Some(top), Some(0.0), None)
                .h(spot.height.max(0.0)),
        ),
    ]
}

/// `Ring` (ToolTour.tsx:126-158): a 1.5 pt `tourRing` border 3 pt outside the hole, pulsing.
fn ring(spot: Hole) -> El {
    el().pin(Some(spot.x - RING_OUT), Some(spot.y - RING_OUT), None, None)
        .size(spot.width + RING_OUT * 2.0, spot.height + RING_OUT * 2.0)
        .radius(spot.radius.max(0.0) + RING_OUT)
        .border(RING_WIDTH, tour_ring())
        .looping(LoopSpec::opacity(
            f64::from(onboarding_motion::TOUR_PULSE * 2.0) / 1000.0,
            0.0,
            0.45,
            1.0,
        ))
        .inert()
}

/// `CoachMark` (ToolTour.tsx:160-181): the count, the title, the body and the buttons of the stop.
fn coach_mark<S: Host>(stop: &TourStop, index: usize, count: usize) -> El {
    let theme = use_theme();
    let last = index + 1 == count;
    let mut buttons = row().w_full().center_y().gap(space::S).mt(space::M);
    if !last {
        buttons = buttons.child(
            TextButton::new("Skip Tour")
                .look(TextLook::Link)
                .tone(theme.text_tertiary)
                .build(&theme, &Lit::new(false), end::<S>),
        );
    }
    buttons = buttons.child(el().grow(1.0));
    if last && video_tour_url().is_some() {
        buttons = buttons.child(Pill::prompt("Watch Video Tour").build(&theme, |s: &mut S| {
            end(s);
            open_video_tour();
        }));
    }
    if index > 0 && !last {
        buttons = buttons.child(Pill::prompt("Back").build(&theme, |s: &mut S| step(s, -1)));
    }
    let title = if last { "Done" } else { "Next" };
    buttons = buttons.child(
        Pill::prompt(title)
            .primary(true)
            .build(&theme, |s: &mut S| step(s, 1)),
    );
    let body = col()
        .w_full()
        .padding(space::XL)
        .gap(space::M)
        .child(
            text(format!("{} OF {count}", index + 1))
                .font(onboarding_type::coach_count())
                .color(theme.text_tertiary),
        )
        .child(
            text(stop.title.clone())
                .font(onboarding_type::coach_title())
                .color(theme.text_primary)
                .wrap(),
        )
        .child(
            text(stop.body.clone())
                .font(font(TypeSize::Small).lh(prose_line_height::small()))
                .color(theme.text_secondary)
                .wrap(),
        )
        .child(buttons);
    Panel::new(radius(RadiusName::Sheet))
        .shadow(shadow::DIALOG)
        .build()
        .w_full()
        .child(body)
}

/// Ends the tour and dismisses its route.
fn end<S: Host>(s: &mut S) {
    end_tool_tour();
    s.ui_mut().overlays.retain(|r| *r != Route::ToolTour);
}

/// Steps the tour; a step past the last stop ends it.
fn step<S: Host>(s: &mut S, delta: isize) {
    step_tool_tour(delta);
    if tour().stops.is_empty() {
        end(s);
    }
}

fn spot_number(n: Option<ria_state::kernel::Number>, or: f32) -> f32 {
    n.map_or(or, |n| n.0 as f32)
}

/// `spotlight` (ToolTour.tsx:186-190): the padded target, or an empty hole in the middle of the layer.
pub fn spotlight(stop: &TourStop, target: Option<Rect>, size: [f32; 2]) -> Hole {
    let (Some(_), Some(target)) = (stop.anchor, target) else {
        return Hole {
            x: size[0] / 2.0,
            y: size[1] / 2.0,
            width: 0.0,
            height: 0.0,
            radius: 0.0,
        };
    };
    let pad = spot_number(stop.pad, 4.0);
    Hole {
        x: target.x - pad,
        y: target.y - pad,
        width: target.width + pad * 2.0,
        height: target.height + pad * 2.0,
        radius: spot_number(stop.radius, TILE_RADIUS) + pad.max(0.0),
    }
}

/// `placeCard` (ToolTour.tsx:192-217): the card below, beside or inside the hole, kept inside the layer; centred at
/// 62% of the height without a hole.
pub fn place_card(
    stop: &TourStop,
    spot: Hole,
    size: [f32; 2],
    height: f32,
    side: SidebarSide,
) -> [f32; 2] {
    let [w, h] = size;
    let clamp_x = |x: f32| clamp(x, w - CARD_WIDTH);
    let clamp_y = |y: f32| clamp(y, h - height);
    if stop.anchor.is_none() || spot.width == 0.0 {
        return [
            clamp_x(w / 2.0 - CARD_WIDTH / 2.0),
            clamp_y(h * 0.62 - height / 2.0),
        ];
    }
    match stop.placement {
        Some(TourStopPlacement::BesideSidebar) => beside_sidebar(spot, size, height, side),
        Some(TourStopPlacement::Inside) => [
            clamp_x(spot.x + spot.width / 2.0 - CARD_WIDTH / 2.0),
            clamp_y(spot.y + spot.height * 0.7 - height / 2.0),
        ],
        _ => {
            let below = spot.y + spot.height + GAP;
            let y = if below + height > h - MARGIN {
                spot.y - GAP - height
            } else {
                below
            };
            let x = if spot.width < CARD_WIDTH / 2.0 {
                spot.x - 10.0
            } else {
                spot.x + spot.width / 2.0 - CARD_WIDTH / 2.0
            };
            [clamp_x(x), clamp_y(y)]
        }
    }
}

/// `clampX` and `clampY` of `placeCard`: `v` kept `MARGIN` inside a layer whose far edge for the card is `end`.
fn clamp(v: f32, end: f32) -> f32 {
    v.max(MARGIN).min((end - MARGIN).max(MARGIN))
}

/// The `besideSidebar` case of `placeCard` (ToolTour.tsx:199-207): beside the hole towards the page, or under it
/// when that side has no room.
fn beside_sidebar(spot: Hole, size: [f32; 2], height: f32, side: SidebarSide) -> [f32; 2] {
    let (x, fits, under_x) = match side {
        SidebarSide::Right => {
            let x = spot.x - GAP - CARD_WIDTH;
            (x, x >= MARGIN, spot.x + spot.width - CARD_WIDTH)
        }
        SidebarSide::Left => {
            let x = spot.x + spot.width + GAP;
            (x, x + CARD_WIDTH <= size[0] - MARGIN, spot.x)
        }
    };
    let end_y = size[1] - height;
    if fits {
        [x, clamp(spot.y + spot.height / 2.0 - 36.0, end_y)]
    } else {
        [
            clamp(under_x, size[0] - CARD_WIDTH),
            clamp(spot.y + spot.height + GAP, end_y),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::onboarding::tour::tour_stops;

    const SIZE: [f32; 2] = [1200.0, 800.0];

    fn by_id(id: &str) -> TourStop {
        tour_stops().into_iter().find(|s| s.id == id).unwrap()
    }

    fn hole(x: f32, y: f32, width: f32, height: f32) -> Hole {
        Hole {
            x,
            y,
            width,
            height,
            radius: 10.0,
        }
    }

    #[test]
    fn the_hole_pads_the_target_and_an_unanchored_stop_has_an_empty_hole_in_the_middle() {
        let target = Rect {
            x: 10.0,
            y: 44.0,
            width: 220.0,
            height: 36.0,
        };
        let spot = spotlight(&by_id("commandBar"), Some(target), SIZE);
        assert_eq!(
            spot,
            Hole {
                x: 4.0,
                y: 38.0,
                width: 232.0,
                height: 48.0,
                radius: 26.0
            }
        );
        let inside = spotlight(&by_id("split"), Some(target), SIZE);
        assert_eq!((inside.x, inside.width, inside.radius), (20.0, 200.0, 10.0));
        let none = spotlight(&by_id("tabs"), None, SIZE);
        assert_eq!(
            none,
            Hole {
                x: 600.0,
                y: 400.0,
                width: 0.0,
                height: 0.0,
                radius: 0.0
            }
        );
    }

    #[test]
    fn without_a_hole_the_card_centres_at_62_percent_of_the_height() {
        let done = by_id("done");
        let empty = spotlight(&done, None, SIZE);
        assert_eq!(
            place_card(&done, empty, SIZE, 150.0, SidebarSide::Left),
            [452.0, 421.0]
        );
    }

    #[test]
    fn beside_the_sidebar_the_card_takes_the_open_side_or_drops_below() {
        let tabs = by_id("tabs");
        let left = hole(6.0, 124.0, 228.0, 40.0);
        assert_eq!(
            place_card(&tabs, left, SIZE, 150.0, SidebarSide::Left),
            [248.0, 108.0]
        );
        let right = hole(966.0, 124.0, 228.0, 40.0);
        assert_eq!(
            place_card(&tabs, right, SIZE, 150.0, SidebarSide::Right),
            [656.0, 108.0]
        );
        let narrow = [400.0, 800.0];
        assert_eq!(
            place_card(
                &tabs,
                hole(166.0, 124.0, 228.0, 40.0),
                narrow,
                150.0,
                SidebarSide::Right
            ),
            [92.0, 178.0],
            "no room on the left: under the hole, its right edges aligned"
        );
        assert_eq!(
            place_card(&tabs, left, narrow, 150.0, SidebarSide::Left),
            [12.0, 178.0],
            "no room on the right: under the hole, clamped"
        );
    }

    #[test]
    fn below_goes_above_when_the_bottom_is_full_and_a_small_hole_aligns_the_card_to_its_left() {
        let button = by_id("sidebar");
        let small = hole(81.0, 5.0, 34.0, 34.0);
        assert_eq!(
            place_card(&button, small, SIZE, 150.0, SidebarSide::Left),
            [71.0, 53.0]
        );
        let low = hole(500.0, 700.0, 300.0, 40.0);
        assert_eq!(
            place_card(&button, low, SIZE, 150.0, SidebarSide::Left),
            [502.0, 536.0]
        );
    }

    #[test]
    fn inside_puts_the_card_at_70_percent_of_the_hole() {
        let split = by_id("split");
        let page = hole(258.0, 18.0, 924.0, 760.0);
        assert_eq!(
            place_card(&split, page, SIZE, 150.0, SidebarSide::Left),
            [572.0, 475.0]
        );
    }
}
