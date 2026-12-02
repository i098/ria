// Ported from ardia apps/browser/src/components/window/SwipeOverlay.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The swipe surfaces of the window (issue #317): the back and forward capsule with its history list
//! ([`overlay`]), the history popover under the back and forward buttons ([`history_popover`]), the tab swipe
//! ([`tab_swipe`]), the profile swipe and tint ([`profile_swipe`]) and the swipe close of a pane ([`close`]).
//!
//! Changes from Ardia:
//! - Ardia's `SwipeArea` is a native view that reports [`SwipeEvent`]s. Rune reports trackpad scrolls, so
//!   [`Tracker`] turns the wheel events of an area into the same phases: the first horizontal travel `began`,
//!   each move `changed`, the lift `ended` (`cancelled` when the travel went back past the start), a quick flick
//!   under one swipe unit `swipe`, and a mouse wheel with no phases `wheel`.
//! - [`view`] draws the route `SwipeOverlays`: the profile tint, the page with its swipe overlay, the tab swipe
//!   band over the toolbar row and the profile swipe band of the sidebar, over the placeholder of
//!   [`state::Placeholder`]. `RIA_SWIPE` seeds a launch case for a proof render: `capsule` (mid-swipe), `confirmed`,
//!   `list` (the open history list) and `popover` (the history popover under the back button).

pub mod close;
pub mod history_popover;
pub mod motion;
pub mod overlay;
pub mod profile_swipe;
pub mod state;
pub mod tab_swipe;

use rune::{Cx, El, GesturePhase, WheelEvent, col, el, row};

use crate::host::Host;
use crate::ui::controls::Lit;
use crate::ui::controls::button::IconButton;
use crate::ui::primitives::Text;
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

use self::motion::SWIPE_UNIT;
use self::state::{SwipeStore, with_store, with_store_mut};

/// `SwipeEvent.direction`: a travel to the right goes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Back,
    Forward,
}

impl Direction {
    /// `-1` back, `1` forward.
    pub fn delta(self) -> i32 {
        match self {
            Direction::Back => -1,
            Direction::Forward => 1,
        }
    }
}

/// `SwipeEvent.phase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Began,
    /// A whole swipe at once (a flick): the overlay navigates at once.
    Swipe,
    Changed,
    Ended,
    Cancelled,
    /// A mouse wheel, which has no phases.
    Wheel,
}

/// `SwipeEvent` of `@ardia/ardiacore`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwipeEvent {
    pub phase: Phase,
    pub direction: Direction,
    /// The travel in the direction of the swipe, in points.
    pub distance: f32,
    pub dx: f32,
    /// The vertical travel since the swipe began, positive upward.
    pub dy: f32,
    /// The width of the area.
    pub width: f32,
}

/// A travel at this speed or faster, in points per second, that lifts under one swipe unit is a flick.
const FLICK_SPEED: f32 = 1500.0;

/// The wheel events of one area, turned into [`SwipeEvent`]s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tracker {
    dx: f32,
    dy: f32,
    direction: Option<Direction>,
    /// The gesture went vertical first or toward a direction the area cannot take.
    refused: bool,
    last_at: f64,
    speed: f32,
}

/// A travel to the right goes back, to the left forward.
fn direction_of(dx: f32) -> Direction {
    if dx > 0.0 {
        Direction::Back
    } else {
        Direction::Forward
    }
}

impl Tracker {
    /// One wheel event over an area `width` wide that can swipe back or forward per `can`. `None` when the event is
    /// not a swipe; the area then leaves it to the page.
    pub fn step(
        &mut self,
        ev: &WheelEvent,
        width: f32,
        can: impl Fn(Direction) -> bool,
        now: f64,
    ) -> Option<SwipeEvent> {
        if ev.momentum {
            return None;
        }
        if !ev.precise && ev.phase == GesturePhase::Moved {
            let direction = direction_of(ev.dx);
            return (ev.dx.abs() > ev.dy.abs() && can(direction)).then_some(SwipeEvent {
                phase: Phase::Wheel,
                direction,
                distance: ev.dx.abs(),
                dx: ev.dx,
                dy: -ev.dy,
                width,
            });
        }
        match ev.phase {
            GesturePhase::Began => {
                *self = Tracker {
                    last_at: now,
                    ..Tracker::default()
                };
                None
            }
            GesturePhase::Moved => self.moved(ev, width, can, now),
            GesturePhase::Ended => self.ended(width),
        }
    }

    /// A move of the fingers: the first horizontal travel claims the gesture toward a direction the area can take.
    fn moved(
        &mut self,
        ev: &WheelEvent,
        width: f32,
        can: impl Fn(Direction) -> bool,
        now: f64,
    ) -> Option<SwipeEvent> {
        if self.refused {
            return None;
        }
        self.dx += ev.dx;
        self.dy += ev.dy;
        let dt = (now - self.last_at).max(1e-3) as f32;
        self.speed = ev.dx.abs() / dt;
        self.last_at = now;
        if self.direction.is_some() {
            return Some(self.event(Phase::Changed, width));
        }
        if self.dx.abs() <= self.dy.abs() {
            self.refused = self.dy != 0.0;
            return None;
        }
        let direction = direction_of(self.dx);
        if !can(direction) {
            self.refused = true;
            return None;
        }
        self.direction = Some(direction);
        Some(self.event(Phase::Began, width))
    }

    /// The fingers lifted: no travel cancels, a flick under one unit is a whole swipe.
    fn ended(&mut self, width: f32) -> Option<SwipeEvent> {
        self.direction?;
        let at = self.event(Phase::Ended, width);
        let phase = if at.distance <= 0.0 {
            Phase::Cancelled
        } else if at.distance < SWIPE_UNIT && self.speed >= FLICK_SPEED {
            Phase::Swipe
        } else {
            Phase::Ended
        };
        *self = Tracker::default();
        Some(SwipeEvent { phase, ..at })
    }

    fn event(&self, phase: Phase, width: f32) -> SwipeEvent {
        let direction = self.direction.unwrap_or(Direction::Back);
        let sign = if direction == Direction::Back {
            1.0
        } else {
            -1.0
        };
        SwipeEvent {
            phase,
            direction,
            distance: self.dx * sign,
            dx: self.dx,
            dy: -self.dy,
            width,
        }
    }
}

/// The route `SwipeOverlays`: the swipe surfaces of one window over the placeholder store.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    // The open tabs of the window (`Providers::tabs`) replace the placeholder's tabs; the open tab is the page.
    let open = state.tabs();
    let (title, url) = match open.iter().find(|t| t.active) {
        Some(t) => {
            state::with_placeholder(|p| {
                p.tabs = open.iter().map(|t| t.title.clone()).collect();
                p.active_tab = open.iter().position(|t| t.active).unwrap_or(0);
            });
            (t.title.clone(), t.url.clone())
        }
        None => with_store(|s| s.current_page()),
    };
    let (tabs, active) = with_store(|s| s.tabs());
    let profiles = with_store(|s| s.profile_pages());
    let position = with_store(|s| s.pager_position());
    let profile = profiles
        .get(position.round().max(0.0) as usize)
        .map_or(String::new(), |p| p.name.clone());
    let line = |text: String| {
        Text::new(text)
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build()
    };
    let tab = tabs.get(active).cloned().unwrap_or_default();
    let readout = col()
        .key("swipe-readout")
        .absolute(space::XL, space::XL)
        .gap(space::S)
        .inert()
        .child(Text::new(title).size(TypeSize::Title).lines(1).build())
        .child(line(url))
        .child(line(format!("Tab {} of {}: {tab}", active + 1, tabs.len())));
    let page = el()
        .key("swipe-page")
        .pin(Some(SIDEBAR_BAND), Some(TOOLBAR_BAND), Some(0.0), Some(0.0))
        .child(readout)
        .child(overlay::navigation_overlays(cx));
    let sidebar = el()
        .key("swipe-sidebar")
        .pin(Some(0.0), Some(TOOLBAR_BAND), None, Some(0.0))
        .w(SIDEBAR_BAND)
        .child(
            el().absolute(space::XL, space::XL)
                .inert()
                .child(line(format!("Profile: {profile}"))),
        )
        .children(profile_swipe::profile_swipe_area::<S>(
            profile_swipe::Surface::Sidebar,
            SIDEBAR_BAND,
        ));
    let toolbar = el()
        .key("swipe-toolbar")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(TOOLBAR_BAND)
        .children(tab_swipe::tab_swipe_area::<S>(tab_swipe::Surface::Toolbar))
        .child(nav_buttons::<S>(&theme));
    el().key("swipe-overlays")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .children(profile_swipe::profile_tint())
        .child(sidebar)
        .child(page)
        .child(toolbar)
}

/// The height of the band over the toolbar row that takes the tab swipe.
const TOOLBAR_BAND: f32 = 40.0;
/// The width of the sidebar band that takes the profile swipe.
const SIDEBAR_BAND: f32 = 220.0;

/// The back and forward buttons of the route: a press goes back or forward, a secondary press opens the history
/// list under the button (Ardia's long press, which Rune does not report).
fn nav_buttons<S: Host>(theme: &crate::ui::theme::Theme) -> El {
    let button = |direction: Direction| {
        let (icon, tip, enabled) = match direction {
            Direction::Back => ("chevron.left", "Back", with_store(|s| s.can_go_back())),
            Direction::Forward => (
                "chevron.right",
                "Forward",
                with_store(|s| s.can_go_forward()),
            ),
        };
        let menu: crate::ui::controls::ContextMenu<S> =
            std::rc::Rc::new(move |_: &mut S, _, _: &mut rune::Tx| {
                with_store_mut(|s| s.open_history_menu(direction));
            });
        IconButton::new(icon)
            .toolbar()
            .disabled(!enabled)
            .tooltip(tip)
            .build(
                theme,
                &Lit::new(false),
                move |_: &mut S, _| {
                    with_store_mut(|s| match direction {
                        Direction::Back => s.go_back(),
                        Direction::Forward => s.go_forward(),
                    });
                },
                Some(menu),
            )
            .key(match direction {
                Direction::Back => "swipe-back",
                Direction::Forward => "swipe-forward",
            })
    };
    row()
        .key("swipe-nav")
        .absolute(SIDEBAR_BAND + space::M, 0.0)
        .h(TOOLBAR_BAND)
        .items_center()
        .gap(space::XS)
        .child(button(Direction::Back))
        .child(button(Direction::Forward))
}

/// The x of the centre of the back or the forward button of [`nav_buttons`], from the left of the page pane.
pub fn button_center(direction: Direction) -> f32 {
    let width = crate::ui::theme::tokens::icon_button::TOOLBAR.box_;
    let left = space::M + width / 2.0;
    match direction {
        Direction::Back => left,
        Direction::Forward => left + width + space::XS,
    }
}

/// Whether the store lets an area swipe in `direction`.
pub fn can_swipe(store: &dyn SwipeStore, direction: Direction) -> bool {
    match direction {
        Direction::Back => store.can_go_back(),
        Direction::Forward => store.can_go_forward(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(dx: f32, dy: f32) -> WheelEvent {
        WheelEvent::new(dx, dy).precise(true)
    }

    fn run(events: &[WheelEvent], can: bool) -> Vec<Phase> {
        let mut t = Tracker::default();
        let mut now = 0.0;
        events
            .iter()
            .filter_map(|ev| {
                now += 0.1;
                t.step(ev, 800.0, |_| can, now).map(|e| e.phase)
            })
            .collect()
    }

    #[test]
    fn a_horizontal_trackpad_travel_begins_changes_and_ends() {
        let began = moved(0.0, 0.0).phase(GesturePhase::Began);
        let ended = moved(0.0, 0.0).phase(GesturePhase::Ended);
        let phases = run(&[began, moved(10.0, 1.0), moved(90.0, 0.0), ended], true);
        assert_eq!(phases, [Phase::Began, Phase::Changed, Phase::Ended]);
    }

    #[test]
    fn a_vertical_travel_or_a_blocked_direction_is_left_to_the_page() {
        let began = moved(0.0, 0.0).phase(GesturePhase::Began);
        assert!(run(&[began, moved(1.0, 20.0), moved(80.0, 0.0)], true).is_empty());
        assert!(run(&[began, moved(30.0, 0.0)], false).is_empty());
    }

    #[test]
    fn a_travel_back_past_the_start_cancels() {
        let began = moved(0.0, 0.0).phase(GesturePhase::Began);
        let ended = moved(0.0, 0.0).phase(GesturePhase::Ended);
        let phases = run(&[began, moved(20.0, 0.0), moved(-40.0, 0.0), ended], true);
        assert_eq!(phases.last(), Some(&Phase::Cancelled));
    }

    #[test]
    fn a_mouse_wheel_reports_wheel_and_the_direction_follows_the_travel() {
        let mut t = Tracker::default();
        let e = t.step(&WheelEvent::new(-12.0, 0.0), 800.0, |_| true, 0.0);
        assert_eq!(
            e.map(|e| (e.phase, e.direction)),
            Some((Phase::Wheel, Direction::Forward))
        );
    }
}
