// Ported from ardia apps/browser/src/state/report/ at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placeholder for the report store (`state/report`, `state/telemetry`): the draft, the recording, the trace, the
//! attachments and the upload of the Report a Problem sheet.
//!
//! The UI goes first in Ria, so [`ReportSource`] holds synthetic data and [`ReportAction`] changes it. It captures
//! no screen, reads no log, shares no diagnostic data and sends nothing:
//! - Record the problem attaches a sample clip at once; Ardia hides the sheet while it records the window.
//! - The first Send fails as an offline upload does, and Try Again shows the sent view with a made-up reference.
//! - [`ReportAction::Upload`] sets any upload phase, so the busy phases can show without a network.
//!
//! Changes from Ardia:
//! - The text fields keep their text as `TextEdit`s, which the fields bind to. A title over 67 characters is not cut
//!   while typing (`clampTitle`); the hint asks to shorten it.
//! - Counts are in code points, not graphemes.

use std::path::PathBuf;

use ria_state::kernel::Number;
use ria_state::report::{
    AttachmentKey, Recording, ReportDraft, ReportDraftAttach, ReportDraftKind, SentReport,
    SentReportAvatar, State, StateLocal, Trace, UploadState,
};
use rune::{Player, TextEdit};

/// `TITLE_MAX`, `DESCRIPTION_MAX`, `CONTACT_MAX`, `PAGE_ADDRESS_MAX`, `WATCH_DAYS` and `TRACE_MAX_SECONDS`
/// (form.ts:10-19).
pub const TITLE_MAX: usize = 67;
pub const DESCRIPTION_MAX: usize = 4000;
pub const CONTACT_MAX: usize = 200;
pub const PAGE_ADDRESS_MAX: usize = 2048;
pub const WATCH_DAYS: u32 = 14;
pub const TRACE_MAX_SECONDS: u32 = 30;

/// `REPORT_KINDS` (form.ts:1-6).
pub const REPORT_KINDS: [(ReportDraftKind, &str, &str); 4] = [
    (ReportDraftKind::Bug, "bug", "Bug"),
    (ReportDraftKind::Slow, "slow", "Slow"),
    (ReportDraftKind::Idea, "idea", "Idea"),
    (ReportDraftKind::Other, "other", "Other"),
];

/// The value of `kind` in [`REPORT_KINDS`].
pub fn kind_value(kind: ReportDraftKind) -> &'static str {
    REPORT_KINDS
        .iter()
        .find(|(k, ..)| *k == kind)
        .map_or("other", |(_, value, _)| value)
}

/// The sample clip that stands for a recording: 10 s of synthetic test frames, no screen content.
// shortcut: the 355 KB clip of `rust/proofs/abc-host` is linked into the crate; drop it when the recorder lands.
const SAMPLE_CLIP: &[u8] = include_bytes!("../../../../proofs/abc-host/src/fixture.mp4");
const SAMPLE_SECONDS: f64 = 10.0;

/// A field that shows a hint (`DraftField`, form.ts:150).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftField {
    Title,
    Description,
    Contact,
}

/// `DraftProblem` (form.ts:125).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftProblem {
    Title,
    Description,
    TitleTooLong,
    DescriptionTooLong,
    ContactTooLong,
}

impl DraftProblem {
    fn field(self) -> DraftField {
        match self {
            DraftProblem::Title | DraftProblem::TitleTooLong => DraftField::Title,
            DraftProblem::Description | DraftProblem::DescriptionTooLong => DraftField::Description,
            DraftProblem::ContactTooLong => DraftField::Contact,
        }
    }

    /// `PROBLEM_HINT` (form.ts:160-166).
    pub fn hint(self) -> &'static str {
        match self {
            DraftProblem::Title => "Add a title to send",
            DraftProblem::TitleTooLong => "Shorten the title to 67 characters",
            DraftProblem::Description => "Say what happened to send",
            DraftProblem::DescriptionTooLong => "Shorten this to 4,000 characters",
            DraftProblem::ContactTooLong => "Shorten this to 200 characters",
        }
    }
}

/// `TitleCounter` (form.ts:117-122).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleCounter {
    pub count: usize,
    pub max: usize,
    pub full: bool,
}

/// `titleCounter` (form.ts:119).
pub fn title_counter(title: &str) -> TitleCounter {
    let count = title.chars().count();
    TitleCounter {
        count,
        max: TITLE_MAX,
        full: count >= TITLE_MAX,
    }
}

fn fits(text: &str, max: usize) -> bool {
    text.chars().count() <= max
}

/// One row of the attachment checklist (AttachedRow.tsx:12-17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachedItem {
    pub key: AttachmentKey,
    pub title: &'static str,
    pub detail: String,
    pub on: bool,
    pub disabled: bool,
}

/// A file sent with the report (`ReportFile`, form.ts:170).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportFile {
    pub name: &'static str,
    pub bytes: u64,
    pub kind: &'static str,
}

/// What changes the fixture (the actions of `state/report/actions.ts`).
#[derive(Clone, Debug, PartialEq)]
pub enum ReportAction {
    SetKind(ReportDraftKind),
    SetWatch(bool),
    SetTrace(bool),
    SetIncludePages(bool),
    SetAttach(AttachmentKey, bool),
    SetAttachedOpen(bool),
    SetPreview(bool),
    /// `useState(watching)` of `RecordSection`: plays or hides the clip.
    Watch(bool),
    StartRecording,
    DiscardRecording,
    Send,
    /// `closeReport`: hides the sheet and keeps the draft, unless the report was sent.
    Close,
    /// `finishReport`: closes the sent view and starts a new draft.
    Finish,
    /// `viewIssue`: opens the sent report's issue in a new tab.
    ViewIssue,
    /// Fixture only: set the phase of the recording, the trace or the upload.
    Recording(Recording),
    Trace(Trace),
    Upload(UploadState),
}

/// The synthetic report store of one browser window.
#[derive(Clone)]
pub struct ReportSource {
    pub store: State,
    pub title: TextEdit,
    pub description: TextEdit,
    pub contact: TextEdit,
    /// `canRecord()`: the screen recorder is available.
    pub can_record: bool,
    /// The window the report is for is a private window.
    pub private_window: bool,
    /// `useTelemetry().sharing`: diagnostic sharing is on.
    pub sharing: bool,
    /// `RecordSection`'s `watching`.
    pub watching: bool,
    /// The player of the sample clip, made the first time the clip plays.
    pub player: Option<Player>,
    /// The sends so far; the first fails, the next succeeds.
    pub sends: u32,
    /// The clock of the dates the sheet shows, in milliseconds since 1970.
    pub now_ms: f64,
}

impl Default for ReportSource {
    fn default() -> Self {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_millis() as f64);
        ReportSource::fixture(now_ms)
    }
}

impl ReportSource {
    /// A fresh draft of a bug report in a regular window, with synthetic system data and a page open.
    pub fn fixture(now_ms: f64) -> Self {
        ReportSource {
            store: fresh_store(),
            title: TextEdit::default(),
            description: TextEdit::default(),
            contact: TextEdit::default(),
            can_record: true,
            private_window: false,
            sharing: false,
            watching: false,
            player: None,
            sends: 0,
            now_ms,
        }
    }

    /// `draftProblems` (form.ts:127-138).
    pub fn problems(&self) -> Vec<DraftProblem> {
        let mut problems = Vec::new();
        let title = self.title.text.trim();
        let description = self.description.text.trim();
        if title.is_empty() {
            problems.push(DraftProblem::Title);
        } else if !fits(title, TITLE_MAX) {
            problems.push(DraftProblem::TitleTooLong);
        }
        if description.is_empty() {
            problems.push(DraftProblem::Description);
        } else if !fits(description, DESCRIPTION_MAX) {
            problems.push(DraftProblem::DescriptionTooLong);
        }
        if !fits(self.contact.text.trim(), CONTACT_MAX) {
            problems.push(DraftProblem::ContactTooLong);
        }
        problems
    }

    /// `useFieldHint` (ReportSheet.tsx:72-74): the hint of `field` once a send showed the problems.
    pub fn hint(&self, field: DraftField) -> Option<&'static str> {
        if !self.store.show_problems {
            return None;
        }
        self.problems()
            .into_iter()
            .find(|p| p.field() == field)
            .map(DraftProblem::hint)
    }

    /// `isBusy` (upload.ts:191).
    pub fn busy(&self) -> bool {
        matches!(
            self.store.upload,
            UploadState::Creating | UploadState::Uploading { .. } | UploadState::Completing { .. }
        )
    }

    /// `mayStartSending` (actions.ts:190-191).
    pub fn may_send(&self) -> bool {
        !self.busy()
            && !matches!(
                self.store.recording,
                Recording::Recording { .. } | Recording::Saving { .. }
            )
            && !matches!(self.store.trace, Trace::Tracing | Trace::Saving)
    }

    /// `uploadFraction` (upload.ts:185-189).
    pub fn upload_fraction(&self) -> f32 {
        match &self.store.upload {
            UploadState::Uploading { sent, total, .. } if total.0 > 0.0 => {
                (sent.0 / total.0) as f32
            }
            UploadState::Uploading { .. }
            | UploadState::Completing { .. }
            | UploadState::Sent { .. } => 1.0,
            _ => 0.0,
        }
    }

    /// The events of the last 7 days; `None` while they are read.
    pub fn events(&self) -> Option<u64> {
        self.store.local.as_ref().map(|local| local.lines.0 as u64)
    }

    /// `useAttachedRows` (AttachedRow.tsx:8-30): the checklist rows and the summary of what is attached.
    pub fn attached(&self) -> (Vec<AttachedItem>, String) {
        let attach = &self.store.draft.attach;
        let events = self.events().unwrap_or(0);
        let page = self.store.page_address.as_deref();
        let rows = vec![
            AttachedItem {
                key: AttachmentKey::System,
                title: "System info",
                detail: self.store.system_line.clone(),
                on: attach.system,
                disabled: false,
            },
            AttachedItem {
                key: AttachmentKey::Errors,
                title: "Usage, errors and crashes, last 7 days",
                detail: match self.events() {
                    Some(n) => events_label(n),
                    None => "Reading…".into(),
                },
                on: attach.errors && events > 0,
                disabled: events == 0,
            },
            AttachedItem {
                key: AttachmentKey::Settings,
                title: "Settings",
                detail: "No passwords or history".into(),
                on: attach.settings,
                disabled: false,
            },
            AttachedItem {
                key: AttachmentKey::Page,
                title: "Page address",
                detail: page.map_or("No page open".into(), short_address),
                on: attach.page && page.is_some(),
                disabled: page.is_none(),
            },
        ];
        let summary: Vec<String> = [
            attach.system.then(|| "System info".to_owned()),
            (attach.errors && events > 0).then(|| events_label(events)),
            attach.settings.then(|| "settings".to_owned()),
            (attach.page && page.is_some()).then(|| "page address".to_owned()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let summary = if summary.is_empty() {
            "Nothing".to_owned()
        } else {
            summary.join(", ")
        };
        (rows, summary)
    }

    /// `reportFiles` (actions.ts:129-135).
    pub fn files(&self) -> Vec<ReportFile> {
        let mut files = Vec::new();
        if let Recording::Ready { bytes, .. } = &self.store.recording {
            files.push(ReportFile {
                name: "recording.mp4",
                bytes: bytes.0 as u64,
                kind: "video/mp4",
            });
        }
        if let (ReportDraftKind::Slow, Trace::Ready { bytes, .. }) =
            (self.store.draft.kind, &self.store.trace)
        {
            files.push(ReportFile {
                name: "trace.json.gz",
                bytes: bytes.0 as u64,
                kind: "application/gzip",
            });
        }
        if let Some(local) = &self.store.local
            && self.store.draft.attach.errors
            && local.lines.0 > 0.0
        {
            files.push(ReportFile {
                name: "local-events.jsonl.gz",
                bytes: local.bytes.0 as u64,
                kind: "application/gzip",
            });
        }
        files
    }

    /// `previewPayload` (actions.ts:163-166, form.ts:189-212): the report as JSON, two spaces per level. Private
    /// details that are off or missing are left out.
    pub fn payload(&self) -> String {
        let draft = &self.store.draft;
        let mut fields: Vec<(&str, String)> = vec![
            ("kind", json_string(kind_value(draft.kind))),
            ("title", json_string(self.title.text.trim())),
            (
                "description",
                json_string(
                    &self
                        .description
                        .text
                        .replace("\r\n", "\n")
                        .replace('\r', "\n")
                        .trim()
                        .chars()
                        .take(DESCRIPTION_MAX)
                        .collect::<String>(),
                ),
            ),
            ("source", json_string("app")),
            (
                "install_id",
                json_string("<anonymous id, made when you send>"),
            ),
            ("session_id", "null".into()),
            ("app_version", json_string("0.1.0")),
            ("app_build", json_string("1")),
            ("channel", "null".into()),
            ("os_version", json_string("macOS 15.1")),
            ("arch", json_string("arm64")),
        ];
        let contact: String = self.contact.text.trim().chars().take(CONTACT_MAX).collect();
        if !contact.is_empty() {
            fields.push(("contact", json_string(&contact)));
        }
        if let Some(page) = self
            .store
            .page_address
            .as_deref()
            .filter(|_| draft.attach.page)
        {
            fields.push((
                "page_address",
                json_string(&page.chars().take(PAGE_ADDRESS_MAX).collect::<String>()),
            ));
        }
        let watch = if self.sharing || draft.watch {
            WATCH_DAYS
        } else {
            0
        };
        fields.push(("watch_days", watch.to_string()));
        let mut diagnostics: Vec<(&str, String)> = Vec::new();
        if draft.attach.system {
            diagnostics.push((
                "system",
                "{ \"os\": \"macOS 15.1\", \"model\": \"Mac14,2\", \"memory_gb\": 16 }".into(),
            ));
        }
        if draft.attach.settings {
            diagnostics.push((
                "settings",
                "{ \"tabs.layout\": \"sidebar\", \"theme\": \"plum\" }".into(),
            ));
        }
        if let Some(lines) = self.events().filter(|_| draft.attach.errors) {
            diagnostics.push((
                "local_events",
                format!("{{ \"lines\": {lines}, \"days\": 7 }}"),
            ));
        }
        fields.push(("diagnostics", json_object(&diagnostics, 1)));
        let attachments: Vec<String> = self
            .files()
            .iter()
            .map(|f| {
                format!(
                    "{{ \"name\": {}, \"bytes\": {}, \"type\": {} }}",
                    json_string(f.name),
                    f.bytes,
                    json_string(f.kind)
                )
            })
            .collect();
        fields.push(("attachments", json_array(&attachments, 1)));
        json_object(&fields, 0)
    }

    /// `Turns itself off on …` (ReportSheet.tsx:121).
    pub fn watch_end(&self) -> String {
        format_day(self.now_ms + f64::from(WATCH_DAYS) * 86_400_000.0)
    }

    /// The sample clip's player, made on first use.
    fn player(&mut self) -> Player {
        self.player
            .get_or_insert_with(|| {
                let path = sample_clip_path();
                let player = Player::file(path);
                player.set_looping(true);
                player
            })
            .clone()
    }

    /// Runs `action`. Returns true when the sheet must close.
    pub fn apply(&mut self, action: ReportAction) -> bool {
        let store = &mut self.store;
        match action {
            ReportAction::SetKind(_)
            | ReportAction::SetWatch(_)
            | ReportAction::SetTrace(_)
            | ReportAction::SetIncludePages(_)
            | ReportAction::SetAttach(..) => set_draft(&mut store.draft, action),
            ReportAction::SetAttachedOpen(_)
            | ReportAction::SetPreview(_)
            | ReportAction::Watch(_) => self.set_view(action),
            ReportAction::StartRecording => self.start_recording(),
            ReportAction::DiscardRecording => {
                self.watch(false);
                self.player = None;
                self.store.recording = Recording::None;
            }
            ReportAction::Send => self.send(),
            ReportAction::Close => {
                self.close();
                return true;
            }
            ReportAction::Finish => {
                self.reset();
                return true;
            }
            ReportAction::Recording(recording) => store.recording = recording,
            ReportAction::ViewIssue => {}
            ReportAction::Trace(trace) => store.trace = trace,
            ReportAction::Upload(upload) => store.upload = upload,
        }
        false
    }

    /// Opens or closes the checklist, the payload preview and the player; only one shows at a time.
    fn set_view(&mut self, action: ReportAction) {
        match action {
            ReportAction::SetAttachedOpen(open) => {
                self.store.attached_open = open;
                // An open checklist hides the player (RecordSection.tsx:36).
                if open {
                    self.watch(false);
                }
            }
            ReportAction::SetPreview(on) => {
                self.store.preview = on;
                self.store.attached_open = false;
            }
            ReportAction::Watch(on) => {
                if on {
                    self.store.attached_open = false;
                }
                self.watch(on);
            }
            _ => {}
        }
    }

    /// Attaches the sample clip, and a trace for a slow report, as a finished recording would.
    fn start_recording(&mut self) {
        if !self.can_record {
            return;
        }
        self.watch(false);
        let store = &mut self.store;
        let include_pages = store.draft.include_pages && !self.private_window;
        store.recording = Recording::Ready {
            path: sample_clip_path().display().to_string(),
            thumbnail: None,
            seconds: Number(SAMPLE_SECONDS),
            bytes: Number(SAMPLE_CLIP.len() as f64),
            include_pages,
            picture_in_picture: Some(false),
            withheld_windows: None,
        };
        store.trace = if store.draft.kind == ReportDraftKind::Slow && store.draft.trace {
            Trace::Ready {
                path: String::new(),
                bytes: Number(48_128.0),
                seconds: Number(SAMPLE_SECONDS),
            }
        } else {
            Trace::None
        };
    }

    /// Closes the sheet: a sent report starts a new draft, an unsent one keeps its draft.
    fn close(&mut self) {
        self.watch(false);
        if self.store.sent.is_some() {
            self.reset();
        } else {
            self.store.attached_open = false;
            self.store.preview = false;
        }
    }

    fn watch(&mut self, on: bool) {
        self.watching = on;
        if on {
            self.player().play();
        } else if let Some(player) = &self.player {
            player.pause();
        }
    }

    /// `sendCurrentReport` (actions.ts:193-264) against the fixture: the first send fails offline, the next sends.
    fn send(&mut self) {
        if !self.may_send() {
            return;
        }
        if !self.problems().is_empty() {
            self.store.show_problems = true;
            return;
        }
        self.sends += 1;
        if self.sends == 1 {
            self.store.upload = UploadState::Failed {
                stage: Default::default(),
                message:
                    "Couldn't reach Ria's report server. Check your connection; your draft is kept."
                        .into(),
                created: None,
                error_class: Default::default(),
                status: Number(0.0),
                attempts: Number(1.0),
            };
            return;
        }
        let watch_until = (self.sharing || self.store.draft.watch)
            .then(|| Number(self.now_ms + f64::from(WATCH_DAYS) * 86_400_000.0));
        self.watch(false);
        self.store.upload = UploadState::Idle;
        self.store.sent = Some(SentReport {
            id: "R-7KQ2M".into(),
            issue_url: Some("https://github.com/i098/ria/issues".into()),
            issue_number: Some(Number(1204.0)),
            name: "Quiet Heron".into(),
            avatar: SentReportAvatar {
                colors: ("#7A5CFA".into(), "#F25C9A".into(), "#FFB648".into()),
                angle: Number(135.0),
            },
            watch_turns_off: watch_until.is_some() && !self.sharing,
            watch_until,
        });
    }

    /// `resetReport` (actions.ts:109-116): a new draft; the window and its data stay.
    fn reset(&mut self) {
        let fresh = ReportSource::fixture(self.now_ms);
        *self = ReportSource {
            can_record: self.can_record,
            private_window: self.private_window,
            sharing: self.sharing,
            ..fresh
        };
    }
}

/// Applies an action that only changes a field of the draft.
fn set_draft(draft: &mut ReportDraft, action: ReportAction) {
    match action {
        ReportAction::SetKind(kind) => {
            // A trace belongs to a slow report only (actions.ts:118).
            draft.trace = kind == ReportDraftKind::Slow && draft.trace;
            draft.kind = kind;
        }
        ReportAction::SetWatch(on) => draft.watch = on,
        ReportAction::SetTrace(on) => draft.trace = on,
        ReportAction::SetIncludePages(on) => draft.include_pages = on,
        ReportAction::SetAttach(key, on) => match key {
            AttachmentKey::System => draft.attach.system = on,
            AttachmentKey::Errors => draft.attach.errors = on,
            AttachmentKey::Settings => draft.attach.settings = on,
            AttachmentKey::Page => draft.attach.page = on,
        },
        _ => {}
    }
}

/// The store as `openReport` leaves it (actions.ts:70-80, store.ts:30-48), with synthetic system data.
fn fresh_store() -> State {
    let mut store = State::default();
    store.draft.kind = ReportDraftKind::Bug;
    // `DEFAULT_ATTACH` (form.ts:33).
    store.draft.attach = ReportDraftAttach {
        system: true,
        errors: true,
        settings: true,
        page: false,
    };
    store.system_line = "Ria 0.1.0 (1) · macOS 15.1 · Apple M2".into();
    store.page_address = Some("https://www.example.com/inbox?folder=all".into());
    store.local = Some(StateLocal {
        path: String::new(),
        bytes: Number(18_432.0),
        lines: Number(23.0),
    });
    store
}

/// Where the sample clip is written so the player can open it.
fn sample_clip_path() -> PathBuf {
    let path = std::env::temp_dir().join("ria-report-sample.mp4");
    if std::fs::metadata(&path).map(|m| m.len()).ok() != Some(SAMPLE_CLIP.len() as u64) {
        // A clip that cannot be written plays black, as a missing file does in Ardia.
        let _ = std::fs::write(&path, SAMPLE_CLIP);
    }
    path
}

fn events_label(n: u64) -> String {
    format!("{n} {}", if n == 1 { "event" } else { "events" })
}

/// `shortAddress` (AttachedRow.tsx:6): no scheme, no `www.`, no query or fragment.
pub fn short_address(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let mut rest = url;
    for scheme in ["https://", "http://"] {
        if lower.starts_with(scheme) {
            rest = &url[scheme.len()..];
            break;
        }
    }
    if rest.to_ascii_lowercase().starts_with("www.") {
        rest = &rest[4..];
    }
    rest.split(['?', '#']).next().unwrap_or_default().to_owned()
}

/// `formatDuration` (form.ts:226-229).
pub fn format_duration(seconds: f64) -> String {
    let whole = seconds.max(0.0).floor() as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// `formatBytes` (form.ts:231-235).
pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{} KB", (bytes as f64 / 1024.0).round())
    } else {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    }
}

/// `formatDay` (form.ts:222-224): the month and day, such as `December 13`.
// shortcut: the day is in UTC, not the user's zone and locale; use the platform formatter when the store lands.
pub fn format_day(ms: f64) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    // Howard Hinnant's `civil_from_days`.
    let days = (ms / 86_400_000.0).floor() as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{} {day}", MONTHS[(month - 1) as usize])
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_object(fields: &[(&str, String)], depth: usize) -> String {
    if fields.is_empty() {
        return "{}".into();
    }
    let pad = "  ".repeat(depth + 1);
    let body: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{pad}{}: {value}", json_string(key)))
        .collect();
    format!("{{\n{}\n{}}}", body.join(",\n"), "  ".repeat(depth))
}

fn json_array(items: &[String], depth: usize) -> String {
    if items.is_empty() {
        return "[]".into();
    }
    let pad = "  ".repeat(depth + 1);
    let body: Vec<String> = items.iter().map(|item| format!("{pad}{item}")).collect();
    format!("[\n{}\n{}]", body.join(",\n"), "  ".repeat(depth))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> ReportSource {
        let mut s = ReportSource::fixture(0.0);
        s.title.replace_text("Tabs flicker");
        s.description
            .replace_text("After sleep the sidebar flickers.");
        s
    }

    #[test]
    fn send_shows_hints_and_keeps_the_text() {
        let mut s = ReportSource::fixture(0.0);
        s.title.replace_text("Tabs flicker");
        assert_eq!(s.hint(DraftField::Description), None);
        s.apply(ReportAction::Send);
        assert_eq!(
            s.hint(DraftField::Description),
            Some("Say what happened to send")
        );
        assert_eq!(s.hint(DraftField::Title), None);
        assert_eq!(s.title.text, "Tabs flicker");
        assert_eq!(s.store.upload, UploadState::Idle);
    }

    #[test]
    fn title_counter_is_full_at_67() {
        assert!(!title_counter(&"a".repeat(66)).full);
        assert!(title_counter(&"a".repeat(67)).full);
        let mut s = filled();
        s.title.replace_text("a".repeat(68));
        s.store.show_problems = true;
        assert_eq!(
            s.hint(DraftField::Title),
            Some("Shorten the title to 67 characters")
        );
    }

    #[test]
    fn first_send_fails_then_retry_sends_with_the_draft_kept() {
        let mut s = filled();
        s.apply(ReportAction::SetAttach(AttachmentKey::Page, true));
        s.apply(ReportAction::Send);
        assert!(matches!(s.store.upload, UploadState::Failed { .. }));
        assert_eq!(s.title.text, "Tabs flicker");
        assert!(s.store.draft.attach.page);
        s.apply(ReportAction::Send);
        let sent = s.store.sent.clone().expect("sent");
        assert_eq!(sent.watch_until, None);
        // Done starts a new draft.
        assert!(s.apply(ReportAction::Finish));
        assert!(s.store.sent.is_none() && s.title.text.is_empty());
    }

    #[test]
    fn busy_upload_blocks_send() {
        let mut s = filled();
        s.apply(ReportAction::Upload(UploadState::Creating));
        s.apply(ReportAction::Send);
        assert_eq!(s.store.upload, UploadState::Creating);
        assert_eq!(s.sends, 0);
    }

    #[test]
    fn watch_sets_the_end_date_and_turns_off() {
        let mut s = filled();
        s.apply(ReportAction::SetWatch(true));
        s.apply(ReportAction::Send);
        s.apply(ReportAction::Send);
        let sent = s.store.sent.expect("sent");
        assert_eq!(sent.watch_until, Some(Number(14.0 * 86_400_000.0)));
        assert!(sent.watch_turns_off);
        assert_eq!(format_day(14.0 * 86_400_000.0), "January 15");
    }

    #[test]
    fn close_keeps_the_draft() {
        let mut s = filled();
        s.apply(ReportAction::SetAttachedOpen(true));
        assert!(s.apply(ReportAction::Close));
        assert_eq!(s.title.text, "Tabs flicker");
        assert!(!s.store.attached_open);
    }

    #[test]
    fn slow_kind_keeps_the_trace_and_others_drop_it() {
        let mut s = filled();
        s.apply(ReportAction::SetKind(ReportDraftKind::Slow));
        s.apply(ReportAction::SetTrace(true));
        s.apply(ReportAction::SetKind(ReportDraftKind::Slow));
        assert!(s.store.draft.trace);
        s.apply(ReportAction::SetKind(ReportDraftKind::Idea));
        assert!(!s.store.draft.trace);
    }

    #[test]
    fn unavailable_data_stays_out_of_the_preview() {
        let mut s = filled();
        s.store.page_address = None;
        s.store.local = Some(StateLocal {
            path: String::new(),
            bytes: Number(0.0),
            lines: Number(0.0),
        });
        s.apply(ReportAction::SetAttach(AttachmentKey::Page, true));
        let (rows, summary) = s.attached();
        assert!(
            rows.iter()
                .all(|r| r.key != AttachmentKey::Page || (r.disabled && !r.on))
        );
        assert_eq!(summary, "System info, settings");
        let payload = s.payload();
        assert!(!payload.contains("page_address"));
        assert!(!payload.contains("local-events"));
        assert!(s.files().is_empty());
    }

    #[test]
    fn private_details_are_not_in_the_public_fields() {
        let mut s = filled();
        s.contact.replace_text("@me");
        let payload = s.payload();
        assert!(payload.starts_with("{\n  \"kind\": \"bug\",\n  \"title\": \"Tabs flicker\""));
        assert!(payload.contains("\"contact\": \"@me\""));
    }

    #[test]
    fn formats() {
        assert_eq!(format_duration(75.9), "1:15");
        assert_eq!(format_bytes(900), "900 B");
        assert_eq!(format_bytes(18_432), "18 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024 / 2), "1.5 MB");
        assert_eq!(
            short_address("https://www.example.com/inbox?folder=all"),
            "example.com/inbox"
        );
        assert_eq!(format_day(0.0), "January 1");
    }
}
