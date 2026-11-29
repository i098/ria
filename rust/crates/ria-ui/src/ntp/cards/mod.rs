// Ria original, no Ardia source.

//! The New Tab cards (`components/ntp/`): the check-in card, the telemetry ask, the Personalize button and panel,
//! the release postcard and its page. [`view`] is `NewTabExtras`; the New Tab page draws it once its rest shows.
//!
//! The data of the cards lives in stores that Ria does not have yet:
//! - [`Cards`] stands in for `state/onboarding/defaultBrowserCheckIn`, `state/telemetry/client`,
//!   `state/onboarding/onboarding`, `state/releaseNotes/releaseNotes`, `state/pages/personalizePanel` and the Peek
//!   span of `state/windows/dockMotion`; [`DemoCards`] answers until `ria_state` has them.
//! - [`CardsHost`] names the actions of those stores. [`DemoCards`] applies each one, so the page changes as it
//!   would, and [`RecordingHost`] records each one, so a Linux test can assert them.
//! - The theme swatches and the tab layout picker of the Personalize panel are the real parts on main
//!   (`ThemePicker`, `tab_layout_picker`); they write the theme source and the settings draft themselves.
//!
//! The fixture is one thread-local value, as `little_ardia::placeholder` keeps its own: a handler changes it and the
//! next view reads it.

pub mod card;
pub mod check_in_banner;
pub mod extras;
pub mod peek_clearance;
pub mod personalize;
pub mod postage_stamp;
pub mod postcard;
pub mod telemetry_ask;

use std::cell::RefCell;
use std::collections::HashSet;

pub use extras::view;
pub use postcard::ReleaseNotes;

/// The window the placeholder theme source knows (`settings::theme::placeholder`).
pub const DEMO_WINDOW: &str = "w-1";

/// `useDefaultBrowserCheckIn(windowId)`: the check-in card is due in this window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckIn {
    pub visible: bool,
}

/// What the telemetry ask reads: `!decided && !askDone`, an onboarding that runs, and an onboarding that finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TelemetryAsk {
    pub due: bool,
    pub onboarding: bool,
    pub completed: bool,
}

/// `usePersonalizePanel`: the panel is open in this window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonalizeState {
    pub window: String,
}

/// The reads of the cards.
pub trait Cards {
    fn check_in(&self, window: &str) -> CheckIn;
    fn telemetry(&self, window: &str) -> TelemetryAsk;
    /// `usePendingReleaseNotes`: the notes the postcard shows.
    fn release_notes(&self, window: &str) -> Option<ReleaseNotes>;
    /// `useReleaseNotesPage(windowId)`: the notes of the release page open in this window.
    fn release_page(&self, window: &str) -> Option<ReleaseNotes>;
    fn personalize(&self, window: &str) -> Option<PersonalizeState>;
    /// `usePeekSpan`, `None` also while the Peek leaves (`usePeekLeaving`).
    fn peek_span(&self, window: &str) -> Option<(f64, f64)>;
}

/// The actions of the cards.
pub trait CardsHost {
    /// `openSettings(page)`; the handler also opens the Settings window.
    fn open_settings(&mut self, page: &str);
    /// `leaveFeedback`: dismiss the check-in card; the handler also opens Report a Problem.
    fn leave_feedback(&mut self);
    /// `setSharing(true, "ask", placement)`.
    fn share(&mut self, place: &str, shown_tabs: u32);
    /// `setSharing(false, "ask")`.
    fn not_now(&mut self);
    fn dismiss_ask(&mut self);
    fn dismiss_check_in(&mut self);
    fn open_release_notes(&mut self, window: &str);
    fn close_release_notes(&mut self);
    fn retire_postcard(&mut self);
    /// `setPersonalizePanel`: the window whose panel is open, or `None`.
    fn set_personalize(&mut self, window: Option<&str>);
    /// `notePageOverlay(kind)`.
    fn note_page_overlay(&mut self, kind: &str);
}

/// The placeholder stores: the check-in card is due, the ask is due for a user who finished onboarding, a release
/// is pending, and the Personalize panel and the release page are closed.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoCards {
    pub check_in: bool,
    pub ask: TelemetryAsk,
    pub pending: Option<ReleaseNotes>,
    pub page: Option<String>,
    pub personalize: Option<String>,
    pub peek: Option<(f64, f64)>,
}

impl Default for DemoCards {
    fn default() -> Self {
        DemoCards {
            check_in: true,
            ask: TelemetryAsk {
                due: true,
                onboarding: false,
                completed: true,
            },
            pending: Some(postcard::DEMO_NOTES),
            page: None,
            personalize: None,
            peek: None,
        }
    }
}

impl Cards for DemoCards {
    fn check_in(&self, _window: &str) -> CheckIn {
        CheckIn {
            visible: self.check_in,
        }
    }
    fn telemetry(&self, _window: &str) -> TelemetryAsk {
        self.ask
    }
    fn release_notes(&self, _window: &str) -> Option<ReleaseNotes> {
        self.pending
    }
    fn release_page(&self, window: &str) -> Option<ReleaseNotes> {
        (self.page.as_deref() == Some(window)).then_some(postcard::DEMO_NOTES)
    }
    fn personalize(&self, window: &str) -> Option<PersonalizeState> {
        (self.personalize.as_deref() == Some(window)).then(|| PersonalizeState {
            window: window.to_owned(),
        })
    }
    fn peek_span(&self, _window: &str) -> Option<(f64, f64)> {
        self.peek
    }
}

impl CardsHost for DemoCards {
    fn open_settings(&mut self, _page: &str) {}
    fn leave_feedback(&mut self) {
        self.check_in = false;
    }
    fn share(&mut self, _place: &str, _shown_tabs: u32) {
        self.ask.due = false;
    }
    fn not_now(&mut self) {
        self.ask.due = false;
    }
    fn dismiss_ask(&mut self) {
        self.ask.due = false;
    }
    fn dismiss_check_in(&mut self) {
        self.check_in = false;
    }
    fn open_release_notes(&mut self, window: &str) {
        self.pending = None;
        self.page = Some(window.to_owned());
    }
    fn close_release_notes(&mut self) {
        self.page = None;
    }
    fn retire_postcard(&mut self) {
        self.pending = None;
    }
    fn set_personalize(&mut self, window: Option<&str>) {
        self.personalize = window.map(str::to_owned);
    }
    fn note_page_overlay(&mut self, _kind: &str) {}
}

/// A [`CardsHost`] that records each call as one line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordingHost {
    pub calls: Vec<String>,
}

impl CardsHost for RecordingHost {
    fn open_settings(&mut self, page: &str) {
        self.calls.push(format!("open_settings {page}"));
    }
    fn leave_feedback(&mut self) {
        self.calls.push("leave_feedback".into());
    }
    fn share(&mut self, place: &str, shown_tabs: u32) {
        self.calls.push(format!("share {place} {shown_tabs}"));
    }
    fn not_now(&mut self) {
        self.calls.push("not_now".into());
    }
    fn dismiss_ask(&mut self) {
        self.calls.push("dismiss_ask".into());
    }
    fn dismiss_check_in(&mut self) {
        self.calls.push("dismiss_check_in".into());
    }
    fn open_release_notes(&mut self, window: &str) {
        self.calls.push(format!("open_release_notes {window}"));
    }
    fn close_release_notes(&mut self) {
        self.calls.push("close_release_notes".into());
    }
    fn retire_postcard(&mut self) {
        self.calls.push("retire_postcard".into());
    }
    fn set_personalize(&mut self, window: Option<&str>) {
        self.calls
            .push(format!("set_personalize {}", window.unwrap_or("none")));
    }
    fn note_page_overlay(&mut self, kind: &str) {
        self.calls.push(format!("note_page_overlay {kind}"));
    }
}

/// Everything the cards keep between two views.
#[derive(Clone, Debug, Default)]
pub struct Fixture {
    pub cards: DemoCards,
    pub host: RecordingHost,
    /// The keys of the cards under the pointer (`useHover`).
    pub hovered: HashSet<&'static str>,
    /// The tabs that showed the telemetry ask (`shownTabs`).
    pub ask_tabs: HashSet<String>,
    /// The card slots that a Peek moved and that noted it (`NtpCard.tsx:24-26`).
    pub moved: HashSet<&'static str>,
}

thread_local! {
    static FIXTURE: RefCell<Fixture> = RefCell::default();
}

/// Run `f` on the fixture.
pub fn with<R>(f: impl FnOnce(&mut Fixture) -> R) -> R {
    FIXTURE.with(|x| f(&mut x.borrow_mut()))
}

/// Run one action on the stores and on the recording.
pub fn act(f: impl Fn(&mut dyn CardsHost)) {
    with(|x| {
        f(&mut x.cards);
        f(&mut x.host);
    });
}

fn hovered(key: &'static str) -> bool {
    with(|x| x.hovered.contains(key))
}

fn set_hovered(key: &'static str, on: bool) {
    with(|x| {
        if on {
            x.hovered.insert(key);
        } else {
            x.hovered.remove(key);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_changes_the_stores_and_is_recorded() {
        with(|x| *x = Fixture::default());
        act(|h| h.dismiss_check_in());
        act(|h| h.open_release_notes(DEMO_WINDOW));
        act(|h| h.share("new_tab_corner", 1));
        with(|x| {
            assert!(!x.cards.check_in(DEMO_WINDOW).visible);
            assert!(x.cards.release_notes(DEMO_WINDOW).is_none());
            assert!(x.cards.release_page(DEMO_WINDOW).is_some());
            assert!(x.cards.release_page("w-2").is_none());
            assert!(!x.cards.telemetry(DEMO_WINDOW).due);
            assert_eq!(
                x.host.calls,
                [
                    "dismiss_check_in",
                    "open_release_notes w-1",
                    "share new_tab_corner 1"
                ]
            );
        });
    }
}
