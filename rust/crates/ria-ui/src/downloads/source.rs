// Ported from ardia apps/browser/src/state/downloads/actions.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder data of the downloads panel: the downloads of each window ([`Download`]), the chrome the
//! button sits in ([`DownloadAnchor`]) and the actions on a download ([`DownloadAction`]).
//!
//! Changes from Ardia:
//! - Without a store the engine and the file system are not wired: an action changes the fixture, and Open and
//!   Reveal only record what they would ask the system ([`Fixture::note`]). The app sets a [`Store`] with
//!   [`set_store`]: it then gets each action and each changed list, and puts the engine's downloads in the fixture.
//! - A new download (`watchNewDownloads`, `state/windows/downloadWatch.ts`) is [`Fixture::arrive`], which also
//!   starts the magnet.
//! - `RIA_DOWNLOADS_ANCHOR` picks the anchor at launch (`top-strip`, `sidebar-left`, `sidebar-right`, `footer`,
//!   `closed`), and `RIA_DOWNLOADS_SLOW=1` runs the magnet 20 times slower, so that a proof can catch it in
//!   flight.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::menus::source::{DownloadState as MenuState, MenuDownload};

use super::tokens::flight;

/// The window of the fixture.
pub const WINDOW: &str = "w1";

/// `DownloadState` (`packages/ardiacore/src/downloads.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Downloading,
    Finished,
    Failed,
    Cancelled,
}

/// `Download`: one download of one window.
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub id: String,
    pub window: String,
    pub url: String,
    pub filename: String,
    pub path: String,
    pub state: State,
    pub paused: bool,
    pub dangerous: bool,
    pub received: f64,
    pub total: f64,
    /// Bytes per second.
    pub speed: f64,
    /// Whether the finished file is still on disk (`fileExists`).
    pub exists: bool,
    pub opens_when_done: bool,
}

/// Where the downloads button sits (`useTabLayout`, `useSidebarSide`, `useDownloadsInSidebarFooter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadAnchor {
    TopStrip,
    SidebarLeft,
    SidebarRight,
    Footer,
    /// The sidebar is closed and no button shows.
    Closed,
}

impl DownloadAnchor {
    pub const ALL: [DownloadAnchor; 5] = [
        DownloadAnchor::TopStrip,
        DownloadAnchor::SidebarLeft,
        DownloadAnchor::SidebarRight,
        DownloadAnchor::Footer,
        DownloadAnchor::Closed,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DownloadAnchor::TopStrip => "top-strip",
            DownloadAnchor::SidebarLeft => "sidebar-left",
            DownloadAnchor::SidebarRight => "sidebar-right",
            DownloadAnchor::Footer => "footer",
            DownloadAnchor::Closed => "closed",
        }
    }

    pub fn parse(name: &str) -> Option<DownloadAnchor> {
        DownloadAnchor::ALL.into_iter().find(|a| a.name() == name)
    }

    pub fn top_strip(self) -> bool {
        self == DownloadAnchor::TopStrip
    }
    pub fn sidebar_right(self) -> bool {
        self == DownloadAnchor::SidebarRight
    }
    pub fn footer(self) -> bool {
        self == DownloadAnchor::Footer
    }
    pub fn sidebar_open(self) -> bool {
        matches!(
            self,
            DownloadAnchor::SidebarLeft | DownloadAnchor::SidebarRight | DownloadAnchor::Footer
        )
    }
}

/// An action on a download (`state/downloads/actions.ts`, `openDownload.ts`, `revealFile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadAction {
    Pause,
    Resume,
    Cancel,
    Keep,
    Open,
    Reveal,
    OpenWhenDone,
    Remove,
    Trash,
}

/// A magnet in flight: the new download's file and when it left.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub id: String,
    pub path: String,
    pub at: Instant,
}

/// The fixture of the panel.
#[derive(Clone, Debug)]
pub struct Fixture {
    pub downloads: Vec<Download>,
    pub anchor: DownloadAnchor,
    /// `downloadsOpen` of the window, and when it last opened.
    pub open: bool,
    pub opened_at: Instant,
    /// The row under the pointer.
    pub hovered: Option<String>,
    pub flight: Option<Flight>,
    pub slow: bool,
    /// What the last action asked of the system.
    pub note: String,
    arrivals: usize,
    /// The actions that [`update`] still hands to the [`Store`].
    sent: Vec<(Download, DownloadAction)>,
}

fn download(id: &str, filename: &str, state: State) -> Download {
    Download {
        id: id.into(),
        window: WINDOW.into(),
        url: format!("https://example.com/{filename}"),
        filename: filename.into(),
        path: format!("/Users/ria/Downloads/{filename}"),
        state,
        paused: false,
        dangerous: false,
        received: 0.0,
        total: 0.0,
        speed: 0.0,
        exists: true,
        opens_when_done: false,
    }
}

/// The downloads of the fixture: every state of a row, and one of another window.
pub fn seed() -> Vec<Download> {
    let mb = 1_000_000.0;
    vec![
        Download {
            received: 42.0 * mb,
            total: 118.0 * mb,
            speed: 6.4 * mb,
            ..download("d-active", "Ria-Installer.dmg", State::Downloading)
        },
        Download {
            received: 3.1 * mb,
            total: 12.0 * mb,
            paused: true,
            ..download("d-paused", "dataset.csv", State::Downloading)
        },
        Download {
            url: "http://example.com/setup.exe".into(),
            dangerous: true,
            received: 2.0 * mb,
            total: 2.0 * mb,
            ..download("d-blocked", "setup.exe", State::Downloading)
        },
        Download {
            received: 0.0,
            ..download("d-preparing", "", State::Downloading)
        },
        Download {
            received: 2.4 * mb,
            total: 2.4 * mb,
            ..download("d-done", "Quarterly Report.pdf", State::Finished)
        },
        Download {
            received: 812_000.0,
            total: 812_000.0,
            exists: false,
            ..download("d-missing", "photo.jpg", State::Finished)
        },
        Download {
            received: 4.0 * mb,
            total: 9.0 * mb,
            ..download("d-failed", "archive.zip", State::Failed)
        },
        download("d-cancelled", "notes.txt", State::Cancelled),
        Download {
            window: "w2".into(),
            ..download("d-other", "other-window.pdf", State::Finished)
        },
    ]
}

impl Fixture {
    fn new() -> Fixture {
        let anchor = std::env::var("RIA_DOWNLOADS_ANCHOR")
            .ok()
            .and_then(|a| DownloadAnchor::parse(&a))
            .unwrap_or(DownloadAnchor::TopStrip);
        let slow = std::env::var("RIA_DOWNLOADS_SLOW").as_deref() == Ok("1");
        let mut f = Fixture {
            downloads: seed(),
            anchor,
            open: true,
            opened_at: Instant::now(),
            hovered: None,
            flight: None,
            slow,
            note: String::new(),
            arrivals: 0,
            sent: Vec::new(),
        };
        // The proof launch catches the magnet in flight.
        if slow {
            f.arrive();
        }
        f
    }

    /// The downloads of `window`, newest first (`useDownloads`).
    pub fn of(&self, window: &str) -> Vec<Download> {
        self.downloads
            .iter()
            .filter(|d| d.window == window)
            .cloned()
            .collect()
    }

    /// `setDownloadsOpen`.
    pub fn set_open(&mut self, open: bool) {
        if open && !self.open {
            self.opened_at = Instant::now();
        }
        self.open = open;
    }

    /// `toggleDownloadsOpen`.
    pub fn toggle(&mut self) {
        self.set_open(!self.open);
    }

    /// `clearDownloads`: drops every download of `window` that is not downloading.
    pub fn clear(&mut self, window: &str) {
        self.downloads
            .retain(|d| d.window != window || d.state == State::Downloading);
        self.note = "Cleared the finished downloads".into();
    }

    /// Runs `action` on the download `id`.
    pub fn act(&mut self, id: &str, action: DownloadAction) {
        let Some(i) = self.downloads.iter().position(|d| d.id == id) else {
            return;
        };
        self.sent.push((self.downloads[i].clone(), action));
        let d = &mut self.downloads[i];
        let name = d.filename.clone();
        match action {
            DownloadAction::Pause => d.paused = true,
            DownloadAction::Resume => d.paused = false,
            DownloadAction::Cancel => {
                d.state = State::Cancelled;
                d.paused = false;
                d.dangerous = false;
            }
            DownloadAction::Keep => {
                d.dangerous = false;
                d.state = State::Finished;
            }
            DownloadAction::OpenWhenDone => d.opens_when_done = !d.opens_when_done,
            DownloadAction::Open => self.note = format!("Open {}", d.path),
            DownloadAction::Reveal => self.note = format!("Show {} in Finder", d.path),
            DownloadAction::Trash => {
                d.exists = false;
                self.note = format!("Move {} to Trash", d.path);
            }
            DownloadAction::Remove => {
                self.downloads.remove(i);
                self.note = format!("Removed {name} from the list");
            }
        }
    }

    /// A new download arrives in the fixture window and the magnet starts.
    pub fn arrive(&mut self) {
        self.arrivals += 1;
        let id = format!("d-new-{}", self.arrivals);
        let name = format!("download-{}.zip", self.arrivals);
        let d = Download {
            received: 0.0,
            total: 24_000_000.0,
            speed: 2_000_000.0,
            ..download(&id, &name, State::Downloading)
        };
        self.flight = Some(Flight {
            id,
            path: d.path.clone(),
            at: Instant::now(),
        });
        self.downloads.insert(0, d);
    }

    /// The magnet still in the air.
    pub fn flying(&self) -> Option<&Flight> {
        self.flight
            .as_ref()
            .filter(|f| f.at.elapsed() < self.flight_time())
    }

    /// The flight time, slowed for a proof.
    pub fn flight_time(&self) -> Duration {
        Duration::from_secs_f64(flight::FLIGHT * if self.slow { 20.0 } else { 1.0 })
    }
}

/// The download as the shared download menu (`menus::downloads`) takes it.
pub fn menu_download(d: &Download) -> MenuDownload {
    let state = match d.state {
        State::Downloading if d.dangerous => MenuState::Held,
        State::Downloading if d.paused => MenuState::Paused,
        State::Downloading => MenuState::Active,
        State::Finished if d.exists => MenuState::Done,
        _ => MenuState::Missing,
    };
    MenuDownload {
        id: d.id.clone(),
        name: d.filename.clone(),
        state,
        opens_when_done: d.opens_when_done,
    }
}

/// The downloads store of the app (issue #467): the engine commands, the system calls and the saved list.
pub trait Store {
    /// Runs `action` on `d` outside the fixture, after the fixture changed.
    fn act(&self, d: &Download, action: DownloadAction);
    /// Saves `downloads`, the list after a change.
    fn save(&self, downloads: &[Download]);
}

thread_local! {
    static FIXTURE: RefCell<Fixture> = RefCell::new(Fixture::new());
    static STORE: RefCell<Option<Rc<dyn Store>>> = const { RefCell::new(None) };
}

/// A copy of the fixture of this thread.
pub fn fixture() -> Fixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Set the store of this thread: from now on [`update`] hands it each action and each changed list.
pub fn set_store(store: Rc<dyn Store>) {
    STORE.with(|s| *s.borrow_mut() = Some(store));
}

/// Change the fixture of this thread, then hand the store the actions and the list if it changed.
pub fn update<T>(f: impl FnOnce(&mut Fixture) -> T) -> T {
    let (out, sent, changed) = FIXTURE.with(|fixture| {
        let mut fixture = fixture.borrow_mut();
        let before = fixture.downloads.clone();
        let out = f(&mut fixture);
        let changed = (fixture.downloads != before).then(|| fixture.downloads.clone());
        (out, std::mem::take(&mut fixture.sent), changed)
    });
    if let Some(store) = STORE.with(|s| s.borrow().clone()) {
        for (d, action) in &sent {
            store.act(d, *action);
        }
        if let Some(downloads) = changed {
            store.save(&downloads);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_keeps_active_downloads_and_other_windows() {
        let mut f = Fixture::new();
        f.clear(WINDOW);
        assert!(f.of(WINDOW).iter().all(|d| d.state == State::Downloading));
        assert_eq!(f.of("w2").len(), 1);
    }

    #[test]
    fn keep_finishes_a_blocked_download() {
        let mut f = Fixture::new();
        f.act("d-blocked", DownloadAction::Keep);
        let d = f
            .of(WINDOW)
            .into_iter()
            .find(|d| d.id == "d-blocked")
            .unwrap();
        assert_eq!((d.state, d.dangerous), (State::Finished, false));
    }

    #[test]
    fn arrival_starts_a_flight() {
        let mut f = Fixture::new();
        f.arrive();
        assert_eq!(f.of(WINDOW)[0].id, f.flying().unwrap().id);
    }
}
