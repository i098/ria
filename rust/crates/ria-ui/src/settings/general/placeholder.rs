// Ported from ardia apps/browser/src/state/settings/updateStatus.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// Also ported from ardia apps/browser/src/state/site/contentBlocking.ts and
// apps/browser/src/state/engines/engineModeCopy.ts at 551d3c13c.

//! What the General pane reads from stores that Ria does not have yet. Each item names the Ardia code that
//! replaces it. Every write changes the in-memory state, so the pane answers the press.
//!
//! - [`GeneralSettings`]: `useSettings` and `updateSettings` (state/browser/hooks, state/settings/actions). It
//!   shares the in-memory settings of the Settings form, so a `SettingToggle` and this pane see one copy.
//! - [`placeholder_default_browser`] and [`placeholder_login_item`]: `defaultBrowser` and `loginItem` of
//!   state/settings/paneData, with `makeDefaultBrowser` and `setLaunchAtLogin`.
//! - [`placeholder_download_settings`]: `downloadSettings`, `setDownloadsFor` and `downloadFoldersDiffer` of
//!   state/downloads.
//! - [`SyncSource`]: the sync engine of state/sync/engine and its folder of state/sync/folderMove.
//! - [`UpdaterSource`]: `updater` of state/settings/paneData and `setUpdaterPrefs`, `checkForUpdates`;
//!   [`check_now_control`] and [`switch_check_line`] are updateStatus.ts, ported whole.
//! - [`engine_mode_footer`]: engineModeCopy.ts, ported whole; [`placeholder_switching`] stands for `useEngineMode`.
//! - [`category_on`] and [`set_blocking_category`]: contentBlocking.ts, ported whole.
//! - [`platform`]: `PLATFORM_FEATURES` with the gates of this pane, so a proof render can turn one off.
//! - [`apply_setup_code`]: `applySetupCode` of state/presets/actions; it checks the prefix and the length only.
//!
//! `RIA_GENERAL_STATE` seeds the placeholders once, for a proof render: a comma list of `dark`, `light`,
//! `sync-on`, `locked`, `has-data`, `no-icloud`, `joining`, `sync-unavailable`, `sync-error`, `default`,
//! `approval`, `managed`, `switching`, `no-webkit`, `no-blocker`, `no-sync`, `no-updater`, `not-configured` and
//! `checking`. The sheet scenes (`engines`, `kit`, `phrase-error`, `words`, `stop`, `delete`) are read in
//! `mod.rs`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use ria_state::kernel::Number;
use ria_state::settings::{Settings, SettingsAppearance, SettingsEngineMode, SettingsPageEngine};
use ria_state::shared::platform_features::{PLATFORM_FEATURES, PlatformFeatures};
use ria_state::sync::{
    DeviceKind, RemoteProfile, RemoteProfileColor, RemoteProfileSharesWith, StateTypes, SyncStatus,
    SyncedDevice,
};

use crate::settings::filter_lists::placeholder::{
    ContentBlockerSource, ContentBlockerState, FilterListCategory, WriteResult,
};
use crate::settings::form::placeholder::{
    placeholder_profiles, placeholder_settings, update_placeholder_settings,
};

/// The scene tokens of `RIA_GENERAL_STATE`.
pub fn scene() -> Vec<String> {
    std::env::var("RIA_GENERAL_STATE")
        .unwrap_or_default()
        .split(',')
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect()
}

fn has(token: &str) -> bool {
    scene().iter().any(|t| t == token)
}

/// The wall clock in milliseconds since 1970, as `Date.now()`.
pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

/// `PLATFORM_FEATURES` with the gates of the pane (General.tsx:45-48) that a proof render can turn off.
pub fn platform() -> PlatformFeatures {
    let mut f = PLATFORM_FEATURES;
    f.web_kit &= !has("no-webkit");
    f.content_blocker &= !has("no-blocker");
    f.sync &= !has("no-sync");
    f
}

// --- Settings -----------------------------------------------------------------------------------------------

/// The settings the pane reads and writes: restore session, the five warn-before flags, separate download
/// folders, the default profile and the engine mode.
pub trait GeneralSettings {
    fn settings(&self) -> Settings;
    fn update(&self, change: &mut dyn FnMut(&mut Settings));
}

/// The in-memory settings of the Settings form.
pub struct PlaceholderGeneral;

impl GeneralSettings for PlaceholderGeneral {
    fn settings(&self) -> Settings {
        seed_once();
        placeholder_settings()
    }
    fn update(&self, change: &mut dyn FnMut(&mut Settings)) {
        seed_once();
        update_placeholder_settings(change);
    }
}

/// `useSettings` through the pane's source.
pub fn general_settings() -> Settings {
    PlaceholderGeneral.settings()
}

/// `updateSettings` through the pane's source.
pub fn update_settings(change: impl FnOnce(&mut Settings)) {
    let mut change = Some(change);
    PlaceholderGeneral.update(&mut |s| {
        if let Some(change) = change.take() {
            change(s);
        }
    });
}

thread_local! {
    static SEEDED: Cell<bool> = const { Cell::new(false) };
    static DEFAULT_BROWSER: Cell<Option<bool>> = const { Cell::new(Some(false)) };
    static LOGIN: Cell<LoginItem> = const { Cell::new(LoginItem::NotRegistered) };
    static DOWNLOADS: RefCell<HashMap<String, DownloadSettings>> = RefCell::new(HashMap::new());
    static SYNC: RefCell<PlaceholderSync> = RefCell::new(PlaceholderSync::default());
    static UPDATER: RefCell<PlaceholderUpdater> = RefCell::new(PlaceholderUpdater::default());
}

/// Apply `RIA_GENERAL_STATE` once.
fn seed_once() {
    if SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let tokens = scene();
    let on = |t: &str| tokens.iter().any(|x| x == t);
    update_placeholder_settings(|s| {
        if on("dark") {
            s.appearance = SettingsAppearance::Dark;
        }
        if on("light") {
            s.appearance = SettingsAppearance::Light;
        }
    });
    if on("default") {
        DEFAULT_BROWSER.with(|d| d.set(Some(true)));
    }
    if on("approval") {
        LOGIN.with(|l| l.set(LoginItem::RequiresApproval));
    }
    SYNC.with(|s| s.borrow_mut().seed(&on));
    UPDATER.with(|u| u.borrow_mut().seed(&on));
}

// --- Default browser and login item -------------------------------------------------------------------------

/// `defaultBrowser` (paneData): whether Ria is the default browser, `None` when unknown.
pub fn placeholder_default_browser() -> Option<bool> {
    seed_once();
    DEFAULT_BROWSER.with(Cell::get)
}

/// `makeDefaultBrowser`: the placeholder becomes the default at once.
pub fn make_default_browser() {
    DEFAULT_BROWSER.with(|d| d.set(Some(true)));
}

/// `LoginItemStatus` of the platform's login item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginItem {
    Enabled,
    RequiresApproval,
    NotRegistered,
    NotFound,
}

/// `loginItem` (paneData).
pub fn placeholder_login_item() -> LoginItem {
    seed_once();
    LOGIN.with(Cell::get)
}

/// `setLaunchAtLogin`.
pub fn set_launch_at_login(on: bool) {
    LOGIN.with(|l| {
        l.set(if on {
            LoginItem::Enabled
        } else {
            LoginItem::NotRegistered
        })
    });
}

// --- Downloads ----------------------------------------------------------------------------------------------

/// `DownloadSettings` (state/downloads/actions.ts).
#[derive(Clone, Debug, PartialEq)]
pub struct DownloadSettings {
    pub folder: String,
    pub ask_where_to_save: bool,
    pub managed: bool,
}

/// `downloadSettings(profile)`: the folder, ask-where and whether the organization sets them.
pub fn placeholder_download_settings(profile: &str) -> Option<DownloadSettings> {
    let managed = has("managed");
    Some(DOWNLOADS.with(|d| {
        d.borrow_mut()
            .entry(profile.to_owned())
            .or_insert_with(|| DownloadSettings {
                folder: "/Users/you/Downloads".to_owned(),
                ask_where_to_save: false,
                managed,
            })
            .clone()
    }))
}

/// `setDownloadsFor`: write the folder and ask-where of each target profile.
pub fn set_downloads_for(
    folder: Option<&str>,
    ask_where_to_save: Option<bool>,
    targets: &[String],
) {
    for profile in targets {
        let mut current = placeholder_download_settings(profile).expect("placeholder always loads");
        if let Some(folder) = folder {
            current.folder = folder.to_owned();
        }
        if let Some(ask) = ask_where_to_save {
            current.ask_where_to_save = ask;
        }
        DOWNLOADS.with(|d| d.borrow_mut().insert(profile.clone(), current));
    }
}

/// `downloadFoldersDiffer`: the profiles do not all have the same folder and ask-where.
pub fn download_folders_differ(profiles: &[String]) -> bool {
    let all: Vec<_> = profiles
        .iter()
        .filter_map(|p| placeholder_download_settings(p))
        .map(|d| (d.folder, d.ask_where_to_save))
        .collect();
    all.windows(2).any(|w| w[0] != w[1])
}

/// Every profile id: the given one first, then the placeholder profiles (`everyProfile`, General.tsx:142).
pub fn every_profile(profile: &str) -> Vec<String> {
    let mut all = vec![profile.to_owned()];
    for p in placeholder_profiles() {
        if !all.iter().any(|x| x == p.id) {
            all.push(p.id.to_owned());
        }
    }
    all
}

// --- Content blocking ---------------------------------------------------------------------------------------

/// `categoryOn` (contentBlocking.ts:9).
pub fn category_on(s: &ContentBlockerState, category: FilterListCategory) -> bool {
    s.enabled && s.lists.iter().any(|l| l.category == category && l.enabled)
}

/// `setBlockingCategory` (contentBlocking.ts:17-23): on turns on the usual lists of the category (the default
/// ones, else EasyList and Fanboy, else all); off turns off the ones that are on. Then the blocker is on when a
/// list is on.
pub fn set_blocking_category(
    src: &mut dyn ContentBlockerSource,
    s: &ContentBlockerState,
    category: FilterListCategory,
    on: bool,
) -> WriteResult {
    let lists: Vec<_> = s.lists.iter().filter(|l| l.category == category).collect();
    let usual: Vec<_> = lists
        .iter()
        .filter(|l| l.default_on || l.enabled)
        .copied()
        .collect();
    let starters = if usual.is_empty() {
        lists
            .iter()
            .filter(|l| l.id.contains("easylist") || l.id.contains("fanboy"))
            .copied()
            .collect()
    } else {
        usual
    };
    let pick = if starters.is_empty() {
        &lists
    } else {
        &starters
    };
    let changed: Vec<String> = if on {
        pick.iter().map(|l| l.id.clone()).collect()
    } else {
        lists
            .iter()
            .filter(|l| l.enabled)
            .map(|l| l.id.clone())
            .collect()
    };
    for id in &changed {
        src.set_list_enabled(id, on)?;
    }
    let any_on = s.lists.iter().any(|l| {
        if changed.contains(&l.id) {
            on
        } else {
            s.enabled && l.enabled
        }
    });
    if any_on != s.enabled {
        src.set_enabled(any_on)?;
    }
    Ok(())
}

// --- Web engine ---------------------------------------------------------------------------------------------

/// `useEngineMode().switching`: an engine switch runs.
pub fn placeholder_switching() -> bool {
    has("switching")
}

/// `ENGINE_NAMES` (state/engines/engines.ts:11).
pub fn engine_name(engine: SettingsPageEngine) -> &'static str {
    match engine {
        SettingsPageEngine::Chromium => "Chromium",
        SettingsPageEngine::Webkit => "WebKit",
    }
}

/// `engineModeFooter` (engineModeCopy.ts:5-11).
pub fn engine_mode_footer(
    mode: SettingsEngineMode,
    switching: bool,
    default_engine: SettingsPageEngine,
    streaming_in_web_kit: bool,
) -> String {
    if switching {
        return "Switching…".to_owned();
    }
    match mode {
        SettingsEngineMode::Chromium => {
            "Every page opens in Chromium. Netflix and other sites with protected video won't play.".to_owned()
        }
        SettingsEngineMode::Webkit => "Pages open in WebKit, without extensions. Extension pages and the Chrome Web Store still open in Chromium.".to_owned(),
        SettingsEngineMode::Automatic => {
            let opens = format!("Most pages open in {}.", engine_name(default_engine));
            if streaming_in_web_kit && default_engine == SettingsPageEngine::Chromium {
                format!("{opens} Streaming sites open in WebKit to play protected video.")
            } else {
                opens
            }
        }
    }
}

/// `getPasskeyAccess().entitled`: whether WebKit pages can use passkeys.
pub fn placeholder_passkey_entitled() -> bool {
    false
}

// --- Setup code ---------------------------------------------------------------------------------------------

/// `SETUP_CODE_PREFIX` (state/presets/setupCode.ts:8).
pub const SETUP_CODE_PREFIX: &str = "ria1-";

/// `applySetupCode`: the lines of what the code applied, or the error. The placeholder checks only the prefix and
/// the length (`SETUP_CODE_ERRORS`, setupCode.ts:81-87).
pub fn apply_setup_code(code: &str) -> Result<Vec<String>, String> {
    let code = code.trim();
    if code.is_empty() {
        return Err("Paste a setup code first.".to_owned());
    }
    let Some(body) = code.strip_prefix(SETUP_CODE_PREFIX) else {
        return Err(format!(
            "That doesn't look like a setup code. It starts with {SETUP_CODE_PREFIX}"
        ));
    };
    if body.len() < 4 {
        return Err(
            "That code looks cut off or mistyped. Copy it again from ardia.dev.".to_owned(),
        );
    }
    update_settings(|s| s.restore_session = true);
    Ok(vec![
        "Tabs in the sidebar".to_owned(),
        "Plum theme".to_owned(),
    ])
}

// --- Sync ---------------------------------------------------------------------------------------------------

/// `FolderInfo` (platform/sync.ts): the sync folder and what it holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderInfo {
    pub path: String,
    pub default_path: String,
    pub in_icloud: bool,
    pub icloud_available: bool,
    pub has_sync_data: bool,
    pub exists: bool,
}

/// The sync link and `syncTabs` of one local profile.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncedProfile {
    pub id: String,
    pub enabled: bool,
    pub sync_tabs: bool,
}

/// The fields of the sync store the pane reads.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncState {
    pub enabled: bool,
    pub status: SyncStatus,
    /// The folder the user chose, `None` for the default.
    pub folder: Option<String>,
    pub info: Option<FolderInfo>,
    pub last_synced_at: Option<f64>,
    pub pending: u32,
    pub error: Option<String>,
    pub types: StateTypes,
    pub profiles: Vec<SyncedProfile>,
    pub devices: Vec<SyncedDevice>,
    pub remote_profiles: Vec<RemoteProfile>,
    pub joining: bool,
}

/// The error of `enterRecoveryPhrase` (state/sync/engine).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhraseError {
    WordCount,
    UnknownWord(String),
    Checksum,
    Mismatch,
    NoData,
    Keychain,
    Unavailable,
}

/// `FolderMoveResult` (state/sync/folderMove.ts:10-13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderMoveResult {
    Moved,
    Joined,
    Same,
    OtherData,
    Nested,
    Arriving,
    Unreadable,
    NotWritable,
    Busy,
    Locked,
    Failed(String),
}

/// The sync engine.
pub trait SyncSource {
    fn state(&self) -> SyncState;
    /// `turnOnSync`: the error text, if it failed.
    fn turn_on(&mut self, path: &str) -> Result<(), String>;
    fn enter_recovery_phrase(&mut self, path: &str, phrase: &str) -> Result<(), PhraseError>;
    fn stop(&mut self, delete_data: bool);
    fn set_type_synced(&mut self, id: &str, on: bool);
    fn set_open_tabs_synced(&mut self, profile: &str, on: bool);
    fn sync_now(&mut self);
    /// `setSyncFolder` / `chooseSyncFolder` after the pick.
    fn set_folder(&mut self, path: &str);
    fn move_folder(&mut self, path: &str) -> FolderMoveResult;
    fn remove_device(&mut self, id: &str);
    fn add_remote_profile(&mut self, id: &str);
    fn remove_remote_profile(&mut self, id: &str);
    fn recovery_words(&self) -> Vec<String>;
    /// `revealSyncFolder` (state/sync/recoveryKit): show the folder in the file manager.
    fn reveal_folder(&mut self, path: &str);
}

const ICLOUD: &str = "/Users/you/Library/Mobile Documents/com~apple~CloudDocs";

fn folder_info(path: &str, has_data: bool, icloud: bool) -> FolderInfo {
    FolderInfo {
        path: path.to_owned(),
        default_path: format!("{ICLOUD}/Ria Sync"),
        in_icloud: path.contains("com~apple~CloudDocs"),
        icloud_available: icloud,
        has_sync_data: has_data,
        exists: true,
    }
}

/// The in-memory sync engine.
#[derive(Clone, Debug)]
pub struct PlaceholderSync {
    state: SyncState,
}

impl Default for PlaceholderSync {
    fn default() -> Self {
        PlaceholderSync {
            state: SyncState {
                enabled: false,
                status: SyncStatus::Off,
                folder: None,
                info: Some(folder_info(&format!("{ICLOUD}/Ria Sync"), false, true)),
                last_synced_at: None,
                pending: 0,
                error: None,
                types: StateTypes {
                    tabs: true,
                    settings: true,
                    bookmarks: true,
                    history: true,
                    extensions: true,
                    pinned: true,
                    passwords: true,
                },
                profiles: placeholder_profiles()
                    .iter()
                    .map(|p| SyncedProfile {
                        id: p.id.to_owned(),
                        enabled: true,
                        sync_tabs: p.id == "p-1",
                    })
                    .collect(),
                devices: Vec::new(),
                remote_profiles: Vec::new(),
                joining: false,
            },
        }
    }
}

impl PlaceholderSync {
    fn seed(&mut self, on: &dyn Fn(&str) -> bool) {
        let s = &mut self.state;
        if on("sync-unavailable") {
            s.status = SyncStatus::Unavailable;
            return;
        }
        if on("has-data") || on("no-icloud") {
            let info = s.info.as_mut().expect("seeded with a folder");
            info.has_sync_data = on("has-data");
            info.icloud_available = !on("no-icloud");
        }
        if on("sync-on") || on("locked") || on("joining") {
            self.join();
            let s = &mut self.state;
            if on("locked") {
                s.status = SyncStatus::Locked;
            }
            if on("joining") {
                s.joining = true;
                s.pending = 3;
                s.remote_profiles.clear();
            }
            if on("sync-error") {
                s.status = SyncStatus::Stalled;
                s.error = Some("The sync folder is out of space.".to_owned());
            }
        }
    }

    fn join(&mut self) {
        let s = &mut self.state;
        s.enabled = true;
        s.status = SyncStatus::Updated;
        s.last_synced_at = Some(now_ms() - 120_000.0);
        s.devices = placeholder_devices();
        s.remote_profiles = placeholder_remote_profiles();
        if let Some(info) = s.info.as_mut() {
            info.has_sync_data = true;
        }
    }
}

impl SyncSource for PlaceholderSync {
    fn state(&self) -> SyncState {
        self.state.clone()
    }
    fn turn_on(&mut self, path: &str) -> Result<(), String> {
        self.set_folder(path);
        let s = &mut self.state;
        s.enabled = true;
        s.status = SyncStatus::Updated;
        s.last_synced_at = Some(now_ms());
        s.devices = placeholder_devices()
            .into_iter()
            .filter(|d| d.current)
            .collect();
        Ok(())
    }
    fn enter_recovery_phrase(&mut self, path: &str, phrase: &str) -> Result<(), PhraseError> {
        let words = phrase_words(phrase);
        if words.len() != WORDS {
            return Err(PhraseError::WordCount);
        }
        let known = placeholder_recovery_words();
        if let Some(bad) = words.iter().find(|w| !known.contains(w)) {
            return Err(PhraseError::UnknownWord(bad.clone()));
        }
        if words != known {
            return Err(PhraseError::Checksum);
        }
        self.set_folder(path);
        self.join();
        Ok(())
    }
    fn stop(&mut self, delete_data: bool) {
        let s = &mut self.state;
        s.enabled = false;
        s.status = SyncStatus::Off;
        s.devices.clear();
        s.remote_profiles.clear();
        s.joining = false;
        if let Some(info) = s.info.as_mut() {
            info.has_sync_data = !delete_data;
        }
    }
    fn set_type_synced(&mut self, id: &str, on: bool) {
        let t = &mut self.state.types;
        let field = match id {
            "bookmarks" => &mut t.bookmarks,
            "history" => &mut t.history,
            "tabs" => &mut t.tabs,
            "pinned" => &mut t.pinned,
            "passwords" => &mut t.passwords,
            "extensions" => &mut t.extensions,
            "settings" => &mut t.settings,
            _ => return,
        };
        *field = on;
    }
    fn set_open_tabs_synced(&mut self, profile: &str, on: bool) {
        if let Some(p) = self.state.profiles.iter_mut().find(|p| p.id == profile) {
            p.sync_tabs = on;
        }
    }
    fn sync_now(&mut self) {
        self.state.last_synced_at = Some(now_ms());
        self.state.status = SyncStatus::Updated;
        self.state.error = None;
    }
    fn set_folder(&mut self, path: &str) {
        let s = &mut self.state;
        let icloud = s.info.as_ref().is_none_or(|i| i.icloud_available);
        let has_data = s
            .info
            .as_ref()
            .is_some_and(|i| i.path == path && i.has_sync_data);
        s.folder = Some(path.to_owned());
        s.info = Some(folder_info(path, has_data, icloud));
    }
    fn move_folder(&mut self, path: &str) -> FolderMoveResult {
        let s = &self.state;
        if s.status == SyncStatus::Locked {
            return FolderMoveResult::Locked;
        }
        match &s.info {
            Some(info) if info.path == path => FolderMoveResult::Same,
            Some(info) if path.starts_with(&format!("{}/", info.path)) => FolderMoveResult::Nested,
            _ => {
                self.set_folder(path);
                FolderMoveResult::Moved
            }
        }
    }
    fn remove_device(&mut self, id: &str) {
        self.state.devices.retain(|d| d.id != id);
    }
    fn add_remote_profile(&mut self, id: &str) {
        self.state.remote_profiles.retain(|p| p.sync_id != id);
    }
    fn remove_remote_profile(&mut self, id: &str) {
        self.state.remote_profiles.retain(|p| p.sync_id != id);
    }
    fn recovery_words(&self) -> Vec<String> {
        placeholder_recovery_words()
    }
    /// The placeholder has no file manager: the host's sync engine answers this.
    fn reveal_folder(&mut self, _: &str) {}
}

/// Run `f` on the sync source.
pub fn with_sync<R>(f: impl FnOnce(&mut dyn SyncSource) -> R) -> R {
    seed_once();
    SYNC.with(|s| f(&mut *s.borrow_mut()))
}

/// The number of words of a recovery phrase (`WORDS`, SyncSheets.tsx:27).
pub const WORDS: usize = 24;

/// The words of `text`, as `text.toLowerCase().split(/[^a-z]+/).filter(Boolean)` (SyncSheets.tsx:141).
pub fn phrase_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The recovery phrase of this placeholder sync.
pub fn placeholder_recovery_words() -> Vec<String> {
    [
        "orbit", "velvet", "canyon", "lemon", "harbor", "pixel", "meadow", "violin", "ember",
        "quartz", "tunnel", "saddle", "copper", "glacier", "radish", "falcon", "marble", "thunder",
        "basket", "willow", "anchor", "pepper", "summit", "lantern",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// This Mac and two other devices.
pub fn placeholder_devices() -> Vec<SyncedDevice> {
    let now = now_ms();
    vec![
        SyncedDevice {
            id: "d-1".into(),
            name: "MacBook Pro".into(),
            kind: DeviceKind::Mac,
            receives_tabs: true,
            last_seen: Some(Number(now)),
            current: true,
            version: Some(env!("CARGO_PKG_VERSION").into()),
            os: Some("macOS 26.1".into()),
        },
        SyncedDevice {
            id: "d-2".into(),
            name: "Mac mini".into(),
            kind: DeviceKind::Mac,
            receives_tabs: true,
            last_seen: Some(Number(now - 3.0 * 3_600_000.0)),
            current: false,
            version: Some(env!("CARGO_PKG_VERSION").into()),
            os: Some("macOS 26.0".into()),
        },
        SyncedDevice {
            id: "d-3".into(),
            name: "iPhone 17".into(),
            kind: DeviceKind::Phone,
            receives_tabs: true,
            last_seen: None,
            current: false,
            version: None,
            os: None,
        },
    ]
}

/// Two profiles on the other devices: one free to add, one that waits for the profile it shares data with.
pub fn placeholder_remote_profiles() -> Vec<RemoteProfile> {
    vec![
        RemoteProfile {
            sync_id: "r-1".into(),
            name: "School".into(),
            color: RemoteProfileColor::Green,
            icon: None,
            shares_with: None,
            waiting: None,
            shared_by_others: None,
        },
        RemoteProfile {
            sync_id: "r-2".into(),
            name: "Side Project".into(),
            color: RemoteProfileColor::Orange,
            icon: None,
            shares_with: Some(RemoteProfileSharesWith {
                name: "School".into(),
                added: false,
            }),
            waiting: None,
            shared_by_others: Some(true),
        },
    ]
}

// --- Updates ------------------------------------------------------------------------------------------------

/// `UpdateChannel` (platform/app.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateChannel {
    Stable,
    Nightly,
}

impl UpdateChannel {
    pub fn key(self) -> &'static str {
        match self {
            UpdateChannel::Stable => "stable",
            UpdateChannel::Nightly => "nightly",
        }
    }
    /// `CHANNEL_NAMES` (updateStatus.ts:5).
    pub fn name(self) -> &'static str {
        match self {
            UpdateChannel::Stable => "Stable",
            UpdateChannel::Nightly => "Nightly",
        }
    }
}

/// The phase of a channel switch check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchPhase {
    Waiting,
    Checking,
    Found,
    UpToDate,
    NewerThanLatest,
    Failed,
    Downloading,
    Installing,
    Ready,
}

/// `switchCheck` of `UpdaterState`.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchCheck {
    pub phase: SwitchPhase,
    pub channel: UpdateChannel,
    pub version: Option<String>,
}

/// `UpdaterState` when `available` (platform/app.ts).
#[derive(Clone, Debug, PartialEq)]
pub struct UpdaterState {
    pub configured: bool,
    pub version: String,
    pub display_version: Option<String>,
    pub channel: Option<UpdateChannel>,
    pub last_check: Option<f64>,
    pub automatic_checks: bool,
    pub automatic_downloads: bool,
    pub can_check: bool,
    pub session_in_progress: bool,
    pub switch_check: Option<SwitchCheck>,
}

/// The updater.
pub trait UpdaterSource {
    /// `None` when the build has no updater (`available: false`).
    fn state(&self) -> Option<UpdaterState>;
    /// `setUpdaterPrefs`.
    fn set_prefs(&mut self, automatic: Option<bool>, channel: Option<UpdateChannel>);
    /// `checkForUpdates`.
    fn check_for_updates(&mut self);
}

/// The in-memory updater.
#[derive(Clone, Debug)]
pub struct PlaceholderUpdater {
    state: Option<UpdaterState>,
}

impl Default for PlaceholderUpdater {
    fn default() -> Self {
        PlaceholderUpdater {
            state: Some(UpdaterState {
                configured: true,
                version: env!("CARGO_PKG_VERSION").to_owned(),
                display_version: None,
                channel: Some(UpdateChannel::Stable),
                last_check: Some(now_ms() - 5.0 * 3_600_000.0),
                automatic_checks: true,
                automatic_downloads: true,
                can_check: true,
                session_in_progress: false,
                switch_check: None,
            }),
        }
    }
}

impl PlaceholderUpdater {
    fn seed(&mut self, on: &dyn Fn(&str) -> bool) {
        if on("no-updater") {
            self.state = None;
            return;
        }
        let Some(s) = self.state.as_mut() else { return };
        if on("not-configured") {
            s.configured = false;
        }
        if on("checking") {
            s.switch_check = Some(SwitchCheck {
                phase: SwitchPhase::Checking,
                channel: UpdateChannel::Stable,
                version: None,
            });
        }
    }
}

impl UpdaterSource for PlaceholderUpdater {
    fn state(&self) -> Option<UpdaterState> {
        self.state.clone()
    }
    fn set_prefs(&mut self, automatic: Option<bool>, channel: Option<UpdateChannel>) {
        let Some(s) = self.state.as_mut() else { return };
        if let Some(on) = automatic {
            s.automatic_checks = on;
            s.automatic_downloads = on;
        }
        if let Some(channel) = channel {
            s.channel = Some(channel);
            s.switch_check = Some(SwitchCheck {
                phase: SwitchPhase::UpToDate,
                channel,
                version: None,
            });
        }
    }
    fn check_for_updates(&mut self) {
        let Some(s) = self.state.as_mut() else { return };
        s.last_check = Some(now_ms());
        s.switch_check = Some(SwitchCheck {
            phase: SwitchPhase::UpToDate,
            channel: s.channel.unwrap_or(UpdateChannel::Stable),
            version: None,
        });
    }
}

/// Run `f` on the updater.
pub fn with_updater<R>(f: impl FnOnce(&mut dyn UpdaterSource) -> R) -> R {
    seed_once();
    UPDATER.with(|u| f(&mut *u.borrow_mut()))
}

/// `engineVersion().chromiumVersion`.
pub fn placeholder_engine_version() -> Option<String> {
    Some("143.0.7499.40".to_owned())
}

/// `CheckNowControl` (updateStatus.ts:42).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckNowControl {
    pub title: &'static str,
    pub checking: bool,
    pub disabled: bool,
    pub pressable: bool,
}

/// `checkNowControl` (updateStatus.ts:44-53).
pub fn check_now_control(state: Option<&UpdaterState>) -> CheckNowControl {
    let idle = CheckNowControl {
        title: "Check Now",
        checking: false,
        disabled: false,
        pressable: true,
    };
    let Some(state) = state.filter(|s| s.configured) else {
        return idle;
    };
    let control = |title, checking, pressable| CheckNowControl {
        title,
        checking,
        disabled: false,
        pressable,
    };
    match state.switch_check.as_ref().map(|c| c.phase) {
        Some(SwitchPhase::Ready) => control("Restart to Update", false, true),
        Some(SwitchPhase::Downloading | SwitchPhase::Installing) => {
            control("Updating…", true, false)
        }
        Some(SwitchPhase::Waiting | SwitchPhase::Checking) => control("Checking…", true, true),
        _ if !state.can_check && state.session_in_progress => control("Checking…", true, false),
        _ if state.can_check => idle,
        _ => CheckNowControl {
            disabled: true,
            pressable: false,
            ..idle
        },
    }
}

/// The line of a phase that names the version when it is known: downloading, installing or ready.
fn version_line(phase: SwitchPhase, app: &str, version: Option<&str>) -> String {
    match (phase, version) {
        (SwitchPhase::Downloading, Some(v)) => format!("Downloading {app} {v}…"),
        (SwitchPhase::Downloading, None) => "Downloading the update…".to_owned(),
        (SwitchPhase::Installing, Some(v)) => format!("Installing {app} {v}…"),
        (SwitchPhase::Installing, None) => "Installing the update…".to_owned(),
        (_, Some(v)) => format!("{app} {v} is ready. Restart to finish updating."),
        (_, None) => "Restart to finish updating.".to_owned(),
    }
}

/// `switchCheckLine` (updateStatus.ts:55-83).
pub fn switch_check_line(state: Option<&UpdaterState>, app: &str) -> Option<String> {
    let state = state?;
    let check = state.switch_check.as_ref()?;
    let name = check.channel.name();
    let current = state.display_version.as_deref().unwrap_or(&state.version);
    let version = check.version.as_deref();
    Some(match check.phase {
        SwitchPhase::Waiting => format!("Checking {name} once the current update finishes…"),
        SwitchPhase::Checking => format!("Checking {name}…"),
        SwitchPhase::Found => match version {
            Some(v) => format!("{app} {v} is available on {name}."),
            None => format!("An update is available on {name}."),
        },
        SwitchPhase::UpToDate => format!("You're up to date on {name}."),
        SwitchPhase::NewerThanLatest if check.channel == UpdateChannel::Stable => format!(
            "{current} is newer than the latest Stable, so {app} stays on it until a newer Stable ships."
        ),
        SwitchPhase::NewerThanLatest => format!("You're up to date on {name}."),
        SwitchPhase::Failed => format!("Couldn't check {name}. Try Check Now."),
        phase => version_line(phase, app, version),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phrase_counts_letters_only_and_checks_each_word() {
        assert_eq!(
            phrase_words("Orbit, velvet\n canyon"),
            ["orbit", "velvet", "canyon"]
        );
        let mut sync = PlaceholderSync::default();
        let words = placeholder_recovery_words();
        let mut wrong = words.clone();
        wrong.swap(0, 1);
        assert_eq!(
            sync.enter_recovery_phrase("/x", "orbit"),
            Err(PhraseError::WordCount)
        );
        let mut unknown = words.clone();
        unknown[3] = "zzz".into();
        assert_eq!(
            sync.enter_recovery_phrase("/x", &unknown.join(" ")),
            Err(PhraseError::UnknownWord("zzz".into()))
        );
        assert_eq!(
            sync.enter_recovery_phrase("/x", &wrong.join(" ")),
            Err(PhraseError::Checksum)
        );
        assert_eq!(sync.enter_recovery_phrase("/x", &words.join(" ")), Ok(()));
        assert!(sync.state().enabled);
    }

    #[test]
    fn check_now_follows_the_switch_phase() {
        let mut state = PlaceholderUpdater::default().state.unwrap();
        assert_eq!(check_now_control(Some(&state)).title, "Check Now");
        state.switch_check = Some(SwitchCheck {
            phase: SwitchPhase::Downloading,
            channel: UpdateChannel::Nightly,
            version: Some("2.0".into()),
        });
        let c = check_now_control(Some(&state));
        assert!(c.checking && !c.pressable);
        assert_eq!(
            switch_check_line(Some(&state), "Ria").unwrap(),
            "Downloading Ria 2.0…"
        );
        state.can_check = false;
        state.switch_check = None;
        assert!(check_now_control(Some(&state)).disabled);
    }

    #[test]
    fn engine_footer_names_the_default_engine() {
        assert_eq!(
            engine_mode_footer(
                SettingsEngineMode::Automatic,
                false,
                SettingsPageEngine::Chromium,
                true
            ),
            "Most pages open in Chromium. Streaming sites open in WebKit to play protected video."
        );
        assert_eq!(
            engine_mode_footer(
                SettingsEngineMode::Webkit,
                true,
                SettingsPageEngine::Chromium,
                true
            ),
            "Switching…"
        );
    }
}
