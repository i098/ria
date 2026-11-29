// Ported from ardia apps/browser/src/state/media/screenShare.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder media store of the share and Cast surfaces: [`media_share_fixture`] holds what
//! `state/media/screenShare`, `state/media/cast`, `state/media/media`, `state/tabs/tabPictures` and
//! `state/tabs/pageState` give the screens in Ardia.
//!
//! Changes from Ardia:
//! - Nothing captures a screen or scans the network. Each action changes this store and records a note of what the
//!   real store would do (`notes`), so a screen sees the result of its action at once.
//! - Pictures, thumbnails and app icons are small generated [`Pixels`], in place of base64 JPEG and PNG data.
//! - The scene of `RIA_SHARE_SCENE` (see [`Scene`]) chooses the state at launch, for the proof screenshots.

use rune::Pixels;

/// The kind of a share source (`SourceKind`, SharePicker.tsx:36).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Tab,
    Screen,
    Window,
}

impl SourceKind {
    /// The index of the kind in a per-kind array.
    pub fn index(self) -> usize {
        match self {
            SourceKind::Tab => 0,
            SourceKind::Screen => 1,
            SourceKind::Window => 2,
        }
    }
}

/// `DisplayMediaAudio.window` (`platform/media.ts`): whose audio a window share can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAudio {
    Application,
    System,
}

/// `DisplayMediaAudio` (`platform/media.ts`): the audio each source kind can share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayAudio {
    pub tab: bool,
    pub screen: bool,
    pub window: Option<WindowAudio>,
}

/// `DisplayMediaSource` (`platform/media.ts`): a window or a display of this Mac.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplaySource {
    pub id: String,
    pub kind: SourceKind,
    pub name: String,
    pub app: String,
    pub pid: Option<u32>,
}

/// `DisplayMediaRequest` (`platform/media.ts`): a page asks to share a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayRequest {
    pub id: u32,
    pub origin: String,
    pub frame_origin: Option<String>,
    pub audio: Option<DisplayAudio>,
    pub sources: Vec<DisplaySource>,
}

/// A tab that can be shared (the fields of `Tab` that `shareableTabs` reads).
#[derive(Clone, Debug, PartialEq)]
pub struct ShareTab {
    pub id: String,
    pub title: String,
    pub url: String,
    pub last_active_at: u64,
}

/// `TabShare` (`state/media/media.ts`): a capturer tab shares `captured_tab_id` with `origin`.
#[derive(Clone, Debug, PartialEq)]
pub struct TabShare {
    pub captured_tab_id: String,
    pub origin: String,
    pub dismissed: Vec<String>,
}

/// `CastSink.state` (`ardiacore/src/media.ts:25`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinkState {
    Available,
    Connecting,
    Connected,
    Disconnecting,
    Unavailable,
}

/// `CastMode` (`ardiacore/src/media.ts:19`): the bits of `CastSink::modes`.
pub mod cast_mode {
    pub const PRESENTATION: u8 = 1;
    pub const TAB: u8 = 2;
    pub const SCREEN: u8 = 4;
    pub const REMOTE_PLAYBACK: u8 = 8;
}

/// `preferredCastMode` (`state/media/cast.ts:11-14`): the first mode of `modes` in the order of preference, or 0.
pub fn preferred_cast_mode(modes: u8) -> u8 {
    use cast_mode::*;
    [PRESENTATION, TAB, SCREEN, REMOTE_PLAYBACK]
        .into_iter()
        .find(|mode| modes & mode != 0)
        .unwrap_or(0)
}

/// `CastSink` (`ardiacore/src/media.ts:21-30`).
#[derive(Clone, Debug, PartialEq)]
pub struct CastSink {
    pub id: String,
    pub name: String,
    pub status: String,
    pub state: SinkState,
    pub icon: u8,
    pub modes: u8,
    pub route_id: String,
    pub issue: String,
}

/// `CastDialog` (`ardiacore/src/media.ts:32-40`).
#[derive(Clone, Debug, PartialEq)]
pub struct CastDialog {
    pub id: u32,
    pub header: String,
    pub permission_rejected: bool,
    pub sinks: Vec<CastSink>,
}

/// The launch state of the fixture, from `RIA_SHARE_SCENE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// The page asks to share; the picker shows Tabs. The default.
    Tabs,
    /// The picker on Windows.
    Windows,
    /// The picker on Entire Screen.
    Screen,
    /// Screen Recording is off: the picker on Windows shows the System Settings notice.
    Denied,
    /// The Cast picker with its sinks.
    Cast,
    /// The Cast picker before it finds a sink.
    CastScanning,
    /// The Cast picker without Local Network access.
    CastDenied,
    /// The Cast picker while a sink casts this tab.
    CastActive,
    /// The Share Bar while this tab is shared.
    Bar,
    /// The Share Bar while this tab shares another tab.
    BarOther,
}

impl Scene {
    /// The scene a value of `RIA_SHARE_SCENE` names; an unknown or empty value is [`Scene::Tabs`].
    pub fn parse(value: &str) -> Scene {
        match value.trim() {
            "windows" => Scene::Windows,
            "screen" => Scene::Screen,
            "denied" => Scene::Denied,
            "cast" => Scene::Cast,
            "cast-scanning" => Scene::CastScanning,
            "cast-denied" => Scene::CastDenied,
            "cast-active" => Scene::CastActive,
            "bar" => Scene::Bar,
            "bar-other" => Scene::BarOther,
            _ => Scene::Tabs,
        }
    }
}

/// The placeholder media store.
pub struct MediaShareFixture {
    /// The visible tab: the page that asks to share and the tab the bars and the Cast picker belong to.
    pub tab_id: String,
    pub tabs: Vec<ShareTab>,
    pub display_request: Option<DisplayRequest>,
    /// What `getDisplayMediaSources` returns now.
    pub system_sources: Vec<DisplaySource>,
    /// `screenRecordingAllowed`.
    pub screen_recording: bool,
    /// `runningAppIcon` by process id.
    pub app_icons: Vec<(u32, Pixels)>,
    /// `getDisplayMediaThumbnails` by source id.
    pub thumbnails: Vec<(String, Pixels)>,
    /// `lastPicture` by tab id.
    pub pictures: Vec<(String, Pixels)>,
    /// `tabShares` by capturer tab id.
    pub tab_shares: Vec<(String, TabShare)>,
    pub cast_dialog: Option<CastDialog>,
    /// What the real store would have done, newest last.
    pub notes: Vec<String>,
    next_id: u32,
}

const MEET: &str = "tab-meet";
const DOCS: &str = "tab-docs";
const ORIGIN: &str = "https://meet.example.com";

/// A `w` by `h` picture that blends from `from` at the top left to `to` at the bottom right.
fn picture(w: u32, h: u32, from: [u8; 3], to: [u8; 3]) -> Pixels {
    let px = Pixels::new();
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let t = (x + y) as f32 / (w + h - 2).max(1) as f32;
            for c in 0..3 {
                rgba.push((from[c] as f32 + (to[c] as f32 - from[c] as f32) * t) as u8);
            }
            rgba.push(255);
        }
    }
    px.set(w, h, rgba);
    px
}

fn tab(id: &str, title: &str, url: &str, last_active_at: u64) -> ShareTab {
    ShareTab {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        last_active_at,
    }
}

fn source(id: &str, kind: SourceKind, name: &str, app: &str, pid: Option<u32>) -> DisplaySource {
    DisplaySource {
        id: id.into(),
        kind,
        name: name.into(),
        app: app.into(),
        pid,
    }
}

fn sink(id: &str, name: &str, state: SinkState, icon: u8, modes: u8) -> CastSink {
    CastSink {
        id: id.into(),
        name: name.into(),
        status: String::new(),
        state,
        icon,
        modes,
        route_id: String::new(),
        issue: String::new(),
    }
}

/// The placeholder store in `scene`: a meeting page that asks to share, three other tabs, two windows (one with no
/// name), two displays (one with a generic name), and four Cast sinks.
pub fn media_share_fixture(scene: Scene) -> MediaShareFixture {
    let system_sources = vec![
        source(
            "window:41",
            SourceKind::Window,
            "Quarterly plan.key",
            "Keynote",
            Some(410),
        ),
        source("window:42", SourceKind::Window, "", "Terminal", Some(420)),
        source("screen:1", SourceKind::Screen, "Screen 1", "", None),
        source("screen:2", SourceKind::Screen, "LG UltraFine", "", None),
    ];
    let mut fixture = MediaShareFixture {
        tab_id: MEET.into(),
        tabs: vec![
            tab(
                MEET,
                "Weekly sync",
                "https://meet.example.com/abc-defg-hij",
                400,
            ),
            tab(DOCS, "Launch notes", "https://docs.example.com/launch", 300),
            tab("tab-news", "", "https://news.example.com/", 350),
            tab("tab-mail", "Inbox (3)", "https://mail.example.com/", 100),
        ],
        display_request: None,
        system_sources,
        screen_recording: scene != Scene::Denied,
        app_icons: vec![(410, picture(20, 20, [0x2F, 0x7B, 0xF6], [0x7A, 0x3C, 0xF0]))],
        thumbnails: vec![
            (
                "window:41".into(),
                picture(32, 20, [0xF2, 0xF2, 0xF7], [0x9E, 0xC5, 0xFE]),
            ),
            (
                "screen:2".into(),
                picture(32, 20, [0x1C, 0x3A, 0x5E], [0x6A, 0x8C, 0xAF]),
            ),
        ],
        pictures: vec![(
            DOCS.into(),
            picture(32, 20, [0xFF, 0xFF, 0xFF], [0xE4, 0xE9, 0xF2]),
        )],
        tab_shares: Vec::new(),
        cast_dialog: None,
        notes: Vec::new(),
        next_id: 1,
    };
    match scene {
        Scene::Tabs | Scene::Windows | Scene::Screen | Scene::Denied => {
            fixture.request_display_media()
        }
        Scene::Cast | Scene::CastScanning | Scene::CastDenied | Scene::CastActive => {
            fixture.show_cast_dialog();
            let dialog = fixture.cast_dialog.as_mut().expect("just shown");
            match scene {
                Scene::CastScanning => dialog.sinks.retain(|s| s.state == SinkState::Unavailable),
                Scene::CastDenied => dialog.permission_rejected = true,
                Scene::CastActive => {
                    let living = &mut dialog.sinks[0];
                    living.state = SinkState::Connected;
                    living.route_id = "route:living-room".into();
                    living.status = "Casting Weekly sync".into();
                }
                _ => {}
            }
        }
        Scene::Bar => fixture.note_tab_share(MEET, MEET),
        Scene::BarOther => fixture.note_tab_share(MEET, DOCS),
    }
    fixture
}

impl MediaShareFixture {
    fn next_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn note(&mut self, line: impl Into<String>) {
        self.notes.push(line.into());
    }

    /// `requestDisplayMedia` (screenShare.ts:113-117): the sample page asks to share its screen. A pending request
    /// is answered with nothing first.
    pub fn request_display_media(&mut self) {
        if self.display_request.take().is_some() {
            self.note("Cancelled the earlier share request");
        }
        let id = self.next_id();
        self.display_request = Some(DisplayRequest {
            id,
            origin: ORIGIN.into(),
            frame_origin: None,
            audio: Some(DisplayAudio {
                tab: true,
                screen: false,
                window: Some(WindowAudio::Application),
            }),
            sources: self.system_sources.clone(),
        });
    }

    /// `shareableTabs` (screenShare.ts:100-111): the web tabs of the profile, the visible tab last.
    pub fn shareable_tabs(&self) -> Vec<ShareTab> {
        let mut tabs: Vec<ShareTab> = self
            .tabs
            .iter()
            .filter(|t| {
                t.url.starts_with("https:")
                    || t.url.starts_with("http:")
                    || t.url.starts_with("file:")
            })
            .cloned()
            .collect();
        tabs.sort_by(|a, b| {
            (a.id == self.tab_id)
                .cmp(&(b.id == self.tab_id))
                .then(b.last_active_at.cmp(&a.last_active_at))
        });
        tabs
    }

    /// `getDisplayMediaSources`.
    pub fn display_media_sources(&self) -> Vec<DisplaySource> {
        self.system_sources.clone()
    }

    /// `getDisplayMediaThumbnails`: the thumbnails found for `ids`.
    pub fn display_media_thumbnails(&self, ids: &[String]) -> Vec<(String, Pixels)> {
        self.thumbnails
            .iter()
            .filter(|(id, _)| ids.contains(id))
            .cloned()
            .collect()
    }

    /// `runningAppIcon`.
    pub fn running_app_icon(&self, pid: u32) -> Option<Pixels> {
        self.app_icons
            .iter()
            .find(|(p, _)| *p == pid)
            .map(|(_, px)| px.clone())
    }

    /// `lastPicture`.
    pub fn last_picture(&self, tab_id: &str) -> Option<Pixels> {
        self.pictures
            .iter()
            .find(|(id, _)| id == tab_id)
            .map(|(_, px)| px.clone())
    }

    /// `askForScreenRecording` (screenShare.ts:126-129).
    pub fn ask_for_screen_recording(&mut self) {
        self.note("Opened System Settings › Privacy & Security › Screen Recording");
    }

    /// `answerDisplayMedia` (screenShare.ts:133-144): answer the request with a source, or with nothing.
    pub fn answer_display_media(&mut self, source_id: Option<&str>, audio: bool) {
        if self.display_request.take().is_none() {
            return;
        }
        match source_id {
            Some(id) => self.note(format!(
                "Shared {id}{}",
                if audio { " with audio" } else { "" }
            )),
            None => self.note("Cancelled the share request"),
        }
    }

    /// `shareTab` (screenShare.ts:146-154): share `shared_tab_id` with the asking page.
    pub fn share_tab(&mut self, shared_tab_id: &str, audio: bool) {
        if self.display_request.is_none() {
            return;
        }
        let capturer = self.tab_id.clone();
        self.note_tab_share(&capturer, shared_tab_id);
        self.answer_display_media(Some(&format!("tab:{shared_tab_id}")), audio);
    }

    /// `noteTabShare` (screenShare.ts:47-49).
    fn note_tab_share(&mut self, capturer: &str, captured: &str) {
        self.tab_shares.retain(|(id, _)| id != capturer);
        self.tab_shares.push((
            capturer.into(),
            TabShare {
                captured_tab_id: captured.into(),
                origin: ORIGIN.into(),
                dismissed: Vec::new(),
            },
        ));
    }

    /// `useShareFor` (screenShare.ts:17-33): the share whose bar shows on `tab_id`.
    pub fn share_for(&self, tab_id: &str) -> Option<(String, TabShare)> {
        let web = self.tabs.iter().any(|t| {
            t.id == tab_id
                && (t.url.starts_with("https:")
                    || t.url.starts_with("http:")
                    || t.url.starts_with("file:"))
        });
        if !web {
            return None;
        }
        self.tab_shares
            .iter()
            .find(|(_, share)| !share.dismissed.iter().any(|id| id == tab_id))
            .cloned()
    }

    /// `shareInstead` (screenShare.ts:79-87).
    pub fn share_instead(&mut self, capturer: &str, tab_id: &str) {
        if let Some((_, share)) = self.tab_shares.iter_mut().find(|(id, _)| id == capturer) {
            share.captured_tab_id = tab_id.into();
            share.dismissed.clear();
            self.note(format!(
                "Changed the capture source of {capturer} to {tab_id}"
            ));
        }
    }

    /// `stopSharing` (screenShare.ts:91): the capture ends and its share goes.
    pub fn stop_sharing(&mut self, capturer: &str) {
        self.tab_shares.retain(|(id, _)| id != capturer);
        self.note(format!("Stopped the capture of {capturer}"));
    }

    /// `dismissShareBar` (screenShare.ts:93-98).
    pub fn dismiss_share_bar(&mut self, capturer: &str, tab_id: &str) {
        if let Some((_, share)) = self.tab_shares.iter_mut().find(|(id, _)| id == capturer) {
            share.dismissed.push(tab_id.into());
        }
    }

    /// `showCastDialog`: the Cast command opens the dialog of the visible tab.
    pub fn show_cast_dialog(&mut self) {
        use cast_mode::*;
        let id = self.next_id();
        let mut kitchen = sink(
            "kitchen",
            "Kitchen speaker",
            SinkState::Connecting,
            2,
            REMOTE_PLAYBACK,
        );
        kitchen.status = "Connecting…".into();
        let mut office = sink(
            "office",
            "Office display",
            SinkState::Available,
            6,
            TAB | SCREEN,
        );
        office.issue = "Needs an update".into();
        self.cast_dialog = Some(CastDialog {
            id,
            header: String::new(),
            permission_rejected: false,
            sinks: vec![
                sink(
                    "living-room",
                    "Living Room TV",
                    SinkState::Available,
                    0,
                    PRESENTATION | TAB | SCREEN,
                ),
                kitchen,
                office,
                sink("bedroom", "Bedroom", SinkState::Unavailable, 7, TAB),
            ],
        });
    }

    /// `closeCastPicker`.
    pub fn close_cast_picker(&mut self) {
        self.cast_dialog = None;
    }

    /// `startCasting`: the placeholder connects at once.
    pub fn start_casting(&mut self, sink_id: &str, mode: u8) {
        let Some(sink) = self
            .cast_dialog
            .as_mut()
            .and_then(|d| d.sinks.iter_mut().find(|s| s.id == sink_id))
        else {
            return;
        };
        sink.state = SinkState::Connected;
        sink.route_id = format!("route:{sink_id}");
        sink.status = if mode == cast_mode::SCREEN {
            "Casting screen"
        } else {
            "Casting tab"
        }
        .into();
        let line = format!("Started casting to {} in mode {mode}", sink.name);
        self.note(line);
    }

    /// `stopCasting`.
    pub fn stop_casting(&mut self, route_id: &str) {
        let Some(sink) = self
            .cast_dialog
            .as_mut()
            .and_then(|d| d.sinks.iter_mut().find(|s| s.route_id == route_id))
        else {
            return;
        };
        sink.state = SinkState::Available;
        sink.route_id.clear();
        sink.status.clear();
        let line = format!("Stopped casting to {}", sink.name);
        self.note(line);
    }

    /// `openExternalURL` of the Local Network settings (CastPicker.tsx:41).
    pub fn open_local_network_settings(&mut self) {
        self.note(
            "Opened x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preferred_cast_mode_follows_the_ardia_order() {
        use cast_mode::*;
        assert_eq!(preferred_cast_mode(SCREEN | TAB), TAB);
        assert_eq!(
            preferred_cast_mode(REMOTE_PLAYBACK | PRESENTATION),
            PRESENTATION
        );
        assert_eq!(preferred_cast_mode(0), 0);
    }

    #[test]
    fn a_dismissed_bar_stays_hidden_until_the_source_changes() {
        let mut f = media_share_fixture(Scene::BarOther);
        assert_eq!(f.share_for(MEET).unwrap().1.captured_tab_id, DOCS);
        f.dismiss_share_bar(MEET, MEET);
        assert!(f.share_for(MEET).is_none());
        f.share_instead(MEET, MEET);
        assert_eq!(f.share_for(MEET).unwrap().1.captured_tab_id, MEET);
    }

    #[test]
    fn sharing_a_tab_answers_the_request_and_shows_the_bar() {
        let mut f = media_share_fixture(Scene::Tabs);
        f.share_tab(DOCS, true);
        assert!(f.display_request.is_none());
        assert_eq!(f.share_for(MEET).unwrap().1.captured_tab_id, DOCS);
    }
}
