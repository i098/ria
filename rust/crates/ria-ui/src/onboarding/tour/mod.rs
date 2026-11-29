// Ported from ardia apps/browser/src/state/onboarding/tour.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The guided tool tour: its stops, its store (`useTour`) and the route that opens it. [`tool_tour`] draws the
//! overlay and [`anchors`] finds the controls it points at.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). [`tour_stops`] is `TOUR_STOPS`,
//!   [`tour_session`] stands for `tourWindowFacts` and the window the tour starts in, and [`video_tour_url`] stands
//!   for `systemInfo().videoTourURL`. [`open_video_tour`] records the request and opens no tab. shortcut: sample
//!   data, read `state/onboarding`, `state/browser` and `platform/app` when those stores land.
//! - `useTour` lives in this module, as the onboarding store is not ported yet.
//! - `startToolTour` starts at the sample stop of [`tour_session`], not always at the first stop, so each card can
//!   be opened directly. It does not close the release notes: Ria has none yet.
//! - `RIA_OPEN=tool-tour` (`Route::ToolTour`) starts the tour once the overlay knows its size; ending the tour
//!   dismisses the route. The Help menu and the first-run postcard reach the same route.
//! - `keyText` of Ardia returns the Mac text unchanged, so the keys are written as they show.
//! - Sample knobs: `RIA_TOOL_TOUR_STOP` names the first stop (`commandBar`, `tabs`, `sidebar`, `split`, `done`),
//!   `RIA_TOOL_TOUR_SIDE=right` moves the sidebar, `RIA_TOOL_TOUR_HIDE` lists hidden anchors (`commandBar`, `page`,
//!   `tabs`, `sidebarButton`, comma separated), and `RIA_TOOL_TOUR_VIDEO=none` removes the video URL.

pub mod anchors;
pub mod tool_tour;

use std::cell::{Cell, RefCell};

use ria_state::browser::SidebarSide;
use ria_state::kernel::Number;
use ria_state::onboarding::{TourStop, TourStopAnchor, TourStopPlacement};
use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{Cx, El};

use crate::host::Host;
use crate::route::Route;

fn stop(
    id: &str,
    title: &str,
    body: String,
    anchor: Option<(TourStopAnchor, TourStopPlacement, f64, f64)>,
) -> TourStop {
    TourStop {
        id: id.to_owned(),
        title: title.to_owned(),
        body,
        anchor: anchor.map(|a| a.0),
        placement: anchor.map(|a| a.1),
        radius: anchor.map(|a| Number(a.2)),
        pad: anchor.map(|a| Number(a.3)),
    }
}

/// `TOUR_STOPS` (tour.ts:41-90), in order.
pub fn tour_stops() -> Vec<TourStop> {
    use TourStopAnchor as A;
    use TourStopPlacement as P;
    let done = if PLATFORM_FEATURES.menu_bar {
        "Everything else is in the menu bar and in Settings (⌘,). You can take this tour again from the Help menu."
            .to_owned()
    } else {
        "Everything else is in Settings (⌘,).".to_owned()
    };
    vec![
        stop(
            "commandBar",
            "Search or go anywhere",
            "Type a question, an address or the name of an open tab. ⌘L brings the command bar up from any page, \
             and ⌘T opens a new tab."
                .to_owned(),
            Some((A::CommandBar, P::Below, 20.0, 6.0)),
        ),
        stop(
            "tabs",
            "Your tabs live in the sidebar",
            "New tabs land here. Drag them to reorder or group them; right-click one to pin it, so it's always a \
             click away."
                .to_owned(),
            Some((A::Tabs, P::BesideSidebar, 10.0, 4.0)),
        ),
        stop(
            "sidebar",
            "Room to focus",
            "⌘S hides the sidebar. Move the pointer to the window's left edge to peek at your tabs while it's hidden."
                .to_owned(),
            Some((A::SidebarButton, P::Below, 9.0, 3.0)),
        ),
        stop(
            "split",
            "Two pages, side by side",
            "Drag a tab onto the page to split the window, or press ⌃⇧=. ⌃⇧] and ⌃⇧[ move between the panes."
                .to_owned(),
            Some((A::Page, P::Inside, 10.0, -10.0)),
        ),
        stop("done", "You're all set", done, None),
    ]
}

/// The window a tour starts in, with what its anchors read (`tourWindowFacts`, tour.ts:23-29).
#[derive(Clone, Debug, PartialEq)]
pub struct TourSession {
    pub window_id: &'static str,
    /// The stop the tour starts at.
    pub index: usize,
    pub side: SidebarSide,
    /// The anchors whose feature the window hides.
    pub hidden: Vec<TourStopAnchor>,
}

fn anchor_named(name: &str) -> Option<TourStopAnchor> {
    Some(match name.trim() {
        "commandBar" => TourStopAnchor::CommandBar,
        "page" => TourStopAnchor::Page,
        "tabs" => TourStopAnchor::Tabs,
        "sidebarButton" => TourStopAnchor::SidebarButton,
        _ => return None,
    })
}

/// The sample window: the first stop, a left sidebar and every feature shown, unless the `RIA_TOOL_TOUR_*` knobs
/// say otherwise. shortcut: sample data, read the window of `state/browser` when that store lands.
pub fn tour_session() -> TourSession {
    let var = |name| std::env::var(name).unwrap_or_default();
    let first = var("RIA_TOOL_TOUR_STOP");
    TourSession {
        window_id: "window-1",
        index: tour_stops().iter().position(|s| s.id == first).unwrap_or(0),
        side: if var("RIA_TOOL_TOUR_SIDE") == "right" {
            SidebarSide::Right
        } else {
            SidebarSide::Left
        },
        hidden: var("RIA_TOOL_TOUR_HIDE")
            .split(',')
            .filter_map(anchor_named)
            .collect(),
    }
}

/// `videoTourUrl` (tour.ts:118-121): the sample URL, kept only when it is a web URL.
/// shortcut: sample data, read `systemInfo().videoTourURL` when `platform/app` lands.
pub fn video_tour_url() -> Option<String> {
    let url = match std::env::var("RIA_TOOL_TOUR_VIDEO").as_deref() {
        Ok("none") => return None,
        Ok(url) if !url.is_empty() => url.to_owned(),
        _ => "https://example.com/ria/video-tour".to_owned(),
    };
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")).then_some(url)
}

/// `TourState` (tour.ts:92-97).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TourState {
    pub window_id: Option<String>,
    pub stops: Vec<TourStop>,
    pub index: usize,
    pub session: u32,
}

thread_local! {
    /// `useTour` (tour.ts:99).
    static TOUR: RefCell<TourState> = RefCell::default();
    /// The video tour URLs that Watch Video Tour asked to open.
    static VIDEO_REQUESTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Whether the open `Route::ToolTour` started its tour.
    static ROUTE_STARTED: Cell<bool> = const { Cell::new(false) };
}

/// The state of the tour.
pub fn tour() -> TourState {
    TOUR.with_borrow(TourState::clone)
}

/// `startToolTour` (tour.ts:101-110): a new session in `session.window_id` with the stops whose anchor shows in a
/// layer of `size`, at the session's stop.
pub fn start_tool_tour(session: &TourSession, size: [f32; 2]) {
    let stops: Vec<TourStop> = tour_stops()
        .into_iter()
        .filter(|s| {
            s.anchor
                .is_none_or(|a| anchors::locate_anchor(session, size, a).is_some())
        })
        .collect();
    TOUR.with_borrow_mut(|t| {
        *t = TourState {
            window_id: Some(session.window_id.to_owned()),
            index: session.index.min(stops.len().saturating_sub(1)),
            stops,
            session: t.session + 1,
        }
    });
}

/// `endToolTour` (tour.ts:112-114).
pub fn end_tool_tour() {
    TOUR.with_borrow_mut(|t| {
        *t = TourState {
            session: t.session + 1,
            ..TourState::default()
        }
    });
}

/// `stepToolTour` (tour.ts:116-121): past the last stop the tour ends.
pub fn step_tool_tour(delta: isize) {
    let (index, count) = TOUR.with_borrow(|t| (t.index, t.stops.len()));
    let next = index as isize + delta;
    if next >= count as isize {
        return end_tool_tour();
    }
    TOUR.with_borrow_mut(|t| t.index = next.max(0) as usize);
}

/// `openVideoTour` (tour.ts:123-126): records the URL; it opens no tab.
/// shortcut: local record, call `openUrls` of `state/browser` when that store lands.
pub fn open_video_tour() {
    if let Some(url) = video_tour_url() {
        VIDEO_REQUESTS.with_borrow_mut(|r| r.push(url));
    }
}

/// The URLs that [`open_video_tour`] recorded.
pub fn video_tour_requests() -> Vec<String> {
    VIDEO_REQUESTS.with_borrow(Vec::clone)
}

/// The tour overlay of the window. An open `Route::ToolTour` starts a tour once the overlay knows its size; the
/// onboarding overlay draws the same view, so a tour started from onboarding shows there.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    if !state.ui().overlays.contains(&Route::ToolTour) {
        ROUTE_STARTED.set(false);
    } else if !ROUTE_STARTED.get()
        && let Some(size) = cx.layout_size(tool_tour::LAYER)
        && size[0] > 0.0
    {
        ROUTE_STARTED.set(true);
        start_tool_tour(&tour_session(), size);
    }
    tool_tour::view(state, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(index: usize, hidden: Vec<TourStopAnchor>) -> TourSession {
        TourSession {
            window_id: "w",
            index,
            side: SidebarSide::Left,
            hidden,
        }
    }

    fn ids() -> Vec<String> {
        tour().stops.into_iter().map(|s| s.id).collect()
    }

    #[test]
    fn a_hidden_anchor_drops_its_stop_and_stepping_past_the_last_stop_ends_the_tour() {
        start_tool_tour(&session(0, vec![TourStopAnchor::Tabs]), [1200.0, 800.0]);
        assert_eq!(ids(), ["commandBar", "sidebar", "split", "done"]);
        assert_eq!(tour().window_id.as_deref(), Some("w"));
        step_tool_tour(-1);
        assert_eq!(tour().index, 0, "Back stops at the first stop");
        step_tool_tour(3);
        assert_eq!(tour().index, 3);
        let before = tour().session;
        step_tool_tour(1);
        let ended = tour();
        assert!(ended.stops.is_empty() && ended.window_id.is_none());
        assert_eq!(ended.session, before + 1);
    }

    #[test]
    fn a_window_too_small_for_the_page_drops_the_split_stop_and_the_start_stop_clamps() {
        start_tool_tour(&session(9, Vec::new()), [250.0, 600.0]);
        assert_eq!(ids(), ["commandBar", "tabs", "sidebar", "done"]);
        assert_eq!(tour().index, 3);
    }
}
