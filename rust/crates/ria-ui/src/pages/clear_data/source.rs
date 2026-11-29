// Ported from ardia apps/browser/src/state/profiles/profileData.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the Clear Browsing Data dialog: what `ClearDataDialog.tsx` reads from
//! `state/profiles` (`useProfileName`, `useProfileOrder`) and `state/browser` (`isIncognitoProfile`), and the clear
//! it asks for as a [`ClearDataAction`].
//!
//! Changes from Ardia:
//! - Ria has no profile store and no engine yet, so [`PlaceholderClearData`] logs each request and answers it with
//!   a fixture outcome; it deletes no history, browser data or file. A screen reads it through [`with_source`]; a
//!   store calls [`set_source`] once when it starts.
//! - `clearBrowsingData` returns a promise. Here [`ClearDataSource::apply`] returns a [`ClearOutcome`]: whether
//!   the clear succeeds and after how long, or a request that never ends.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Duration;

use ria_state::browser::is_incognito_profile;

/// The time a placeholder clear takes.
const LATENCY: Duration = Duration::from_millis(800);

/// A time range of the dialog (`RANGES`, `ClearDataDialog.tsx:14-20`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClearRange {
    #[default]
    Hour,
    Day,
    Week,
    Month,
    All,
}

impl ClearRange {
    pub const ALL: [ClearRange; 5] = [
        ClearRange::Hour,
        ClearRange::Day,
        ClearRange::Week,
        ClearRange::Month,
        ClearRange::All,
    ];

    pub fn value(self) -> &'static str {
        match self {
            ClearRange::Hour => "hour",
            ClearRange::Day => "day",
            ClearRange::Week => "week",
            ClearRange::Month => "month",
            ClearRange::All => "all",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ClearRange::Hour => "Last hour",
            ClearRange::Day => "Last 24 hours",
            ClearRange::Week => "Last 7 days",
            ClearRange::Month => "Last 4 weeks",
            ClearRange::All => "All time",
        }
    }

    pub fn parse(value: &str) -> Option<ClearRange> {
        ClearRange::ALL.into_iter().find(|r| r.value() == value)
    }

    /// The length of the range in milliseconds; `None` is all time (`ms: Infinity`).
    pub fn ms(self) -> Option<i64> {
        const DAY: i64 = 86_400_000;
        match self {
            ClearRange::Hour => Some(3_600_000),
            ClearRange::Day => Some(DAY),
            ClearRange::Week => Some(7 * DAY),
            ClearRange::Month => Some(28 * DAY),
            ClearRange::All => None,
        }
    }

    /// `since` (`ClearDataDialog.tsx:46`): the start of the range for a clear that starts at `now_ms`.
    pub fn since(self, now_ms: i64) -> Option<i64> {
        self.ms().map(|ms| now_ms - ms)
    }
}

/// `BrowsingDataType` (`platform/profiles`): the kinds of data that the dialog clears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowsingDataType {
    History,
    SiteData,
    Cache,
}

/// A write of the dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum ClearDataAction {
    /// `clearBrowsingData(profile, types, since)` and, with history, `clearHistory(profileId, since, startedAt)`
    /// (`ClearDataDialog.tsx:52-60`).
    Request {
        range: ClearRange,
        /// The start of the range at the press; `None` is all time.
        since: Option<i64>,
        profile: String,
        types: Vec<BrowsingDataType>,
    },
}

/// What a request gives: success or failure after `after`; an `after` of `None` never ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClearOutcome {
    pub after: Option<Duration>,
    pub ok: bool,
}

/// What the dialog reads and writes. The profile, browser and history stores replace [`PlaceholderClearData`]
/// later; the dialog keeps its call sites.
pub trait ClearDataSource {
    /// `useProfileName(profileId)`.
    fn profile_name(&self, profile_id: &str) -> String;
    /// `useProfileOrder((o) => o.length)`: the number of profiles.
    fn profile_count(&self) -> usize;
    /// `isIncognitoProfile(profileId)`: a private profile has no engine data to clear (`ClearDataDialog.tsx:53`).
    fn is_private(&self, profile_id: &str) -> bool;
    /// Start one clear.
    fn apply(&mut self, action: ClearDataAction) -> ClearOutcome;
}

/// The placeholder store: the profiles, the outcomes of the next requests and every request it received.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderClearData {
    /// Id and name of each profile.
    pub profiles: Vec<(String, String)>,
    /// The outcomes of the next requests, first first; when empty a request succeeds after [`LATENCY`].
    pub outcomes: VecDeque<ClearOutcome>,
    pub log: Vec<ClearDataAction>,
}

impl Default for PlaceholderClearData {
    /// The fixture of `RIA_CLEAR_DATA`: see [`PlaceholderClearData::fixture`].
    fn default() -> Self {
        PlaceholderClearData::fixture(&std::env::var("RIA_CLEAR_DATA").unwrap_or_default())
    }
}

impl PlaceholderClearData {
    /// `RIA_CLEAR_DATA`: empty for two profiles whose clears succeed, `single` for one profile, `pending` for
    /// clears that never end, `retry` for a first clear that fails.
    pub fn fixture(name: &str) -> PlaceholderClearData {
        let mut profiles = vec![("default".to_owned(), "Personal".to_owned())];
        if name != "single" {
            profiles.push(("work".to_owned(), "Work".to_owned()));
        }
        let outcomes = match name {
            "pending" => VecDeque::from([ClearOutcome {
                after: None,
                ok: true,
            }]),
            "retry" => VecDeque::from([ClearOutcome {
                after: Some(LATENCY),
                ok: false,
            }]),
            _ => VecDeque::new(),
        };
        PlaceholderClearData {
            profiles,
            outcomes,
            log: Vec::new(),
        }
    }
}

impl ClearDataSource for PlaceholderClearData {
    fn profile_name(&self, profile_id: &str) -> String {
        self.profiles
            .iter()
            .find(|(id, _)| id == profile_id)
            .map(|(_, name)| name.clone())
            .unwrap_or_default()
    }

    fn profile_count(&self) -> usize {
        self.profiles.len()
    }

    fn is_private(&self, profile_id: &str) -> bool {
        is_incognito_profile(profile_id)
    }

    fn apply(&mut self, action: ClearDataAction) -> ClearOutcome {
        let ClearDataAction::Request { profile, .. } = &action;
        // A private profile clears only the in-app history, at once (`ClearDataDialog.tsx:53-60`).
        let outcome = if self.is_private(profile) {
            ClearOutcome {
                after: Some(Duration::ZERO),
                ok: true,
            }
        } else {
            self.outcomes.pop_front().unwrap_or(ClearOutcome {
                after: Some(LATENCY),
                ok: true,
            })
        };
        self.log.push(action);
        outcome
    }
}

thread_local! {
    static SOURCE: RefCell<Box<dyn ClearDataSource>> = RefCell::new(Box::new(PlaceholderClearData::default()));
}

/// Run `body` on the clear-data source of this thread. `body` must not call `with_source` again.
pub fn with_source<R>(body: impl FnOnce(&mut dyn ClearDataSource) -> R) -> R {
    SOURCE.with(|source| body(&mut **source.borrow_mut()))
}

/// Replace the clear-data source of this thread.
pub fn set_source(source: Box<dyn ClearDataSource>) {
    SOURCE.with(|s| *s.borrow_mut() = source);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(profile: &str) -> ClearDataAction {
        ClearDataAction::Request {
            range: ClearRange::Hour,
            since: ClearRange::Hour.since(10_000_000),
            profile: profile.into(),
            types: vec![BrowsingDataType::History],
        }
    }

    #[test]
    fn ranges_start_before_now_and_all_time_has_no_start() {
        assert_eq!(ClearRange::Hour.since(10_000_000), Some(6_400_000));
        assert_eq!(ClearRange::Month.ms(), Some(28 * 86_400_000));
        assert_eq!(ClearRange::All.since(10_000_000), None);
        assert!(
            ClearRange::ALL
                .into_iter()
                .all(|r| ClearRange::parse(r.value()) == Some(r))
        );
    }

    #[test]
    fn retry_fixture_fails_once_then_succeeds() {
        let mut source = PlaceholderClearData::fixture("retry");
        assert!(!source.apply(request("default")).ok);
        assert!(source.apply(request("default")).ok);
        assert_eq!(source.log.len(), 2);
    }

    #[test]
    fn private_profile_clears_at_once() {
        let mut source = PlaceholderClearData::fixture("pending");
        let outcome = source.apply(request("incognito:window-1@default"));
        assert_eq!(outcome.after, Some(Duration::ZERO));
        assert_eq!(source.apply(request("default")).after, None);
    }
}
