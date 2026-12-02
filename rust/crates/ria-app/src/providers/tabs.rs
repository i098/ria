// Ported from ardia apps/browser/src/state/session/persist.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tabs family (issue #469): the windows, tabs, pins and selection of the saved session behind
//! `Providers::tabs`.
//!
//! Ardia's session store saves `session.json` and reads it back at launch (`persist.ts:255` `loadSession`,
//! `:307` `startPersistence`). In Ria the host writes the same document on each change of the strip and at shutdown
//! (`ria-host-mac` `launch/saved_session.rs`, `write_strip`), and restores the strip from it at launch. This provider
//! reads the same document, so a screen sees the tabs that the user has now and that a relaunch brings back.
//!
//! Changes from Ardia:
//! - The provider reads the file on each call; Ardia keeps the session in memory. The `ria-state` stores `tabs`,
//!   `windows`, `pins` and `session` are still `todo!()` (slices 2.8, 2.9, 2.13, 2.33).
//! - The host saves no tab title, so a row's title is its URL.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use ria_host_mac::launch::app_data::AppData;
use ria_ui::provider::{Providers, Row, Tab, Tabs};
use serde_json::Value;

/// Put the saved session of the window's profile behind `Providers::tabs`.
pub fn register(data: &AppData, providers: &mut Providers) {
    if let Some(tabs) = session_tabs(data) {
        providers.set_tabs(tabs);
    }
}

/// The reader of the saved session of the window's profile; the omnibox suggestions read it too.
pub(super) fn session_tabs(data: &AppData) -> Option<Rc<SessionTabs>> {
    // The profile folder is `<data>/Chromium/<profile>`; `session.json` is in `<data>`.
    let data_dir = Path::new(data.profile_dir()).ancestors().nth(2)?;
    Some(Rc::new(SessionTabs {
        file: data_dir.join("session.json"),
        // The strip saves `Profile <id>` as `<id>` and `Default` as the empty ID (`host_launch.rs` `profile_ready`).
        profile: data
            .profile()
            .strip_prefix("Profile ")
            .unwrap_or_default()
            .to_owned(),
    }))
}

/// The tabs of the saved session of one profile.
pub(super) struct SessionTabs {
    file: PathBuf,
    profile: String,
}

impl Tabs for SessionTabs {
    fn tabs(&self) -> Vec<Tab> {
        std::fs::read(&self.file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .map_or_else(Vec::new, |session| tabs_of(&session, &self.profile))
    }
}

/// The tabs of `profile` in `session`, window by window in `windowOrder`, each window in its `tabIds` order. Window
/// numbers start at 1. A tab is pinned when its `pin` is a row or a tile (`pinned` before version 6).
fn tabs_of(session: &Value, profile: &str) -> Vec<Tab> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let windows = list(&session["windows"]);
    let tabs = list(&session["tabs"]);
    let old_pins = session["version"].as_i64().unwrap_or(0) < 6;
    let ordered: Vec<&Value> = list(&session["windowOrder"])
        .iter()
        .filter_map(|id| windows.iter().find(|w| w["id"] == *id))
        .collect();
    let rest = windows.iter().filter(|w| !ordered.contains(w));
    ordered
        .iter()
        .copied()
        .chain(rest)
        .filter(|window| window["profileId"].as_str() == Some(profile))
        .enumerate()
        .flat_map(|(index, window)| {
            let active = window["activeTabIds"][profile].as_str();
            list(&window["tabIds"])
                .into_iter()
                .filter_map(|id| tabs.iter().find(|tab| tab["id"] == id).cloned())
                .map(|tab| {
                    let id = tab["id"].as_str().unwrap_or_default().to_owned();
                    let url = tab["url"].as_str().unwrap_or_default().to_owned();
                    Tab {
                        active: active == Some(id.as_str()),
                        pinned: if old_pins {
                            tab["pinned"].as_bool() == Some(true)
                        } else {
                            matches!(tab["pin"]["as"].as_str(), Some("row" | "tile"))
                        },
                        row: Row {
                            title: tab["title"].as_str().unwrap_or(&url).to_owned(),
                            detail: String::new(),
                            id,
                        },
                        window: index + 1,
                        url,
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::tabs_of;

    #[test]
    fn reads_the_saved_strip_of_the_profile() {
        let session = json!({
            "version": 11,
            "windowOrder": ["w2", "ria-early-window"],
            "windows": [
                {"id": "ria-early-window", "profileId": "", "tabIds": ["ria-b", "ria-a"],
                 "activeTabIds": {"": "ria-a"}},
                {"id": "w2", "profileId": "", "tabIds": ["c"], "activeTabIds": {"": "c"}},
                {"id": "w3", "profileId": "p1", "tabIds": ["d"]},
            ],
            "tabs": [
                {"id": "ria-a", "windowId": "ria-early-window", "url": "https://a.test/", "pin": null},
                {"id": "ria-b", "windowId": "ria-early-window", "url": "https://b.test/", "pin": {"as": "row"}},
                {"id": "c", "windowId": "w2", "url": "https://c.test/", "title": "C", "pin": {"as": "folder"}},
                {"id": "d", "windowId": "w3", "url": "https://d.test/"},
            ],
        });
        let rows: Vec<_> = tabs_of(&session, "")
            .into_iter()
            .map(|t| (t.row.id, t.row.title, t.window, t.pinned, t.active))
            .collect();
        assert_eq!(
            rows,
            [
                ("c".into(), "C".into(), 1, false, true),
                ("ria-b".into(), "https://b.test/".into(), 2, true, false),
                ("ria-a".into(), "https://a.test/".into(), 2, false, true),
            ]
        );
        let old = json!({"version": 5, "windows": [{"id": "w", "profileId": "", "tabIds": ["t"]}],
                         "tabs": [{"id": "t", "url": "u", "pinned": true}]});
        assert!(tabs_of(&old, "")[0].pinned);
        assert!(tabs_of(&json!({}), "").is_empty());
    }
}
