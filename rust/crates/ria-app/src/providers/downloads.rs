// Ported from ardia apps/browser/src/state/downloads/downloadsSlice.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The downloads store of the app (issue #467): the engine's downloads in the fixture that the downloads popover,
//! the Downloads page and the download menus read (`ria_ui::downloads::source`), and in the `Downloads` provider.
//!
//! Changes from Ardia:
//! - `ria_state::downloads` is still `todo!()` (slice 2.34), so the list lives here: the engine's `ac_downloads_list`
//!   at launch and its `downloads.changed` events go through `upsertDownload`, and the list is saved in
//!   `ria-downloads.json` of the profile folder, as Ardia saves `downloads` in its browser store.
//! - The file also keeps the ids that the user removed, so a download that the engine still lists does not come
//!   back after a relaunch.
//! - Downloads of private profiles are not listed, and every download shows in the one browser window.
//! - The `downloads.changed` events come from the engine before the download mover rewrites a moved path.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use ria_host_mac::launch::app_data::AppData;
use ria_ui::downloads::source::{self, Download, DownloadAction, State, WINDOW};
use ria_ui::provider::{self, Providers, Row};
use serde_json::{Value, json};

/// `MAX_DOWNLOADS` (`downloadsSlice.ts:21`).
const MAX_DOWNLOADS: usize = 100;
const FILE: &str = "ria-downloads.json";

struct Store {
    data: AppData,
    file: PathBuf,
    /// The ids that the user removed or cleared.
    removed: RefCell<BTreeSet<String>>,
    /// The text of the file as last written.
    saved: RefCell<String>,
}

thread_local! {
    static WATCHING: Cell<bool> = const { Cell::new(false) };
}

/// Put the downloads store in place of the seed downloads.
pub fn register(data: &AppData, providers: &mut Providers) {
    let store = Rc::new(Store {
        data: data.clone(),
        file: Path::new(data.profile_dir()).join(FILE),
        removed: RefCell::default(),
        saved: RefCell::default(),
    });
    providers.set_downloads(store.clone());
    // shortcut: one store for the first browser window's profile; key it by profile when a second window opens one.
    if WATCHING.replace(true) {
        return;
    }
    let text = std::fs::read_to_string(&store.file).unwrap_or_default();
    let saved: Value = serde_json::from_str(&text).unwrap_or_default();
    *store.saved.borrow_mut() = text;
    store.removed.borrow_mut().extend(
        saved["removed"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|id| id.as_str().map(str::to_owned)),
    );
    let rows: Vec<Download> = saved["downloads"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(download)
        .collect();
    source::update(|f| {
        f.downloads = rows;
        f.open = false;
    });
    source::set_store(store.clone());
    let listed = store.clone();
    data.engine().call(
        "ac_downloads_list",
        data.profile_dir(),
        false,
        json!({}),
        move |reply| {
            let reply = reply.unwrap_or_default();
            for d in reply["downloads"].as_array().into_iter().flatten() {
                listed.upsert(d);
            }
            listed.data.redraw();
        },
    );
    let events = store.clone();
    data.engine().on_event("downloads.changed", move |payload| {
        events.upsert(&payload["download"]);
        events.data.redraw();
    });
}

/// A download of the engine (`ArdiaServices` `Describe`), or None for a row without an id or a known state.
fn download(v: &Value) -> Option<Download> {
    let text = |key: &str| v[key].as_str().unwrap_or_default().to_owned();
    let number = |key: &str| v[key].as_f64().unwrap_or_default().max(0.0);
    let state = match v["state"].as_str()? {
        "downloading" => State::Downloading,
        "finished" => State::Finished,
        "failed" => State::Failed,
        "cancelled" => State::Cancelled,
        _ => return None,
    };
    let path = text("path");
    Some(Download {
        id: v["id"].as_str()?.to_owned(),
        window: WINDOW.to_owned(),
        url: text("url"),
        filename: text("filename"),
        exists: state != State::Finished || Path::new(&path).exists(),
        path,
        state,
        paused: v["paused"].as_bool().unwrap_or_default(),
        dangerous: v["dangerous"].as_bool().unwrap_or_default(),
        received: number("received"),
        total: number("total"),
        speed: number("speed"),
        opens_when_done: v["opensWhenDone"].as_bool().unwrap_or_default(),
    })
}

/// The saved form of `d`: `withoutProgress` (`progress.ts:11`) drops the progress of a running download.
fn saved(d: &Download) -> Value {
    let running = d.state == State::Downloading;
    let progress = |n: f64| if running { 0.0 } else { n };
    json!({
        "id": d.id,
        "url": d.url,
        "filename": d.filename,
        "path": d.path,
        "state": match d.state {
            State::Downloading => "downloading",
            State::Finished => "finished",
            State::Failed => "failed",
            State::Cancelled => "cancelled",
        },
        "paused": d.paused,
        "dangerous": d.dangerous,
        "received": progress(d.received),
        "total": progress(d.total),
        "speed": 0.0,
        "opensWhenDone": d.opens_when_done,
    })
}

/// Runs a system tool on `path` and does not wait for it.
fn spawn(tool: &str, args: &[&str]) {
    if let Err(error) = Command::new(tool).args(args).spawn() {
        eprintln!("[ria] downloads: {tool}: {error}");
    }
}

impl Store {
    /// `upsertDownload` (`downloadsSlice.ts:64-87`).
    fn upsert(&self, v: &Value) {
        if v["offTheRecord"].as_bool() == Some(true) {
            return;
        }
        let Some(mut d) = download(v) else {
            return;
        };
        if d.state != State::Downloading && self.removed.borrow().contains(&d.id) {
            return;
        }
        let mut open_file = None;
        source::update(|f| {
            let listed = f.downloads.iter().position(|x| x.id == d.id);
            if d.path.is_empty() && matches!(d.state, State::Downloading | State::Cancelled) {
                if let Some(i) = listed.filter(|_| d.state == State::Cancelled) {
                    f.downloads.remove(i);
                }
                return;
            }
            match listed {
                Some(i) => {
                    let was = &f.downloads[i];
                    d.opens_when_done = was.opens_when_done;
                    if was.state == State::Downloading
                        && d.state == State::Finished
                        && d.opens_when_done
                    {
                        open_file = Some(d.path.clone());
                    }
                    f.downloads[i] = d;
                }
                None => {
                    f.downloads.insert(0, d);
                    f.downloads.truncate(MAX_DOWNLOADS);
                    f.set_open(true);
                }
            }
        });
        if let Some(path) = open_file {
            spawn("open", &[&path]);
        }
    }

    /// `ac_downloads_command` (`ArdiaServices downloadCommand:id:`).
    fn command(&self, command: &str, id: &str) {
        self.data.engine().call(
            "ac_downloads_command",
            self.data.profile_dir(),
            false,
            json!({"id": id, "command": command}),
            |_| {},
        );
    }
}

impl source::Store for Store {
    fn act(&self, d: &Download, action: DownloadAction) {
        match action {
            DownloadAction::Pause => self.command("pause", &d.id),
            DownloadAction::Resume => self.command("resume", &d.id),
            DownloadAction::Cancel => self.command("cancel", &d.id),
            DownloadAction::Keep => self.command("keep", &d.id),
            DownloadAction::Open => spawn("open", &[&d.path]),
            DownloadAction::Reveal => spawn("open", &["-R", &d.path]),
            // shortcut: a move into ~/.Trash has no Put Back; use NSFileManager trashItemAtURL when Ria links it.
            DownloadAction::Trash => {
                let trash = std::env::home_dir().map(|home| home.join(".Trash").join(&d.filename));
                if let Some(trash) = trash.filter(|t| !d.filename.is_empty() && !t.exists())
                    && let Err(error) = std::fs::rename(&d.path, trash)
                {
                    eprintln!("[ria] downloads: trash {}: {error}", d.path);
                }
            }
            DownloadAction::OpenWhenDone | DownloadAction::Remove => {}
        }
    }

    fn save(&self, downloads: &[Download]) {
        {
            let kept: BTreeSet<&str> = downloads.iter().map(|d| d.id.as_str()).collect();
            let before: Value = serde_json::from_str(&self.saved.borrow()).unwrap_or_default();
            let gone = before["downloads"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| d["id"].as_str())
                .filter(|id| !kept.contains(id))
                .map(str::to_owned)
                .collect::<Vec<_>>();
            self.removed.borrow_mut().extend(gone);
        }
        let text = json!({
            "downloads": downloads.iter().map(saved).collect::<Vec<_>>(),
            "removed": *self.removed.borrow(),
        })
        .to_string();
        if *self.saved.borrow() == text {
            return;
        }
        let partial = self.file.with_extension("json.partial");
        match std::fs::write(&partial, &text).and_then(|()| std::fs::rename(&partial, &self.file)) {
            Ok(()) => *self.saved.borrow_mut() = text,
            Err(error) => eprintln!("[ria] downloads: save {}: {error}", self.file.display()),
        }
    }
}

impl provider::Downloads for Store {
    fn downloads(&self) -> Vec<provider::Download> {
        source::fixture()
            .downloads
            .into_iter()
            .map(|d| provider::Download {
                row: Row {
                    id: d.id,
                    title: d.filename,
                    detail: d.path,
                },
                url: d.url,
                state: match d.state {
                    State::Downloading => provider::DownloadState::InProgress,
                    State::Finished => provider::DownloadState::Done,
                    State::Cancelled => provider::DownloadState::Cancelled,
                    State::Failed => provider::DownloadState::Failed,
                },
                progress: (d.received as u64, d.total as u64),
            })
            .collect()
    }
}
