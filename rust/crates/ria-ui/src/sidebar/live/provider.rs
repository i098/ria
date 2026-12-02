// Ported from ardia apps/browser/src/state/live/rows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows of a live folder (`state/live/rows.ts`) and the placeholder store that the live folder block reads
//! until the ports of `state/live/store`, `state/live/engine`, `state/live/github` and `state/sidebar/hooks`
//! replace it.
//!
//! Changes from Ardia:
//! - The changes-requested badge draws `arrow.uturn.backward`: the symbol table of Ria has no
//!   `arrow.uturn.backward.circle.fill` yet.
//! - `showAll` is a set of the `showAllKey` values that are on. Ardia keeps a record of booleans.
//! - `liveTabOpen` reads a list of [`LiveTab`] records. Ardia indexes the tab store by folder once per store.
//! - `withOptionDefaults` (`store.ts:73-76`) takes the stored options as a [`SavedOptions`] of optional values,
//!   because Ria reads a stored folder through serde, and `ria-ui` has no JSON parser.
//! - `LiveFolder.color` is a JSON value in `ria-state`; the store gives the parsed colour ([`LiveFolderStore::color`]).
//! - The engine is a placeholder: a refresh runs for [`REFRESH_MS`], and the first refresh finds the first
//!   authored pull request merged, so the completion of a row plays. Opening an item opens a placeholder tab.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use ria_state::kernel::Number;
use ria_state::live::{
    CheckState, CompletedItem, CompletionState, DocumentInfo, FolderStatus, FolderStatusError,
    FolderStatusState, LiveErrorKind, LiveFolder, LiveFolderFilters, LiveFolderKind, LiveItem,
    LiveItemSection, LiveSourceId, PullRequestCheck, PullRequestInfo, PullRequestInfoMergeable,
    PullRequestInfoReview, PullRequestInfoStack,
};
use rune::Color;

use crate::live::fixture::{CheckTone, summarize_checks};
use crate::live::tokens::LiveColors;
use crate::sidebar::kit::tokens::GroupColor;
use crate::ui::controls::button::Lit;
use crate::ui::motion::hover_slot::Slot;
use crate::ui::motion::{Press, PressScale};

/// The window of the route.
pub const WINDOW: &str = "w1";
/// `PAGE_SIZE` (`rows.ts:20`): the rows a section shows before "Show N More".
pub const PAGE_SIZE: usize = 8;
/// `COMPLETION_MS` (`engine.ts:25`): how long a completed row stays before it leaves.
pub const COMPLETION_MS: u64 = 2600;
/// The completed row folds away over the last `FOLD_MS` of [`COMPLETION_MS`] (A-127).
pub const FOLD_MS: u64 = 420;
/// How long a placeholder refresh runs.
pub const REFRESH_MS: u64 = 1200;
/// The time a completed item stays in the footer (`CompletedFooter.tsx:26`).
const COMPLETED_FOR_MS: f64 = 24.0 * 3_600_000.0;

/// One row of a live folder (`FolderRow`, `rows.ts:5-9`).
#[derive(Clone, Debug, PartialEq)]
pub enum FolderRow {
    Item {
        key: String,
        item: Box<LiveItem>,
    },
    Stack {
        key: String,
        id: String,
        repo: String,
        items: Vec<LiveItem>,
    },
    Header {
        key: String,
        title: &'static str,
    },
    More {
        key: String,
        section: String,
        count: usize,
    },
}

impl FolderRow {
    pub fn key(&self) -> &str {
        match self {
            FolderRow::Item { key, .. }
            | FolderRow::Stack { key, .. }
            | FolderRow::Header { key, .. }
            | FolderRow::More { key, .. } => key,
        }
    }
}

/// `SECTION_TITLES` (`rows.ts:14-18`): authored pull requests have no label.
pub fn section_title(section: LiveItemSection) -> Option<&'static str> {
    match section {
        LiveItemSection::Authored => None,
        LiveItemSection::Review => Some("Review Requests"),
        LiveItemSection::Team => Some("Team Review Requests"),
    }
}

fn section_name(section: LiveItemSection) -> &'static str {
    match section {
        LiveItemSection::Authored => "authored",
        LiveItemSection::Review => "review",
        LiveItemSection::Team => "team",
    }
}

/// `showAllKey` (`store.ts:108`).
pub fn show_all_key(folder_id: &str, section: &str) -> String {
    format!("{folder_id}:{section}")
}

/// `stackMembers` (`rows.ts:50-52`).
pub fn stack_members<'a>(items: &'a [LiveItem], stack_id: &str) -> Vec<&'a LiveItem> {
    items
        .iter()
        .filter(|it| stack_of(it).is_some_and(|s| s.id == stack_id))
        .collect()
}

fn stack_of(item: &LiveItem) -> Option<&PullRequestInfoStack> {
    item.pr.as_ref().and_then(|pr| pr.stack.as_ref())
}

/// `folderRows` (`rows.ts:54-81`): the rows of each section in order, a label above the review sections, a stack
/// row in place of its first member when the folder groups stacks, and at most `page` rows a section before a
/// "Show N More" row.
pub fn folder_rows(
    folder: &LiveFolder,
    items: &[LiveItem],
    show_all: &HashSet<String>,
    page: usize,
) -> Vec<FolderRow> {
    let sections: Vec<(&str, Option<&'static str>, Vec<&LiveItem>)> = match folder.kind {
        LiveFolderKind::PullRequests => [
            LiveItemSection::Authored,
            LiveItemSection::Review,
            LiveItemSection::Team,
        ]
        .into_iter()
        .map(|s| {
            let members = items
                .iter()
                .filter(|it| it.section.unwrap_or_default() == s)
                .collect();
            (section_name(s), section_title(s), members)
        })
        .collect(),
        LiveFolderKind::Documents => vec![("documents", None, items.iter().collect())],
    };
    let mut rows = Vec::new();
    for (section, title, members) in sections {
        if members.is_empty() {
            continue;
        }
        if let Some(title) = title {
            rows.push(FolderRow::Header {
                key: format!("h:{section}"),
                title,
            });
        }
        let mut entries = Vec::new();
        let mut stacked = HashSet::new();
        for it in &members {
            let Some(stack) = stack_of(it).filter(|_| folder.group_stacks) else {
                entries.push(FolderRow::Item {
                    key: it.id.clone(),
                    item: Box::new((*it).clone()),
                });
                continue;
            };
            if !stacked.insert(stack.id.clone()) {
                continue;
            }
            let mut in_stack: Vec<LiveItem> = members
                .iter()
                .filter(|m| stack_of(m).is_some_and(|s| s.id == stack.id))
                .map(|m| (*m).clone())
                .collect();
            in_stack.sort_by(|a, b| position(a).total_cmp(&position(b)));
            entries.push(FolderRow::Stack {
                key: stack.id.clone(),
                id: stack.id.clone(),
                repo: it.pr.as_ref().map(|pr| pr.repo.clone()).unwrap_or_default(),
                items: in_stack,
            });
        }
        let all = show_all.contains(&show_all_key(&folder.id, section));
        let count = entries.len();
        rows.extend(
            entries
                .into_iter()
                .take(if all { usize::MAX } else { page }),
        );
        if !all && count > page {
            rows.push(FolderRow::More {
                key: format!("m:{section}"),
                section: section.to_owned(),
                count: count - page,
            });
        }
    }
    rows
}

fn position(item: &LiveItem) -> f64 {
    stack_of(item).map_or(0.0, |s| s.position.0)
}

/// A tab that shows a live item (`Tab.liveItem`).
#[derive(Clone, Debug, PartialEq)]
pub struct LiveTab {
    pub tab_id: String,
    pub folder_id: String,
    pub item_id: String,
    /// The tab left the item's page (`awayFromPin`).
    pub away: bool,
}

/// `liveTabOpen` (`rows.ts:45-48`): a tab shows one of `item_ids` of the folder.
pub fn live_tab_open(tabs: &[LiveTab], folder_id: &str, item_ids: &[&str]) -> bool {
    tabs.iter()
        .any(|t| t.folder_id == folder_id && item_ids.contains(&t.item_id.as_str()))
}

/// The stored options of a folder, each absent in a folder saved before it existed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedOptions {
    pub group_stacks: Option<bool>,
    pub show_completed: Option<bool>,
    pub hidden_repos: Option<Vec<String>>,
    pub show_new_repos: Option<bool>,
    pub shown_repos: Option<Vec<String>>,
}

/// `withOptionDefaults` with `FOLDER_OPTION_DEFAULTS` (`store.ts:73-76`): stacks grouped, completed shown, no
/// hidden repo and new repos shown, unless the folder stored its own.
pub fn with_option_defaults(mut folder: LiveFolder, saved: SavedOptions) -> LiveFolder {
    folder.group_stacks = saved.group_stacks.unwrap_or(true);
    folder.show_completed = saved.show_completed.unwrap_or(true);
    folder.hidden_repos = saved.hidden_repos.unwrap_or_default();
    folder.show_new_repos = saved.show_new_repos.unwrap_or(true);
    folder.shown_repos = saved.shown_repos.unwrap_or_default();
    folder
}

/// A colour of [`LiveColors`] (`keyof LiveColors`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveInk {
    Merged,
    Success,
    Draft,
    Conflict,
    Failure,
    Pending,
}

impl LiveInk {
    pub fn of(self, colors: &LiveColors) -> Color {
        match self {
            LiveInk::Merged => colors.merged,
            LiveInk::Success => colors.success,
            LiveInk::Draft => colors.draft,
            LiveInk::Conflict => colors.conflict,
            LiveInk::Failure => colors.failure,
            LiveInk::Pending => colors.pending,
        }
    }
}

/// `COMPLETION_GLYPH` (`LiveItemRow.tsx:155-159`): the symbol and the colour of a completed item.
pub fn completion_glyph(state: CompletionState) -> (&'static str, LiveInk) {
    match state {
        CompletionState::Merged => ("checkmark.circle.fill", LiveInk::Merged),
        CompletionState::Reviewed => ("checkmark.circle.fill", LiveInk::Success),
        CompletionState::Closed => ("xmark.circle.fill", LiveInk::Draft),
    }
}

/// The word of a completed item (`LiveItemRow.tsx:199`).
pub fn completion_label(state: CompletionState) -> &'static str {
    match state {
        CompletionState::Merged => "Merged",
        CompletionState::Reviewed => "Reviewed",
        CompletionState::Closed => "Closed",
    }
}

/// The trailing badge of a pull request (`BADGES`, `LiveItemRow.tsx:180-187`). No symbol draws a dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadgeSpec {
    pub symbol: Option<&'static str>,
    pub color: LiveInk,
    pub tip: &'static str,
}

/// `prBadge` (`github.ts:278-287`) with its `BADGES` entry: conflict, failing checks, changes requested, pending
/// checks, approved, passed, else none.
pub fn pr_badge(item: &LiveItem) -> Option<BadgeSpec> {
    let pr = item.pr.as_ref()?;
    let tone = summarize_checks(&pr.checks).map(|s| s.tone);
    let spec = |symbol, color, tip| Some(BadgeSpec { symbol, color, tip });
    if pr.mergeable == PullRequestInfoMergeable::Conflicting {
        return spec(
            Some("exclamationmark.triangle.fill"),
            LiveInk::Conflict,
            "Merge conflicts",
        );
    }
    if tone == Some(CheckTone::Failure) {
        return spec(
            Some("xmark.circle.fill"),
            LiveInk::Failure,
            "Checks are failing",
        );
    }
    if pr.review == Some(PullRequestInfoReview::ChangesRequested) {
        return spec(
            Some("arrow.uturn.backward"),
            LiveInk::Failure,
            "Changes Requested",
        );
    }
    if tone == Some(CheckTone::Pending) {
        return spec(None, LiveInk::Pending, "Some checks haven't completed yet");
    }
    if pr.review == Some(PullRequestInfoReview::Approved) {
        return spec(Some("checkmark.circle.fill"), LiveInk::Success, "Approved");
    }
    if tone == Some(CheckTone::Success) {
        return spec(
            Some("checkmark"),
            LiveInk::Success,
            "All checks have passed",
        );
    }
    None
}

/// `SOURCES[source].name` (`sources.ts`).
pub fn source_name(source: LiveSourceId) -> &'static str {
    match source {
        LiveSourceId::Github => "GitHub",
        LiveSourceId::Bitbucket => "Bitbucket",
        LiveSourceId::Notion => "Notion",
        LiveSourceId::Confluence => "Confluence",
        LiveSourceId::Gdrive => "Google Drive",
    }
}

/// `SOURCES[source].site` (`sources.ts`).
pub fn source_site(source: LiveSourceId) -> &'static str {
    match source {
        LiveSourceId::Github => "https://github.com",
        LiveSourceId::Bitbucket => "https://bitbucket.org",
        LiveSourceId::Notion => "https://www.notion.so",
        LiveSourceId::Confluence => "https://www.atlassian.com",
        LiveSourceId::Gdrive => "https://drive.google.com",
    }
}

/// `errorText` (`engine.ts:208-230`). The placeholder engine has no rate limit pause, so a rate limit asks to try
/// again in a few minutes.
pub fn error_text(kind: LiveErrorKind, source: LiveSourceId) -> String {
    let name = source_name(source);
    match kind {
        LiveErrorKind::NotConfigured => format!("Connect {name} in Settings"),
        LiveErrorKind::SignedOut => format!("Sign back in to {name}"),
        LiveErrorKind::Sso => format!("{name} needs Single Sign-On for this organization"),
        LiveErrorKind::TokenBlocked => format!(
            "An organization's token policy hides its pull requests. Update your {name} token."
        ),
        LiveErrorKind::RateLimited => {
            format!("{name} rate limit exceeded. Try again in a few minutes.")
        }
        LiveErrorKind::Network => format!("Couldn't connect to {name}"),
        LiveErrorKind::Other => format!("We're having trouble connecting to {name}"),
    }
}

/// `blockedLink` (`github.ts:116-118`): the first GitHub settings or organization link in `message`, without a
/// trailing full stop or comma.
pub fn blocked_link(message: &str) -> Option<String> {
    let start = ["https://github.com/settings/", "https://github.com/orgs/"]
        .iter()
        .filter_map(|prefix| message.find(prefix).map(|at| (at, prefix.len())))
        .min()?;
    let rest = &message[start.0..];
    let end = rest
        .char_indices()
        .find(|&(_, c)| c.is_whitespace() || matches!(c, '"' | '\'' | ')'))
        .map_or(rest.len(), |(i, _)| i);
    // `[^\s"')]+` needs one character past the prefix.
    if end <= start.1 {
        return None;
    }
    let link = &rest[..end];
    Some(link.strip_suffix(['.', ',']).unwrap_or(link).to_owned())
}

/// `statusText` with `fetchText` (`engine.ts:193-206`).
pub fn status_text(status: Option<&FolderStatus>, hidden: usize, now_ms: f64) -> String {
    let fetch = match status {
        None => "Loading…".to_owned(),
        Some(st) if st.state == FolderStatusState::Initializing => "Loading…".to_owned(),
        Some(st) if st.state == FolderStatusState::Updating => "Updating…".to_owned(),
        Some(FolderStatus {
            error: Some(error), ..
        }) => error_text(error.kind, error.source),
        Some(FolderStatus {
            last_fetch: None, ..
        }) => "Not updated yet".to_owned(),
        Some(FolderStatus {
            last_fetch: Some(at),
            ..
        }) => {
            let min = ((now_ms - at.0) / 60_000.0).floor();
            if min < 1.0 {
                "Updated just now".to_owned()
            } else if min < 60.0 {
                format!("Updated {min} min ago")
            } else {
                format!("Updated {} hr ago", (min / 60.0).floor())
            }
        }
    };
    if hidden > 0 {
        format!("{fetch} · {hidden} hidden until you refresh")
    } else {
        fetch
    }
}

/// What the live folder block reads: the facts of `state/live/store` that the store port replaces.
pub trait LiveFolderStore {
    fn folders(&self) -> &[LiveFolder];
    fn items(&self, folder_id: &str) -> &[LiveItem];
    fn status(&self, folder_id: &str) -> Option<&FolderStatus>;
    fn unread(&self, folder_id: &str) -> &[String];
    fn hidden(&self, folder_id: &str) -> &[LiveItem];
    fn completed(&self, folder_id: &str) -> &[CompletedItem];
    fn show_all(&self) -> &HashSet<String>;
    /// The parsed `LiveFolder.color`.
    fn color(&self, folder_id: &str) -> Option<GroupColor>;
}

/// The placeholder store of the route: one pull request folder of [`sample_live_folder`], the tabs that its
/// items opened, and the view state of the block.
pub struct LiveUi {
    pub folders: Vec<LiveFolder>,
    pub color: Option<GroupColor>,
    pub items: Vec<LiveItem>,
    pub status: FolderStatus,
    pub unread: Vec<String>,
    pub hidden: Vec<LiveItem>,
    pub completed: Vec<CompletedItem>,
    pub show_all: HashSet<String>,
    /// `expandedStacks[id] === false`.
    pub collapsed_stacks: HashSet<String>,
    pub tabs: Vec<LiveTab>,
    pub active_tab: Option<String>,
    /// The tabs of the window that belong to the folder but show no row (`useLiveStrays`).
    pub strays: Vec<String>,
    /// The item that completes, its state and when it started (`completing`).
    pub completing: Option<(String, CompletionState, Instant)>,
    /// The completing row folds away now.
    pub folding: bool,
    /// When the running refresh started.
    pub refresh_at: Option<Instant>,
    /// The first refresh finds a pull request merged.
    pub merged_once: bool,
    /// The parts under the pointer, by key.
    pub hovered: HashSet<String>,
    /// The completed list is open, and when the pointer left it.
    pub footer_in: bool,
    pub footer_left: Option<Instant>,
    pub last_action: Option<String>,
    presses: HashMap<String, Press>,
    lits: HashMap<String, Lit>,
    next_tab: u32,
    slots: HashMap<String, Slot>,
    /// Counts the changes that the timers make, so that a poll can say whether the store changed.
    version: u64,
}

impl Default for LiveUi {
    fn default() -> LiveUi {
        let folder = sample_live_folder();
        let mut items = sample_pull_requests();
        items.extend(sample_stacks());
        LiveUi {
            unread: vec!["pr-4812".into(), "rv-77".into()],
            status: FolderStatus {
                state: FolderStatusState::Idle,
                last_fetch: Some(Number(now_ms() - 4.0 * 60_000.0)),
                error: None,
            },
            folders: vec![folder],
            color: Some(GroupColor::Blue),
            items,
            hidden: Vec::new(),
            completed: sample_completed(),
            show_all: HashSet::new(),
            collapsed_stacks: HashSet::new(),
            tabs: vec![
                tab("t-active", "pr-4790", false),
                tab("t-away", "rv-77", true),
                tab("t-stack", "st-2", false),
            ],
            active_tab: Some("t-active".into()),
            strays: vec!["muted".into()],
            completing: None,
            refresh_at: None,
            merged_once: false,
            folding: false,
            hovered: HashSet::new(),
            footer_in: false,
            footer_left: None,
            last_action: None,
            presses: HashMap::new(),
            lits: HashMap::new(),
            slots: HashMap::new(),
            version: 0,
            next_tab: 0,
        }
    }
}

fn tab(tab_id: &str, item_id: &str, away: bool) -> LiveTab {
    LiveTab {
        tab_id: tab_id.into(),
        folder_id: FOLDER.into(),
        item_id: item_id.into(),
        away,
    }
}

impl LiveFolderStore for LiveUi {
    fn folders(&self) -> &[LiveFolder] {
        &self.folders
    }

    fn items(&self, folder_id: &str) -> &[LiveItem] {
        if self.owns(folder_id) {
            &self.items
        } else {
            &[]
        }
    }

    fn status(&self, folder_id: &str) -> Option<&FolderStatus> {
        self.owns(folder_id).then_some(&self.status)
    }

    fn unread(&self, folder_id: &str) -> &[String] {
        if self.owns(folder_id) {
            &self.unread
        } else {
            &[]
        }
    }

    fn hidden(&self, folder_id: &str) -> &[LiveItem] {
        if self.owns(folder_id) {
            &self.hidden
        } else {
            &[]
        }
    }

    fn completed(&self, folder_id: &str) -> &[CompletedItem] {
        if self.owns(folder_id) {
            &self.completed
        } else {
            &[]
        }
    }

    fn show_all(&self) -> &HashSet<String> {
        &self.show_all
    }

    fn color(&self, folder_id: &str) -> Option<GroupColor> {
        self.color.filter(|_| self.owns(folder_id))
    }
}

impl LiveUi {
    fn owns(&self, folder_id: &str) -> bool {
        self.folders.iter().any(|f| f.id == folder_id)
    }

    /// The tab that shows `item_id` (`useLiveItemTab`).
    pub fn item_tab(&self, item_id: &str) -> Option<&LiveTab> {
        self.tabs.iter().find(|t| t.item_id == item_id)
    }

    /// The item of the active tab, when the folder holds it (`useLiveActiveTab` and `liveItem.itemId`).
    pub fn active_item(&self) -> Option<&str> {
        let active = self.active_tab.as_deref()?;
        self.tabs
            .iter()
            .find(|t| t.tab_id == active)
            .map(|t| t.item_id.as_str())
    }

    /// `updateFolder(id, { collapsed })`.
    pub fn set_collapsed(&mut self, folder_id: &str, collapsed: bool) {
        if let Some(f) = self.folders.iter_mut().find(|f| f.id == folder_id) {
            f.collapsed = collapsed;
        }
    }

    /// `openLiveItem` (`engine.ts:245-265`): the tab of the item, or a new one. A background open leaves the
    /// active tab. Opening an item marks it read.
    pub fn open_item(&mut self, item_id: &str, background: bool) {
        let tab_id = match self.item_tab(item_id) {
            Some(t) => t.tab_id.clone(),
            None => {
                self.next_tab += 1;
                let id = format!("t-open-{}", self.next_tab);
                self.tabs.push(tab(&id, item_id, false));
                id
            }
        };
        self.unread.retain(|id| id != item_id);
        if !background {
            self.active_tab = Some(tab_id);
        }
    }

    /// `closeTab` of the item's tab.
    pub fn close_tab(&mut self, tab_id: &str) {
        self.tabs.retain(|t| t.tab_id != tab_id);
        if self.active_tab.as_deref() == Some(tab_id) {
            self.active_tab = None;
        }
    }

    /// `returnLiveTab`: the tab goes back to its item's page.
    pub fn return_tab(&mut self, tab_id: &str) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.tab_id == tab_id) {
            t.away = false;
        }
    }

    /// `hideItems` (`store.ts`): the items leave the rows until the next refresh.
    pub fn hide_items(&mut self, ids: &[String]) {
        let (gone, kept): (Vec<_>, Vec<_>) =
            self.items.drain(..).partition(|it| ids.contains(&it.id));
        self.items = kept;
        self.hidden.extend(gone);
    }

    /// `hideStack`: every member of the stack leaves the rows until the next refresh.
    pub fn hide_stack(&mut self, stack_id: &str) {
        let ids: Vec<String> = stack_members(&self.items, stack_id)
            .into_iter()
            .map(|it| it.id.clone())
            .collect();
        self.hide_items(&ids);
    }

    /// `toggleStack`.
    pub fn toggle_stack(&mut self, stack_id: &str) {
        if !self.collapsed_stacks.remove(stack_id) {
            self.collapsed_stacks.insert(stack_id.to_owned());
        }
    }

    /// `manualRefresh`: the placeholder fetch runs for [`REFRESH_MS`].
    pub fn refresh(&mut self) {
        if self.refresh_at.is_none() {
            self.refresh_at = Some(Instant::now());
            self.status.state = FolderStatusState::Updating;
        }
    }

    /// Brings the placeholder engine to `now`: a refresh that ran its time ends, brings the hidden items back
    /// and, the first time, finds the first authored pull request merged; a completed row leaves after
    /// [`COMPLETION_MS`] for the completed list.
    pub fn advance(&mut self, now: Instant) {
        if let Some(at) = self.refresh_at
            && now >= at + Duration::from_millis(REFRESH_MS)
        {
            self.refresh_at = None;
            self.version += 1;
            self.status = FolderStatus {
                state: FolderStatusState::Idle,
                last_fetch: Some(Number(now_ms())),
                error: None,
            };
            let back = std::mem::take(&mut self.hidden);
            self.items.extend(back);
            if !self.merged_once {
                self.merged_once = true;
                self.completing = Some(("pr-4812".into(), CompletionState::Merged, now));
            }
        }
        if let Some((_, _, at)) = self.completing
            && !self.folding
            && now >= at + Duration::from_millis(COMPLETION_MS - FOLD_MS)
        {
            self.folding = true;
            self.version += 1;
        }
        if let Some((id, state, at)) = self.completing.clone()
            && now >= at + Duration::from_millis(COMPLETION_MS)
        {
            self.completing = None;
            self.folding = false;
            self.version += 1;
            if let Some(i) = self.items.iter().position(|it| it.id == id) {
                let item = self.items.remove(i);
                self.completed.insert(
                    0,
                    CompletedItem {
                        item,
                        state,
                        at: Number(now_ms()),
                    },
                );
            }
        }
        if let Some(at) = self.footer_left
            && now >= at + Duration::from_millis(250)
        {
            self.footer_left = None;
            self.version += 1;
        }
    }

    /// The changes the timers made so far.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The time from `now` to the next deadline of a timer: the end of a refresh, of a completion, or of the
    /// close delay of the completed list.
    pub fn next_due(&self, now: Instant) -> Option<Duration> {
        [
            self.refresh_at
                .map(|at| at + Duration::from_millis(REFRESH_MS)),
            self.completing.as_ref().map(|c| {
                let fold = if self.folding {
                    COMPLETION_MS
                } else {
                    COMPLETION_MS - FOLD_MS
                };
                c.2 + Duration::from_millis(fold)
            }),
            self.footer_left.map(|at| at + Duration::from_millis(250)),
        ]
        .into_iter()
        .flatten()
        .min()
        .map(|due| due.saturating_duration_since(now))
    }

    /// The hover slot of `key` (`HoverSlot`), with its hovered flag set for this run.
    pub fn slot(&mut self, key: &str, hovered: bool) -> Slot {
        let slot = self.slots.entry(key.to_owned()).or_default().clone();
        slot.borrow_mut().hovered = hovered;
        slot
    }

    /// `useCompletedShown` (`CompletedFooter.tsx:22-30`): the completed items of the last 24 hours, without the one
    /// that completes now, while the folder shows completed items.
    pub fn completed_shown(&self, folder_id: &str) -> Vec<&CompletedItem> {
        let shown = self
            .folders
            .iter()
            .any(|f| f.id == folder_id && f.show_completed);
        let completing = self.completing.as_ref().map(|c| c.0.as_str());
        let now = now_ms();
        self.completed(folder_id)
            .iter()
            .filter(|c| {
                shown && now - c.at.0 < COMPLETED_FOR_MS && Some(c.item.id.as_str()) != completing
            })
            .collect()
    }

    /// The completed list is open: the pointer is on it, or left it less than 250 ms ago.
    pub fn footer_open(&self) -> bool {
        self.footer_in || self.footer_left.is_some()
    }

    /// The pointer entered or left the completed footer (`CompletedFooter.tsx:40-47`).
    pub fn set_footer_hovered(&mut self, inside: bool) {
        self.footer_in = inside;
        self.footer_left = (!inside).then(Instant::now);
    }

    pub fn hovered(&self, key: &str) -> bool {
        self.hovered.contains(key)
    }

    pub fn set_hovered(&mut self, key: &str, inside: bool) {
        if inside {
            self.hovered.insert(key.to_owned());
        } else {
            self.hovered.remove(key);
        }
    }

    /// The press scale of `key`, kept across view runs (`useSquish`).
    pub fn press(&mut self, key: &str) -> Press {
        self.presses
            .entry(key.to_owned())
            .or_insert_with(|| PressScale::new(false, 1.0))
            .clone()
    }

    /// The hover flag of the kit button `key` (A-005).
    pub fn lit(&mut self, key: &str) -> Lit {
        self.lits.entry(key.to_owned()).or_default().clone()
    }

    pub fn note(&mut self, action: impl Into<String>) {
        self.last_action = Some(action.into());
    }
}

type Save = Box<dyn Fn(&LiveUi)>;

thread_local! {
    static LIVE: RefCell<LiveUi> = RefCell::new(LiveUi::default());
    static SAVE: RefCell<Option<Save>> = const { RefCell::new(None) };
}

/// Runs `f` on the store of the route, then gives the store to the saver that [`set_source`] put in.
pub fn with_live<R>(f: impl FnOnce(&mut LiveUi) -> R) -> R {
    LIVE.with(|l| {
        let out = f(&mut l.borrow_mut());
        SAVE.with(|s| s.borrow().as_ref().map(|save| save(&l.borrow())));
        out
    })
}

/// Replace the store of this thread with `live` (a store loads it from its file) and save it with `save` after
/// each change.
pub fn set_source(live: LiveUi, save: impl Fn(&LiveUi) + 'static) {
    LIVE.with(|l| *l.borrow_mut() = live);
    SAVE.with(|s| *s.borrow_mut() = Some(Box::new(save)));
}

/// Puts back the sample store.
pub fn reset() {
    LIVE.with(|l| *l.borrow_mut() = LiveUi::default());
}

/// The wall clock in milliseconds (`Date.now()`).
pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

/// The id of the sample folder.
pub const FOLDER: &str = "lf-prs";

/// The sample pull request folder: stacks grouped, completed shown.
pub fn sample_live_folder() -> LiveFolder {
    with_option_defaults(
        LiveFolder {
            id: FOLDER.into(),
            profile_id: "p1".into(),
            kind: LiveFolderKind::PullRequests,
            name: "Pull Requests".into(),
            sources: vec![LiveSourceId::Github],
            filters: LiveFolderFilters {
                authored: true,
                review_requests: true,
            },
            ..LiveFolder::default()
        },
        SavedOptions::default(),
    )
}

fn check(state: CheckState) -> PullRequestCheck {
    PullRequestCheck {
        name: "ci".into(),
        state,
        url: None,
    }
}

/// A pull request item of `repo`.
fn pr(id: &str, number: f64, title: &str, section: LiveItemSection) -> LiveItem {
    LiveItem {
        id: id.into(),
        source: LiveSourceId::Github,
        url: format!("https://github.com/i098/ria/pull/{number}"),
        title: title.into(),
        subtitle: format!("i098/ria #{number}"),
        updated_at: Number(now_ms() - number * 1000.0),
        section: Some(section),
        pr: Some(PullRequestInfo {
            number: Number(number),
            repo: "i098/ria".into(),
            author: "i098".into(),
            head_ref: format!("fm/{id}"),
            base_ref: "main".into(),
            mergeable: PullRequestInfoMergeable::Mergeable,
            ..PullRequestInfo::default()
        }),
        ..LiveItem::default()
    }
}

fn with_pr(mut item: LiveItem, change: impl FnOnce(&mut PullRequestInfo)) -> LiveItem {
    if let Some(pr) = item.pr.as_mut() {
        change(pr);
    }
    item
}

/// The sample pull requests: one of each trailing badge, a draft, and enough review requests to page.
pub fn sample_pull_requests() -> Vec<LiveItem> {
    use LiveItemSection::{Authored, Review, Team};
    let mut items = vec![
        with_pr(
            pr("pr-4812", 4812.0, "Port the live folder block", Authored),
            |p| {
                p.checks = vec![check(CheckState::Success)];
            },
        ),
        with_pr(
            pr("pr-4790", 4790.0, "Fix the tab strip scroll", Authored),
            |p| {
                p.checks = vec![check(CheckState::Failure), check(CheckState::Success)];
            },
        ),
        with_pr(
            pr("pr-4777", 4777.0, "Rename the sidebar kit", Authored),
            |p| {
                p.mergeable = PullRequestInfoMergeable::Conflicting;
            },
        ),
        with_pr(
            pr("pr-4760", 4760.0, "Draft: hover card timing", Authored),
            |p| {
                p.draft = true;
                p.checks = vec![check(CheckState::Pending)];
            },
        ),
        with_pr(pr("rv-77", 77.0, "Add the find bar", Review), |p| {
            p.review = Some(PullRequestInfoReview::Approved);
        }),
        with_pr(pr("rv-78", 78.0, "Theme the calendar", Review), |p| {
            p.review = Some(PullRequestInfoReview::ChangesRequested);
        }),
    ];
    for n in 0..8 {
        items.push(pr(
            &format!("rv-{}", 80 + n),
            f64::from(80 + n),
            &format!("Review request {}", n + 1),
            Review,
        ));
    }
    items.push(pr("tm-12", 12.0, "Team: bump Rune", Team));
    items
}

/// A stack of three authored pull requests, out of order so that the rows sort them by position.
pub fn sample_stacks() -> Vec<LiveItem> {
    [("st-3", 3.0), ("st-1", 1.0), ("st-2", 2.0)]
        .into_iter()
        .map(|(id, position)| {
            let title = format!("Sidebar drag part {position}");
            with_pr(
                pr(id, 4900.0 + position, &title, LiveItemSection::Authored),
                |p| {
                    p.stack = Some(PullRequestInfoStack {
                        id: "stack:drag".into(),
                        position: Number(position),
                        size: Number(3.0),
                    });
                },
            )
        })
        .collect()
}

/// Sample document items, for a documents folder.
pub fn sample_documents() -> Vec<LiveItem> {
    [
        (
            "doc-1",
            LiveSourceId::Notion,
            "Ria roadmap",
            "https://www.notion.so/ria-roadmap",
        ),
        (
            "doc-2",
            LiveSourceId::Gdrive,
            "Launch checklist",
            "https://docs.google.com/d/launch",
        ),
        (
            "doc-3",
            LiveSourceId::Confluence,
            "Design review notes",
            "https://ria.atlassian.net/wiki/x",
        ),
    ]
    .into_iter()
    .map(|(id, source, title, url)| LiveItem {
        id: id.into(),
        source,
        url: url.into(),
        title: title.into(),
        doc: Some(DocumentInfo {
            kind: "doc".into(),
            edited_by: Some("Mantra".into()),
            place: None,
        }),
        ..LiveItem::default()
    })
    .collect()
}

/// Sample completed items of the last hours: merged, reviewed and closed.
pub fn sample_completed() -> Vec<CompletedItem> {
    let now = now_ms();
    [
        ("done-1", "Port the find bar", CompletionState::Merged),
        ("done-2", "Review the theme seed", CompletionState::Reviewed),
        ("done-3", "Old drag experiment", CompletionState::Closed),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, title, state))| CompletedItem {
        item: pr(id, 4000.0 + i as f64, title, LiveItemSection::Authored),
        state,
        at: Number(now - (i as f64 + 1.0) * 3_600_000.0),
    })
    .collect()
}

/// A folder error that names a blocked token, for the error states.
pub fn sample_error() -> FolderStatusError {
    FolderStatusError {
        kind: LiveErrorKind::TokenBlocked,
        message: "Blocked by https://github.com/orgs/i098/policies/applications.".into(),
        source: LiveSourceId::Github,
    }
}
