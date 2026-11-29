// Ported from ardia apps/browser/src/state/media/media.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder media store of the players: tabs, sessions, mute, Picture in Picture, capture and Peek flags.
//!
//! Ardia reads `state/media/media`, `state/media/artwork`, `state/media/screenShare`, `state/tabs/pageState`,
//! `state/browser` and `state/settings`. The UI goes first in Ria, so [`media_players_fixture`] holds fixed demo tabs,
//! local artwork and fake playback, and every action changes only this store. A store slice replaces it.
//!
//! Changes from Ardia:
//! - `useTicker` re-renders a player every 500 ms. Here a ticker thread writes the elapsed and remaining time into a
//!   [`LiveText`] and the seek fill into a [`Live`] offset every [`TICK`], so the view does not rebuild while media plays.
//! - Time is an [`Instant`] and seconds, not `Date.now()` milliseconds.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::{Duration, Instant};

use rune::{Live, LiveText, Pixels};

/// How often the ticker writes the time labels (`useTicker`, `media.ts:118`).
pub const TICK: Duration = Duration::from_millis(500);
/// `SKIP_SECONDS` (`media.ts:188`).
pub const SKIP_SECONDS: f64 = 15.0;

/// `playbackState` of `NowPlaying`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    None,
    Paused,
    Playing,
}

/// The playback clock of a session: where it was at `at`, and how fast it moves from there.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub state: PlaybackState,
    pub position: f64,
    pub at: Instant,
    pub rate: f64,
    pub duration: Option<f64>,
    pub looping: bool,
}

impl Clock {
    /// `positionOf` (`media.ts:106-111`).
    pub fn position_at(&self, now: Instant) -> f64 {
        let elapsed = if self.state == PlaybackState::Playing {
            now.saturating_duration_since(self.at).as_secs_f64()
                * if self.rate == 0.0 { 1.0 } else { self.rate }
        } else {
            0.0
        };
        let position = (self.position + elapsed).max(0.0);
        match self.duration {
            Some(d) if d > 0.0 && self.looping && position >= d => position % d,
            Some(d) if d > 0.0 => position.min(d),
            _ => position,
        }
    }

    pub fn position(&self) -> f64 {
        self.position_at(Instant::now())
    }

    /// Restart the clock at `position` now, as `applyNowPlaying` does with a new `timestamp`.
    fn set(&mut self, position: f64) {
        self.position = match self.duration {
            Some(d) => position.clamp(0.0, d),
            None => position.max(0.0),
        };
        self.at = Instant::now();
    }
}

/// `formatTime` (`media.ts:127-133`).
pub fn format_time(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    let (h, m, ss) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{ss:02}")
    } else {
        format!("{m}:{ss:02}")
    }
}

/// The widest label `format_time` writes up to `seconds`: each digit is a `0`, for the room of a tabular label.
pub fn time_room(seconds: f64) -> String {
    format_time(seconds)
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect()
}

/// What the ticker writes for one session: the time labels and the seek fills.
pub struct SessionLive {
    pub clock: Mutex<Clock>,
    /// The seek position a drag shows, as a fraction of the duration (A-172).
    pub drag: Mutex<Option<f64>>,
    /// The elapsed time.
    pub elapsed: LiveText,
    /// `-` and the remaining time.
    pub left: LiveText,
    /// The offset of each seek fill, by track width: the fill is the width of its track and slides in from the left.
    fills: Mutex<Vec<(f32, Live<[f32; 2]>)>>,
}

impl SessionLive {
    fn new(clock: Clock) -> Arc<Self> {
        let live = Arc::new(SessionLive {
            clock: Mutex::new(clock),
            drag: Mutex::new(None),
            elapsed: LiveText::new(""),
            left: LiveText::new(""),
            fills: Mutex::new(Vec::new()),
        });
        live.publish();
        live
    }

    pub fn clock(&self) -> Clock {
        *self.clock.lock().unwrap()
    }

    /// The position the labels show: a drag preview, else the clock (`TimeBar`, `MiniPlayer.tsx:213`).
    pub fn shown_position(&self) -> f64 {
        let clock = self.clock();
        match (*self.drag.lock().unwrap(), clock.duration) {
            (Some(p), Some(d)) => p * d,
            _ => clock.position(),
        }
    }

    /// The fraction of the track the fill covers.
    pub fn progress(&self) -> f32 {
        let clock = self.clock();
        match (*self.drag.lock().unwrap(), clock.duration) {
            (Some(p), _) => p as f32,
            (None, Some(d)) if d > 0.0 => (clock.position() / d) as f32,
            _ => 0.0,
        }
    }

    /// The fill offset bound to a track `width` points wide.
    pub fn fill(&self, width: f32) -> Live<[f32; 2]> {
        let mut fills = self.fills.lock().unwrap();
        if let Some((_, live)) = fills.iter().find(|(w, _)| (*w - width).abs() < 0.25) {
            return live.clone();
        }
        let live = Live::new([-(1.0 - self.progress()) * width, 0.0]);
        fills.push((width, live.clone()));
        live
    }

    /// Write the labels and the fills for now.
    pub fn publish(&self) {
        let position = self.shown_position();
        self.elapsed.set(format_time(position));
        if let Some(d) = self.clock().duration {
            self.left.set(format!("-{}", format_time(d - position)));
        }
        let p = self.progress().clamp(0.0, 1.0);
        for (width, live) in self.fills.lock().unwrap().iter() {
            live.set([-(1.0 - p) * width, 0.0]);
        }
    }
}

/// The sessions the ticker thread publishes: every [`TICK`] it writes each session that plays.
static SESSIONS: LazyLock<Mutex<Vec<Weak<SessionLive>>>> = LazyLock::new(|| {
    std::thread::Builder::new()
        .name("ria-media-ticker".into())
        .spawn(|| {
            loop {
                std::thread::sleep(TICK);
                let mut sessions = SESSIONS.lock().unwrap();
                sessions.retain(|s| s.strong_count() > 0);
                for live in sessions.iter().filter_map(Weak::upgrade) {
                    if live.clock().state == PlaybackState::Playing {
                        live.publish();
                    }
                }
            }
        })
        .expect("spawn the media ticker");
    Mutex::new(Vec::new())
});

/// Local artwork of a session (`state/media/artwork`).
#[derive(Clone)]
pub enum Artwork {
    /// Artwork that loads.
    Image(Pixels),
    /// Artwork whose download fails: the player shows the favicon (`MiniPlayer.tsx:174`, `onError`).
    Broken,
}

/// `NowPlaying` with the fields the players read.
#[derive(Clone)]
pub struct Session {
    pub title: String,
    pub artist: String,
    pub artwork: Option<Artwork>,
    /// `actions` has `nexttrack` or `previoustrack` (`hasTrackControls`, `media.ts:186`).
    pub tracks: bool,
    pub controllable: bool,
    pub has_video: bool,
    /// The order of the last play (`playedAt`); `0` never played.
    pub played_at: u64,
    pub live: Arc<SessionLive>,
}

impl Session {
    pub fn clock(&self) -> Clock {
        self.live.clock()
    }

    pub fn playing(&self) -> bool {
        self.clock().state == PlaybackState::Playing
    }

    pub fn duration(&self) -> Option<f64> {
        self.clock().duration
    }
}

/// `MediaAccess` of the page state (`pageTypes.ts:45`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaAccess {
    pub camera: bool,
    pub microphone: bool,
    pub screen: bool,
}

/// A tab as the players read it.
#[derive(Clone)]
pub struct MediaTab {
    pub id: String,
    pub title: String,
    pub url: String,
    pub profile_id: String,
    pub pinned: bool,
    pub muted: bool,
    /// The tab shows in its window: active, peeked or in a split (`isTabShown`, `media.ts:212`).
    pub shown: bool,
    pub session: Option<Session>,
    /// `usePage(tabId).mediaAccess`.
    pub access: Option<MediaAccess>,
    /// `useTabShared(tabId)`: another tab shares this tab.
    pub shared: bool,
    /// The tab is in Peek: its separate mark shows beside the capture mark.
    pub peek: bool,
    pub pip: bool,
}

/// The store of the players.
pub struct Players {
    pub tabs: Vec<MediaTab>,
    /// The profile of the window.
    pub profile_id: String,
    /// `settings.playingNowAcrossProfiles`.
    pub across_profiles: bool,
    /// `settings.sidebarMediaControls`.
    pub sidebar_controls: bool,
    /// `useMedia().dismissed`.
    pub dismissed: HashSet<String>,
    /// The tab the sidebar player showed last (`sidebarPlayerTabFor`, `shown.current`).
    pub sidebar_tab: Option<String>,
    /// The tab the last "Back to Tab" press chose.
    pub selected: Option<String>,
    next_played: u64,
}

/// A demo artwork: a diagonal two-colour gradient with a disc, 56 points square.
fn demo_art(a: [u8; 3], b: [u8; 3]) -> Pixels {
    const N: i32 = 112;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let t = (x + y) as f32 / (2 * N - 2) as f32;
            let d = (((x - N / 2).pow(2) + (y - N / 2).pow(2)) as f32).sqrt();
            let disc = if d < N as f32 * 0.22 { 0.75 } else { 1.0 };
            for i in 0..3 {
                rgba.push(((a[i] as f32 * (1.0 - t) + b[i] as f32 * t) * disc) as u8);
            }
            rgba.push(255);
        }
    }
    let px = Pixels::new();
    px.set(N as u32, N as u32, rgba);
    px
}

#[allow(clippy::too_many_arguments)]
fn session(
    title: &str,
    artist: &str,
    artwork: Option<Artwork>,
    state: PlaybackState,
    position: f64,
    duration: Option<f64>,
    tracks: bool,
    has_video: bool,
    played_at: u64,
) -> Session {
    let live = SessionLive::new(Clock {
        state,
        position,
        at: Instant::now(),
        rate: 1.0,
        duration,
        looping: false,
    });
    SESSIONS.lock().unwrap().push(Arc::downgrade(&live));
    Session {
        title: title.into(),
        artist: artist.into(),
        artwork,
        tracks,
        controllable: true,
        has_video,
        played_at,
        live,
    }
}

fn tab(id: &str, title: &str, url: &str) -> MediaTab {
    MediaTab {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        profile_id: "personal".into(),
        pinned: false,
        muted: false,
        shown: false,
        session: None,
        access: None,
        shared: false,
        peek: false,
        pip: false,
    }
}

/// The demo tabs: eligible and ineligible sessions, long text, artwork that loads and that fails, a known and an
/// unknown duration, mute, Picture in Picture, capture and Peek.
pub fn media_players_fixture() -> Players {
    use PlaybackState::{Paused, Playing};
    let tabs = vec![
        MediaTab {
            pinned: true,
            session: Some(session(
                "Midnight Drive Through the Neon City (Extended Late Night Mix)",
                "The Long Distance Radio Orchestra and Friends",
                Some(Artwork::Image(demo_art(
                    [0xE0, 0x5A, 0x8C],
                    [0x3A, 0x2C, 0x9E],
                ))),
                Playing,
                47.0,
                Some(222.0),
                true,
                false,
                3,
            )),
            ..tab("music", "Music", "https://music.example.com/album/42")
        },
        MediaTab {
            pinned: true,
            muted: true,
            pip: false,
            session: Some(session(
                "Building a Browser in Rust",
                "",
                Some(Artwork::Broken),
                Paused,
                1250.0,
                Some(3730.0),
                false,
                true,
                2,
            )),
            ..tab(
                "video",
                "Building a Browser in Rust - Talks",
                "https://video.example.org/watch?v=ria",
            )
        },
        MediaTab {
            access: Some(MediaAccess {
                screen: true,
                ..Default::default()
            }),
            session: Some(session(
                "Launch Stream",
                "",
                None,
                Playing,
                0.0,
                None,
                false,
                true,
                1,
            )),
            ..tab(
                "live",
                "Launch Stream (LIVE)",
                "https://live.example.net/launch",
            )
        },
        MediaTab {
            access: Some(MediaAccess {
                camera: true,
                microphone: true,
                screen: false,
            }),
            peek: true,
            ..tab("call", "Team Call", "https://meet.example.com/standup")
        },
        MediaTab {
            shared: true,
            ..tab("doc", "Design Notes", "https://docs.example.com/notes")
        },
        MediaTab {
            profile_id: "work".into(),
            session: Some(session(
                "Focus Beats",
                "Work Radio",
                None,
                Playing,
                12.0,
                Some(1800.0),
                true,
                false,
                4,
            )),
            ..tab("work", "Work Radio", "https://radio.example.com/focus")
        },
    ];
    Players {
        tabs,
        profile_id: "personal".into(),
        across_profiles: false,
        sidebar_controls: true,
        dismissed: HashSet::new(),
        sidebar_tab: None,
        selected: None,
        next_played: 5,
    }
}

thread_local! {
    static PLAYERS: RefCell<Option<Players>> = const { RefCell::new(None) };
}

/// Read the store; the first read builds the fixture.
pub fn read<R>(f: impl FnOnce(&Players) -> R) -> R {
    PLAYERS.with_borrow_mut(|p| f(p.get_or_insert_with(media_players_fixture)))
}

/// Change the store.
pub fn write<R>(f: impl FnOnce(&mut Players) -> R) -> R {
    PLAYERS.with_borrow_mut(|p| f(p.get_or_insert_with(media_players_fixture)))
}

/// `transportIcons` (`media.ts:207-210`): the back and ahead icons and their tooltips.
pub struct TransportIcons {
    pub back: &'static str,
    pub ahead: &'static str,
    pub back_tip: &'static str,
    pub ahead_tip: &'static str,
}

pub fn transport_icons(tracks: bool) -> TransportIcons {
    if tracks {
        TransportIcons {
            back: "backward.end.fill",
            ahead: "forward.end.fill",
            back_tip: "Play Previous Track",
            ahead_tip: "Play Next Track",
        }
    } else {
        TransportIcons {
            back: "gobackward.15",
            ahead: "goforward.15",
            back_tip: "Skip back 15 seconds",
            ahead_tip: "Skip ahead 15 seconds",
        }
    }
}

/// `muteTitle` (`state/tabs/mute.ts`).
pub fn mute_title(muted: bool) -> &'static str {
    if muted { "Unmute Site" } else { "Mute Site" }
}

/// `hostOf` (`@ardia/core`): the host of `url` without `www.`.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

impl Players {
    pub fn tab(&self, id: &str) -> Option<&MediaTab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    fn tab_mut(&mut self, id: &str) -> Option<&mut MediaTab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// `useShowsMiniPlayer` (`HoverPlayer.tsx:11-17`): a pinned tab whose session can be controlled, is not `none`
    /// and has a title or artwork.
    pub fn shows_mini_player(&self, id: &str) -> bool {
        self.tab(id).is_some_and(|t| {
            t.pinned
                && t.session.as_ref().is_some_and(|s| {
                    s.controllable
                        && s.clock().state != PlaybackState::None
                        && (!s.title.is_empty() || s.artwork.is_some())
                })
        })
    }

    /// `hasPlayer` (`media.ts:220-223`).
    fn has_player(&self, t: &MediaTab) -> bool {
        t.session.as_ref().is_some_and(|s| {
            s.controllable
                && !self.dismissed.contains(&t.id)
                && s.played_at > 0
                && s.clock().state != PlaybackState::None
        })
    }

    /// The candidates of the sidebar player (`useHiddenPlayerTabs`, `sidebarPlayerCandidates`): sessions of tabs that do
    /// not show, from this profile unless the cross-profile setting is on.
    fn candidates(&self) -> Vec<&MediaTab> {
        self.tabs
            .iter()
            .filter(|t| self.sidebar_controls && !t.shown)
            .filter(|t| self.across_profiles || t.profile_id == self.profile_id)
            .filter(|t| self.has_player(t))
            .collect()
    }

    /// `playerTabFor` (`media.ts:249-266`): keep the current tab while it is eligible, else the one that plays and
    /// played last.
    pub fn sidebar_player_tab(&mut self) -> Option<String> {
        let candidates = self.candidates();
        let id = match &self.sidebar_tab {
            Some(current) if candidates.iter().any(|t| &t.id == current) => Some(current.clone()),
            _ => candidates
                .iter()
                .max_by_key(|t| {
                    let s = t.session.as_ref().unwrap();
                    (s.playing(), s.played_at)
                })
                .map(|t| t.id.clone()),
        };
        self.sidebar_tab = id.clone();
        id
    }

    /// `mediaCommand(tabId, "toggle")`.
    pub fn toggle(&mut self, id: &str) {
        let order = self.next_played;
        let Some(s) = self.tab_mut(id).and_then(|t| t.session.as_mut()) else {
            return;
        };
        let mut clock = s.live.clock.lock().unwrap();
        let position = clock.position();
        clock.state = if clock.state == PlaybackState::Playing {
            PlaybackState::Paused
        } else {
            PlaybackState::Playing
        };
        clock.set(position);
        if clock.state == PlaybackState::Playing {
            s.played_at = order;
        }
        drop(clock);
        s.live.publish();
        self.next_played += 1;
    }

    /// `skipOrTrack` (`media.ts:202-205`): a track change starts the track again; a skip moves 15 seconds.
    pub fn skip_or_track(&mut self, id: &str, ahead: bool) {
        let Some(s) = self.tab(id).and_then(|t| t.session.as_ref()) else {
            return;
        };
        let mut clock = s.live.clock.lock().unwrap();
        let position = clock.position();
        let to = if s.tracks {
            0.0
        } else if ahead {
            position + SKIP_SECONDS
        } else {
            position - SKIP_SECONDS
        };
        clock.set(to);
        drop(clock);
        s.live.publish();
    }

    /// `seekTo` (`media.ts:197-200`).
    pub fn seek_to(&mut self, id: &str, seconds: f64) {
        let Some(s) = self.tab(id).and_then(|t| t.session.as_ref()) else {
            return;
        };
        s.live.clock.lock().unwrap().set(seconds);
        s.live.publish();
    }

    /// `toggleMute(tabId)`.
    pub fn toggle_mute(&mut self, id: &str) {
        if let Some(t) = self.tab_mut(id) {
            t.muted = !t.muted;
        }
    }

    /// `usePictureInPicture` (`media.ts:319`): toggle the tab's Picture in Picture.
    pub fn toggle_pip(&mut self, id: &str) {
        if let Some(t) = self.tab_mut(id) {
            t.pip = !t.pip;
        }
    }

    /// `dismissPlayer(tabId)`.
    pub fn dismiss(&mut self, id: &str) {
        self.dismissed.insert(id.to_owned());
    }

    /// `switchToTab` and `clickTab`: the tab shows, so the sidebar player leaves it.
    pub fn back_to_tab(&mut self, id: &str) {
        for t in &mut self.tabs {
            t.shown = t.id == id;
        }
        self.selected = Some(id.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_labels_and_positions_follow_ardia() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(65.9), "1:05");
        assert_eq!(format_time(3730.0), "1:02:10");
        assert_eq!(time_room(3730.0), "0:00:00");
        let at = Instant::now();
        let clock = Clock {
            state: PlaybackState::Playing,
            position: 200.0,
            at,
            rate: 1.0,
            duration: Some(210.0),
            looping: false,
        };
        assert_eq!(
            clock.position_at(at + Duration::from_secs(30)),
            210.0,
            "a position stops at the duration"
        );
        let looping = Clock {
            looping: true,
            ..clock
        };
        assert_eq!(
            looping.position_at(at + Duration::from_secs(30)),
            20.0,
            "a loop wraps"
        );
        let paused = Clock {
            state: PlaybackState::Paused,
            ..clock
        };
        assert_eq!(paused.position_at(at + Duration::from_secs(30)), 200.0);
        assert_eq!(host_of("https://www.example.com/a?b"), "example.com");
    }

    #[test]
    fn mini_player_and_sidebar_player_pick_eligible_tabs() {
        let mut p = media_players_fixture();
        assert!(p.shows_mini_player("music"));
        assert!(
            !p.shows_mini_player("live"),
            "an unpinned tab has no mini player"
        );
        assert!(
            !p.shows_mini_player("call"),
            "a tab without a session has no mini player"
        );
        assert_eq!(
            p.sidebar_player_tab().as_deref(),
            Some("music"),
            "the playing tab that played last wins"
        );
        p.across_profiles = true;
        assert_eq!(
            p.sidebar_player_tab().as_deref(),
            Some("music"),
            "the shown player stays while eligible"
        );
        p.back_to_tab("music");
        assert_eq!(
            p.sidebar_player_tab().as_deref(),
            Some("work"),
            "a shown tab leaves the player"
        );
        p.across_profiles = false;
        p.dismiss("live");
        assert_eq!(
            p.sidebar_player_tab().as_deref(),
            Some("video"),
            "no dismissed or other-profile tab"
        );
    }

    #[test]
    fn actions_change_the_clock() {
        let mut p = media_players_fixture();
        p.skip_or_track("video", true);
        let at = p
            .tab("video")
            .unwrap()
            .session
            .as_ref()
            .unwrap()
            .clock()
            .position;
        assert_eq!(at, 1265.0);
        p.seek_to("video", 99_999.0);
        assert_eq!(
            p.tab("video")
                .unwrap()
                .session
                .as_ref()
                .unwrap()
                .clock()
                .position,
            3730.0,
            "a seek clamps to the track"
        );
        p.toggle("video");
        assert!(p.tab("video").unwrap().session.as_ref().unwrap().playing());
        p.skip_or_track("music", false);
        assert_eq!(
            p.tab("music")
                .unwrap()
                .session
                .as_ref()
                .unwrap()
                .clock()
                .position,
            0.0,
            "a track change restarts"
        );
    }
}
