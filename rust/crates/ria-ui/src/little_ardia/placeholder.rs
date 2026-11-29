// Ported from ardia apps/browser/src/components/littleArdia/LittleArdiaWindow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the small window reads from stores that Ria does not have yet, and the state of its gestures.
//!
//! - [`TabRow`] and [`WindowModel`] stand in for `state/browser` (`useActiveTab`, `useWindowFullScreen`,
//!   `isWindowClosing`); later `ria_state::tabs` and `ria_state::windows`.
//! - [`history_availability`] stands in for `useHistoryAvailability` (`state/tabs/navigation`).
//! - [`SmallWindow`] names the actions of `state/littleArdia/actions`, `state/site/selection` and
//!   `state/omnibox/paste`; [`RecordingHost`] records each call until those stores land.
//! - [`profile_dots_shown`] and [`app_menu_in_header`] stand in for `useProfileDotsShown` and
//!   `useAppMenuInHeader`.
//! - [`Pinch`] and [`Swipe`] keep the values that Ardia keeps in `Animated.Value`s.
//!
//! The fixture is one thread-local value, as `downloads::source` keeps its own: a handler changes it, and the
//! next view reads it.

use std::cell::RefCell;
use std::time::Instant;

/// The id of the small window (`Kind::LittleArdia`).
pub const WINDOW: &str = "little-ardia";

/// The active tab of the small window, as the bar reads it (`Tab`).
#[derive(Clone, Debug, PartialEq)]
pub struct TabRow {
    pub id: String,
    /// Empty for a blank tab.
    pub url: String,
    pub title: String,
    pub custom_title: Option<String>,
    pub favicon: Option<String>,
    pub profile: String,
    /// The load progress, 0 to 1, while the page loads (`FieldLoadFill`).
    pub loading: Option<f32>,
    /// `insecureLevel` of the page is set (`usePage`).
    pub insecure: bool,
}

/// The small window: full screen, closing, and its active tab.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowModel {
    pub fullscreen: bool,
    pub closing: bool,
    pub tab: Option<TabRow>,
}

impl Default for WindowModel {
    fn default() -> Self {
        WindowModel {
            fullscreen: false,
            closing: false,
            tab: Some(TabRow {
                id: "t1".into(),
                url: "https://example.com/notes".into(),
                title: "Notes".into(),
                custom_title: None,
                favicon: None,
                profile: "default".into(),
                loading: None,
                insecure: false,
            }),
        }
    }
}

/// `useActiveTab`.
pub fn active_tab(window: &WindowModel) -> Option<TabRow> {
    window.tab.clone()
}

/// `useHistoryAvailability`: what the history buttons of a tab can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct History {
    pub back: bool,
    pub forward: bool,
    /// A tab with no back closes on back (`backCloses`).
    pub back_closes: bool,
}

/// shortcut: no tab history yet, so both buttons are disabled; upgrade with `ria_state::tabs::navigation`.
pub fn history_availability(_tab: &TabRow) -> History {
    History::default()
}

/// `useProfileDotsShown`: false until the profile switcher has more than one profile.
pub fn profile_dots_shown() -> bool {
    false
}

/// `useAppMenuInHeader`: the Mac has the menu bar, so the header never shows the app menu.
pub fn app_menu_in_header() -> bool {
    false
}

/// The actions of the small window.
pub trait SmallWindow {
    /// `copyPageUrl`.
    fn copy_link(&mut self, tab: &TabRow);
    /// `openInMainWindow`.
    fn open_in_main(&mut self, window: &str);
    /// `closeLittleArdia`.
    fn close(&mut self, window: &str);
    /// `openLittleArdiaProfileMenu`.
    fn profile_menu(&mut self, window: &str);
    /// `openPanel`.
    fn open_panel(&mut self, window: &str, url: &str);
    /// `showUrlBarMenu`.
    fn url_menu(&mut self, tab: &TabRow);
}

/// A [`SmallWindow`] that records each call as one line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordingHost {
    pub calls: Vec<String>,
}

impl SmallWindow for RecordingHost {
    fn copy_link(&mut self, tab: &TabRow) {
        self.calls.push(format!("copy_link {}", tab.id));
    }
    fn open_in_main(&mut self, window: &str) {
        self.calls.push(format!("open_in_main {window}"));
    }
    fn close(&mut self, window: &str) {
        self.calls.push(format!("close {window}"));
    }
    fn profile_menu(&mut self, window: &str) {
        self.calls.push(format!("profile_menu {window}"));
    }
    fn open_panel(&mut self, window: &str, url: &str) {
        self.calls.push(format!("open_panel {window} {url}"));
    }
    fn url_menu(&mut self, tab: &TabRow) {
        self.calls.push(format!("url_menu {}", tab.id));
    }
}

/// The pinch of the window (`useLittleArdiaPinch`): the scale and the leaving guard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinch {
    pub scale: f32,
    /// The magnification of the gesture so far: the sum of its deltas.
    pub magnification: f32,
    pub leaving: bool,
}

impl Default for Pinch {
    fn default() -> Self {
        Pinch {
            scale: 1.0,
            magnification: 0.0,
            leaving: false,
        }
    }
}

/// The swipe to close (`useLittleArdiaSwipeClose`): the offset, and the gesture that drives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swipe {
    pub x: f32,
    /// A horizontal gesture drives the offset.
    pub active: bool,
    /// The distance of the gesture so far, positive to the right.
    pub distance: f32,
    /// The speed of the last step, points per second.
    pub velocity: f32,
    /// The `Tx::clock` of the last step.
    pub last_at: f64,
    /// The window leaves to the right.
    pub leaving: bool,
}

/// Everything the small window keeps between two views.
#[derive(Clone, Debug, Default)]
pub struct Fixture {
    pub window: WindowModel,
    pub pinch: Pinch,
    pub swipe: Swipe,
    /// When the link was copied: the button shows a check for `COPIED_FOR`.
    pub copied_at: Option<Instant>,
    pub field_hovered: bool,
    pub host: RecordingHost,
}

thread_local! {
    static FIXTURE: RefCell<Fixture> = RefCell::new(Fixture::default());
}

/// Run `f` on the fixture.
pub fn with<R>(f: impl FnOnce(&mut Fixture) -> R) -> R {
    FIXTURE.with(|x| f(&mut x.borrow_mut()))
}

/// A copy of the fixture for a view.
pub fn snapshot() -> Fixture {
    with(|f| f.clone())
}
