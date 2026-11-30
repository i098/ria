// Ported from ardia apps/browser/src/state/history/engineSync.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The history store behind the History page (issue #466): the engine's history of the profile, which Chromium saves
//! in the profile folder, so the visits stay after a relaunch.
//!
//! Changes from Ardia:
//! - Ardia keeps a copy of the history in its own store and merges each `history.changed` batch into it. Ria reads
//!   the whole history again (`history.query`) after each batch; the engine sends a batch at most once per its batch
//!   delay.
//! - `HistoryAction::Open` changes nothing here: the tabs store opens the URLs (issue #469).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use objc2_foundation::{NSDate, NSTimeZone};
use ria_host_mac::launch::app_data::AppData;
use ria_state::browser::HistoryEntry;
use ria_state::kernel::Number;
use ria_ui::pages::history::source::{self, HistoryAction, HistorySource, PlaceholderHistory};
use ria_ui::pages::layout::source::{LocalClock, set_local_clock};
use ria_ui::provider::{self, Providers, Row, Visit};
use serde_json::{Value, json};

/// `queryHistory` (`packages/ardiacore/src/history.ts:19`): the default limits of Ardia.
const MAX_URLS: u32 = 5000;
const MAX_VISITS: u32 = 50;

type Visits = Rc<RefCell<Vec<HistoryEntry>>>;

pub fn register(data: &AppData, providers: &mut Providers) {
    // shortcut: one history per UI thread, so every window shows the first window's profile; key it by profile when
    // a second profile opens a window.
    let visits = VISITS.with_borrow_mut(|v| v.get_or_insert_with(|| start(data)).clone());
    providers.set_history(Rc::new(VisitRows(visits)));
}

thread_local! {
    static VISITS: RefCell<Option<Visits>> = const { RefCell::new(None) };
}

fn start(data: &AppData) -> Visits {
    let visits = Visits::default();
    set_local_clock(Rc::new(SystemClock));
    source::set_source(Box::new(EngineHistory {
        data: data.clone(),
        visits: visits.clone(),
        requests: PlaceholderHistory {
            visits: Vec::new(),
            ..PlaceholderHistory::default()
        },
    }));
    let profile_dir = data.profile_dir().to_owned();
    let (changed, on_change) = (data.clone(), visits.clone());
    data.engine().on_event("history.changed", move |payload| {
        if payload["profile"].as_str() == Some(&profile_dir) {
            query(&changed, &on_change);
        }
    });
    let (watched, on_watch) = (data.clone(), visits.clone());
    call(data, "ac_history_watch", json!({}), move |_| {
        query(&watched, &on_watch)
    });
    visits
}

fn call(data: &AppData, name: &str, mut args: Value, done: impl FnOnce(Option<Value>) + 'static) {
    args["profile"] = json!(data.profile());
    let name_owned = name.to_owned();
    data.engine()
        .call(name, data.profile_dir(), false, args, move |reply| {
            done(
                reply
                    .inspect_err(|error| eprintln!("[ria] {name_owned}: {error:?}"))
                    .ok(),
            )
        });
}

fn query(data: &AppData, visits: &Visits) {
    let (redraw, visits) = (data.clone(), visits.clone());
    let args = json!({ "maxUrls": MAX_URLS, "maxVisits": MAX_VISITS });
    call(data, "ac_history_query", args, move |reply| {
        let Some(reply) = reply else { return };
        *visits.borrow_mut() = entries(&reply);
        redraw.redraw();
    });
}

/// The `history.query` reply as the rows of the History page, the latest visit first.
fn entries(reply: &Value) -> Vec<HistoryEntry> {
    let mut rows: Vec<HistoryEntry> = reply["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let times: Vec<Number> = e["v"]
                .as_array()?
                .iter()
                .filter_map(Value::as_f64)
                .map(Number)
                .collect();
            Some(HistoryEntry {
                url: e["u"].as_str()?.to_owned(),
                title: e["t"].as_str().unwrap_or_default().to_owned(),
                favicon: None,
                visits: Number(e["n"].as_f64().unwrap_or(1.0)),
                last_visit: times
                    .iter()
                    .copied()
                    .fold(Number(0.0), |a, b| if b.0 > a.0 { b } else { a }),
                visit_times: Some(times),
            })
        })
        .collect();
    rows.sort_by(|a, b| b.last_visit.0.total_cmp(&a.last_visit.0));
    rows
}

/// The History page's source: the engine's visits, and the page's requests as the placeholder keeps them.
struct EngineHistory {
    data: AppData,
    visits: Visits,
    requests: PlaceholderHistory,
}

impl HistorySource for EngineHistory {
    fn visits(&self, _profile_id: &str) -> Vec<HistoryEntry> {
        self.visits.borrow().clone()
    }

    fn active_tab(&self, window_id: &str) -> Option<String> {
        self.requests.active_tab(window_id)
    }

    fn search_focus_request(&self) -> Option<String> {
        self.requests.search_focus_request()
    }

    fn clear_data_request(&self) -> Option<String> {
        self.requests.clear_data_request()
    }

    fn apply(&mut self, action: HistoryAction) {
        if let HistoryAction::Remove { urls, .. } = &action {
            // `removeHistory`: the page drops the rows now; `history.changed` reads the engine again after the delete.
            self.visits.borrow_mut().retain(|v| !urls.contains(&v.url));
            call(
                &self.data,
                "history.deleteUrls",
                json!({ "urls": urls }),
                |_| {},
            );
        }
        self.requests.apply(action);
    }
}

/// The `History` provider of the window: the same visits as rows.
struct VisitRows(Visits);

impl provider::History for VisitRows {
    fn visits(&self) -> Vec<Visit> {
        self.0
            .borrow()
            .iter()
            .map(|v| Visit {
                row: Row {
                    id: v.url.clone(),
                    title: v.title.clone(),
                    detail: v.url.clone(),
                },
                url: v.url.clone(),
                at: (v.last_visit.0 / 1000.0) as i64,
            })
            .collect()
    }
}

/// The clock of the Mac: the History page groups real visits by the real day.
struct SystemClock;

impl LocalClock for SystemClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    }

    fn offset_ms(&self, utc_ms: i64) -> i64 {
        let date = NSDate::dateWithTimeIntervalSince1970(utc_ms as f64 / 1000.0);
        NSTimeZone::localTimeZone().secondsFromGMTForDate(&date) as i64 * 1000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_reply_lists_the_latest_visit_first() {
        let reply = json!({ "entries": [
            { "u": "https://a.example/", "t": "A", "n": 2, "v": [1000, 5000] },
            { "u": "https://b.example/", "t": "", "n": 1, "v": [3000] },
            { "t": "no url", "n": 1, "v": [9000] },
        ]});
        let rows = entries(&reply);
        assert_eq!(
            rows.iter()
                .map(|r| (r.url.as_str(), r.last_visit.0))
                .collect::<Vec<_>>(),
            [
                ("https://a.example/", 5000.0),
                ("https://b.example/", 3000.0)
            ]
        );
        assert_eq!(rows[0].visits, Number(2.0));
    }
}
