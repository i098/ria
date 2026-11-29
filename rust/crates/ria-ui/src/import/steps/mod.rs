// Ported from ardia apps/browser/src/state/import/flow.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The choose, profiles, unlock, progress and done steps of the import window, their fixture transitions and their
//! placeholder data.
//!
//! Changes from Ardia:
//! - The transitions stand in for `state/import/flow`, `runImport`, `fileImports`, `searchEngine`,
//!   `listedExtensions` and `bookmarkGroups`. They change the placeholder flow of `window::model` only: they read no
//!   credential, no keychain item and no file, and open no store page. Each appends its Ardia name to the log.
//! - The import store moves each kind on by itself. Here [`advance_progress`] moves the next kind on once a stage
//!   has shown for [`STAGE`] (A-264), and the done step follows after `importMotion.doneDelay`.
//! - `RIA_IMPORT_STEP` names a sample state for the proof, and a dev row selects one in debug builds.

pub mod choose;
pub mod done_step;
pub mod extension_listing;
pub mod profiles_step;
pub mod progress_step;
pub mod rows;
pub mod unlock_step;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use rune::{Cx, El, col, row};

use crate::host::Host;
use crate::import::window::model::{
    self, BrowserFamily, BrowserProfile, BrowserSource, ImportFixture, ImportKind, SpaceSummary,
    flow, update,
};
use crate::import::window::tokens::import_motion::DONE_DELAY;
use crate::ui::controls::Pill;
use crate::ui::primitives::Text;
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_core::identity::telemetry_wire::Json;
use ria_state::import::{
    EngineNotice, ExtensionListing, ExtensionTarget, FoundExtensions, ImportCounts, ImportFailure,
    ImportStep, ImportStepProgressStatusValue as KindStatus, LeftOutExtension, ListedExtension,
};
use ria_state::kernel::Number;
use ria_state::shared::plugin_rows::json_value;

/// `ENCRYPTED_KINDS` (flow.ts:41).
const ENCRYPTED_KINDS: [ImportKind; 3] = [
    ImportKind::Passwords,
    ImportKind::Cookies,
    ImportKind::Autofill,
];
/// `DIA_SIDEBAR_KINDS` (flow.ts:43).
const DIA_SIDEBAR_KINDS: [ImportKind; 3] = [
    ImportKind::Tabs,
    ImportKind::PinnedTabs,
    ImportKind::Favorites,
];
/// How long one kind shows as active before the placeholder moves it on.
pub const STAGE: Duration = Duration::from_millis(600);

thread_local! {
    static UNLOCKED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static ARC_HOLDERS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ONBOARDING: Cell<bool> = const { Cell::new(false) };
    static DUE: Cell<Option<Instant>> = const { Cell::new(None) };
    static NAMED: Cell<bool> = const { Cell::new(false) };
}

/// The steps of this module (`STEPS`, ImportWindow.tsx:29-38): the body and the footer of the flow's step.
pub fn slots<S: 'static>(flow: &ImportFixture) -> (El, Option<El>) {
    match &flow.step {
        ImportStep::Choose { .. } => (choose::body::<S>(flow), Some(choose::footer::<S>(flow))),
        ImportStep::Profiles => (
            profiles_step::body::<S>(flow),
            Some(profiles_step::footer::<S>(flow)),
        ),
        ImportStep::Unlock { .. } => (
            unlock_step::body(flow),
            Some(unlock_step::footer::<S>(flow)),
        ),
        ImportStep::Progress { status, .. } => {
            let stage = status
                .values()
                .filter(|s| **s != KindStatus::Pending)
                .count();
            let body = col()
                .key(format!("import-progress-{stage}"))
                .w_full()
                .child(progress_step::body(flow))
                .on_visible(|_: &mut S, shown, tx| {
                    if shown {
                        tx.wake_after(STAGE);
                    }
                });
            (body, Some(progress_step::footer::<S>()))
        }
        ImportStep::Done { .. } => (
            done_step::body::<S>(flow),
            Some(done_step::footer::<S>(flow)),
        ),
        _ => (col(), None),
    }
}

/// The screen of the steps. The window gives this view its body slot only, so the footer of the step closes the
/// body here; in debug builds the sample states of [`StepState`] follow it.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    name_once();
    tick();
    let flow = flow();
    let (body, footer) = slots::<S>(&flow);
    col()
        .w_full()
        .child(body)
        .children(footer.map(|f| f.mt(space::XXL)))
        .children(dev_row::<S>())
}

// ---- Fixture transitions ----------------------------------------------------------------------------------------

fn logged(f: &mut ImportFixture, action: &str) {
    f.log.push(action.to_owned());
}

/// `importsBySpaces` (flow.ts:69).
pub fn imports_by_spaces(source: Option<&BrowserSource>) -> bool {
    source.is_some_and(|s| s.sidebar.is_some())
}

/// One space of `spacesOf`, with the profile that holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceSpace {
    pub space: SpaceSummary,
    pub profile_id: String,
}

/// `spacesOf` (flow.ts:70-71).
pub fn spaces_of(source: &BrowserSource) -> Vec<SourceSpace> {
    source
        .profiles
        .iter()
        .flat_map(|p| {
            p.spaces.iter().flatten().map(|s| SourceSpace {
                space: s.clone(),
                profile_id: p.id.clone(),
            })
        })
        .collect()
}

/// `spacelessProfiles` (flow.ts:72).
pub fn spaceless_profiles(source: &BrowserSource) -> Vec<&BrowserProfile> {
    source
        .profiles
        .iter()
        .filter(|p| p.spaces.as_ref().is_none_or(Vec::is_empty))
        .collect()
}

fn toggled(list: &mut Vec<String>, id: &str, on: bool) {
    list.retain(|x| x != id);
    if on {
        list.push(id.to_owned());
    }
}

/// `toggleImportKind` (flow.ts:121-126).
pub fn toggle_kind(kind: ImportKind, on: bool) {
    update(|f| {
        logged(f, "toggleImportKind");
        f.kinds.retain(|k| *k != kind);
        if on {
            f.kinds.push(kind);
        }
    });
}

/// `toggleImportSpace` (flow.ts:130).
pub fn toggle_import_space(id: &str, on: bool) {
    update(|f| {
        logged(f, "toggleImportSpace");
        toggled(&mut f.spaces, id, on);
    });
}

/// `toggleSourceProfile` (flow.ts:129).
pub fn toggle_source_profile(id: &str, on: bool) {
    update(|f| {
        logged(f, "toggleSourceProfile");
        toggled(&mut f.source_profiles, id, on);
    });
}

/// The steps `backTo` returns to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackTo {
    Choose,
    Profiles,
}

/// `backTo` (flow.ts:133).
pub fn back_to(to: BackTo) {
    match to {
        BackTo::Choose => model::back_to_choose(),
        BackTo::Profiles => update(|f| {
            logged(f, "backTo");
            f.step = ImportStep::Profiles;
        }),
    }
}

/// `cancelImport` (flow.ts:135): the window closes.
pub fn cancel_import() {
    model::close_import();
}

/// `continueImport` (runImport.ts:39-52): access and export first, then the profiles of a source that has several,
/// then the unlock of a locked keychain, then the import.
pub fn continue_import() {
    let f = flow();
    let Some(source) = f.source.clone() else {
        return;
    };
    let choosing = matches!(f.step, ImportStep::Choose { .. });
    if choosing && (source.needs_full_disk_access || source.requires_export) {
        return model::continue_import();
    }
    if choosing
        && (source.profiles.len() > 1
            || (imports_by_spaces(Some(&source)) && spaces_of(&source).len() > 1))
    {
        return update(|f| {
            logged(f, "continueImport");
            f.step = ImportStep::Profiles;
        });
    }
    let has = |k: &ImportKind| f.kinds.contains(k);
    let sidebar_kinds = DIA_SIDEBAR_KINDS.iter().any(has);
    let encrypted_tabs = source.profiles.iter().any(|p| {
        f.source_profiles.contains(&p.id)
            && p.tabs_need_key
            && (has(&ImportKind::Tabs) || (p.dia_sidebar && sidebar_kinds))
    });
    let unlocked = UNLOCKED.with(|u| u.borrow().contains(&source.id));
    let locked =
        (encrypted_tabs || ENCRYPTED_KINDS.iter().any(has)) && source.needs_keychain && !unlocked;
    if (choosing || f.step == ImportStep::Profiles) && locked {
        return update(|f| {
            logged(f, "continueImport");
            f.step = ImportStep::Unlock {
                unlocking: false,
                error: None,
            };
        });
    }
    run_import(f.kinds.clone());
}

/// `unlockAndImport` (runImport.ts:54-67). The placeholder reads no keychain item: macOS allows it at once.
pub fn unlock_and_import() {
    let Some(id) = flow().source.map(|s| s.id) else {
        return;
    };
    update(|f| logged(f, "unlockAndImport"));
    UNLOCKED.with(|u| u.borrow_mut().insert(id));
    run_import(flow().kinds);
}

/// `skipEncryptedData` (runImport.ts:69-75).
pub fn skip_encrypted_data() {
    let mut kinds = flow().kinds;
    kinds.retain(|k| !matches!(k, ImportKind::Passwords | ImportKind::Cookies));
    update(|f| {
        logged(f, "skipEncryptedData");
        f.kinds = kinds.clone();
    });
    run_import(kinds);
}

/// `runImport` → `startProgress` (flow.ts:160): the first kind active, the others pending.
fn run_import(kinds: Vec<ImportKind>) {
    update(|f| {
        logged(f, "runImport");
        let preparing = f.source_profiles.len().max(1) as f64;
        f.step = staged(&kinds, preparing);
    });
    DUE.set(None);
}

fn staged(kinds: &[ImportKind], preparing: f64) -> ImportStep {
    let ordered = model::KINDS.iter().filter(|k| kinds.contains(&k.kind));
    ImportStep::Progress {
        status: ordered
            .enumerate()
            .map(|(i, k)| {
                let s = if i == 0 {
                    KindStatus::Active
                } else {
                    KindStatus::Pending
                };
                (k.kind.id().to_owned(), s)
            })
            .collect::<HashMap<_, _>>(),
        preparing: Number(preparing),
    }
}

/// `updateStatus` (flow.ts:155-158): the active kind is done and the next pending kind is active; with none left the
/// done step shows the results of the kinds.
pub fn advance_progress() {
    update(|f| {
        let ImportStep::Progress { status, .. } = &mut f.step else {
            return;
        };
        let order: Vec<&str> = model::KINDS
            .iter()
            .map(|k| k.kind.id())
            .filter(|id| status.contains_key(*id))
            .collect();
        if let Some(active) = order.iter().find(|id| status[**id] == KindStatus::Active) {
            status.insert((*active).to_owned(), KindStatus::Done);
            if let Some(next) = order.iter().find(|id| status[**id] == KindStatus::Pending) {
                status.insert((*next).to_owned(), KindStatus::Active);
            }
            return;
        }
        let done: Vec<&str> = order
            .iter()
            .copied()
            .filter(|id| status[*id] == KindStatus::Done)
            .collect();
        let family = f.source.as_ref().map(|s| s.family);
        f.step = results_of(&done, family);
        if family == Some(BrowserFamily::Arc) {
            ARC_HOLDERS.with(|h| *h.borrow_mut() = sample_arc_folder_holders());
        }
    });
}

/// Moves the progress on when its stage has shown long enough. The view calls it on each draw.
// shortcut: the clock is the view's wall clock, not the store's import; when `state/import/runImport` lands it moves
// the kinds itself and this goes.
fn tick() {
    let f = flow();
    let ImportStep::Progress { status, .. } = &f.step else {
        DUE.set(None);
        return;
    };
    let finished = status
        .values()
        .all(|s| *s != KindStatus::Active && *s != KindStatus::Pending);
    let wait = if finished {
        Duration::from_millis(DONE_DELAY as u64)
    } else {
        STAGE
    };
    let now = Instant::now();
    match DUE.get() {
        None => DUE.set(Some(now + wait)),
        Some(due) if now >= due => {
            DUE.set(None);
            advance_progress();
        }
        Some(_) => {}
    }
}

/// `importBookmarksHtml` (fileImports.ts:56-70). The placeholder reads no file: an `.html` or `.htm` path imports
/// 128 bookmarks, and any other path is invalid.
pub fn import_bookmarks_html(path: &str) {
    let html = path.ends_with(".html") || path.ends_with(".htm");
    update(|f| {
        logged(f, "importBookmarksHtml");
        if !html {
            f.step = ImportStep::Choose {
                error: Some("The selected file is invalid. Please try again.".to_owned()),
            };
            return;
        }
        f.source = None;
        f.step = ImportStep::Done {
            counts: ImportCounts {
                bookmarks: Number(128.0),
                ..ImportCounts::default()
            },
            failures: Vec::new(),
            notes: Vec::new(),
            extensions: FoundExtensions::default(),
            search_engine: None,
        };
    });
}

fn done_mut(
    f: &mut ImportFixture,
    action: &str,
    change: impl FnOnce(&mut FoundExtensions, &mut Option<EngineNotice>),
) {
    logged(f, action);
    if let ImportStep::Done {
        extensions,
        search_engine,
        ..
    } = &mut f.step
    {
        change(extensions, search_engine);
    }
}

/// `openFoundExtensions` (flow.ts:148-153): the brief list's pages open, so the button becomes the opened line.
pub fn open_found_extensions() {
    update(|f| done_mut(f, "openFoundExtensions", |e, _| e.opened = true));
}

/// `openListedExtensionsInStore` (`state/import/listedExtensions.ts`).
pub fn open_listed_extensions() {
    update(|f| {
        done_mut(f, "openListedExtensionsInStore", |e, _| {
            if let Some(listing) = &mut e.listing {
                listing.store_opened = true;
            }
        })
    });
}

/// `openExtensionStorePage(profileId, url)` (`state/import/listedExtensions.ts`). The placeholder opens no page.
pub fn open_store_page(profile_id: &str, url: &str) {
    update(|f| logged(f, &format!("openExtensionStorePage {profile_id} {url}")));
}

/// `takeOfferedEngine` (searchEngine.ts:117-126): search uses the engine now, so the offer becomes the in-use line.
pub fn take_offered_engine() {
    update(|f| {
        done_mut(f, "takeOfferedEngine", |_, engine| {
            if let Some(engine) = engine {
                engine.offered = false;
            }
        })
    });
}

/// `allArcHolders` (`state/bookmarks/bookmarkGroups.ts`): the profiles that hold imported Arc folders.
pub fn arc_folder_holders() -> Vec<String> {
    ARC_HOLDERS.with(|h| h.borrow().clone())
}

/// `restoreArcFolders` for each holder (DoneStep.tsx:97-99): the folders become groups, so no holder is left.
pub fn restore_arc_folders() {
    ARC_HOLDERS.with(|h| h.borrow_mut().clear());
    update(|f| logged(f, "restoreArcFolders"));
}

/// `useOnboarding((s) => s.windowId !== null)`: whether the setup window is open.
pub fn onboarding() -> bool {
    ONBOARDING.get()
}

// ---- Placeholder data -------------------------------------------------------------------------------------------

fn text_value(s: &str) -> Json {
    Json::String(s.to_owned())
}

/// An `ImportFailure` of `kind` for `profiles`.
pub fn failure(kind: &str, profiles: &[&str]) -> ImportFailure {
    ImportFailure {
        kind: json_value(&text_value(kind)),
        profiles: profiles.iter().map(|p| (*p).to_owned()).collect(),
    }
}

fn source(id: &str, name: &str, family: BrowserFamily) -> BrowserSource {
    BrowserSource {
        id: id.to_owned(),
        name: name.to_owned(),
        family,
        app_path: None,
        icon_path: None,
        requires_export: false,
        needs_keychain: false,
        needs_full_disk_access: false,
        keychain_service: None,
        profiles: Vec::new(),
        sidebar: None,
        asks_app_for_tabs: false,
    }
}

fn profile(id: &str, name: &str, available: &[ImportKind]) -> BrowserProfile {
    BrowserProfile {
        id: id.to_owned(),
        name: name.to_owned(),
        path: format!("~/Library/Application Support/{name}"),
        available: available.to_vec(),
        ..BrowserProfile::default()
    }
}

fn space_summary(
    id: &str,
    name: &str,
    look: (Option<&str>, Option<&str>),
    counts: (u32, u32),
) -> SpaceSummary {
    SpaceSummary {
        id: id.to_owned(),
        name: name.to_owned(),
        emoji: look.0.map(str::to_owned),
        icon: look.1.map(str::to_owned),
        pinned_count: counts.0,
        tab_count: counts.1,
        ..SpaceSummary::default()
    }
}

/// The source lists of [`sample_import_steps`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceList {
    /// Chrome with two profiles and Firefox.
    Ordinary,
    Arc,
    Zen,
    Dia,
    /// Arc behind Full Disk Access and Safari behind an export.
    Protected,
    Empty,
}

/// `sample_import_steps`: the detected browsers of `list`. Later `listBrowsers` of `state/import/flow` replaces it.
pub fn sample_import_steps(list: SourceList) -> Vec<BrowserSource> {
    use ImportKind::*;
    match list {
        SourceList::Ordinary => {
            let mut chrome = source("chrome", "Google Chrome", BrowserFamily::Chromium);
            chrome.needs_keychain = true;
            chrome.keychain_service = Some("Chrome Safe Storage".to_owned());
            let all = [Bookmarks, History, Passwords, Cookies, Autofill, Tabs];
            let mut person = profile("Default", "Person 1", &all);
            person.is_default = true;
            person.email = Some("sam@example.com".to_owned());
            let mut work = profile("Profile 1", "Work", &all);
            work.color = Some("#5E5CE6".to_owned());
            chrome.profiles = vec![person, work];
            let mut firefox = source("firefox", "Firefox", BrowserFamily::Firefox);
            let mut ff = profile(
                "default-release",
                "default-release",
                &[Bookmarks, History, Passwords, Tabs],
            );
            ff.is_default = true;
            firefox.profiles = vec![ff];
            vec![chrome, firefox]
        }
        SourceList::Arc => {
            let mut arc = source("arc", "Arc", BrowserFamily::Arc);
            arc.sidebar = Some("arc");
            arc.needs_keychain = true;
            arc.keychain_service = Some("Arc Safe Storage".to_owned());
            let mut p = profile(
                "Default",
                "Arc",
                &[
                    Bookmarks, History, Passwords, Spaces, Tabs, PinnedTabs, LinkRules, Archive,
                ],
            );
            p.is_default = true;
            p.spaces = Some(vec![
                space_summary("s-home", "Home", (Some("🏠"), None), (4, 12)),
                space_summary("s-work", "Work", (None, Some("briefcase")), (9, 31)),
                space_summary("s-read", "", (None, None), (0, 3)),
            ]);
            arc.profiles = vec![p];
            vec![arc]
        }
        SourceList::Zen => {
            let mut zen = source("zen", "Zen", BrowserFamily::Firefox);
            zen.sidebar = Some("zen");
            let mut main = profile("main", "Main", &[Bookmarks, History, Tabs, Favorites]);
            main.is_default = true;
            let mut shop = space_summary("z-shop", "Shopping", (Some("🛒"), None), (2, 5));
            shop.container_name = Some("Shopping".to_owned());
            main.spaces = Some(vec![
                space_summary("z-dev", "Dev", (Some("💻"), None), (6, 14)),
                shop,
            ]);
            let mut empty = profile("spare", "Spare", &[Bookmarks, History]);
            empty.color = Some("#FF9F0A".to_owned());
            zen.profiles = vec![main, empty];
            vec![zen]
        }
        SourceList::Dia => {
            let mut dia = source("dia", "Dia", BrowserFamily::Chromium);
            dia.needs_keychain = true;
            dia.keychain_service = Some("Dia Safe Storage".to_owned());
            dia.asks_app_for_tabs = true;
            let mut p = profile(
                "Default",
                "Dia",
                &[Bookmarks, History, Passwords, Tabs, PinnedTabs, Favorites],
            );
            p.is_default = true;
            p.dia_sidebar = true;
            p.tabs_need_key = true;
            dia.profiles = vec![p];
            vec![dia]
        }
        SourceList::Protected => {
            let mut arc = source("arc", "Arc", BrowserFamily::Arc);
            arc.sidebar = Some("arc");
            arc.needs_full_disk_access = true;
            arc.profiles = vec![profile("Default", "Arc", &[Bookmarks, History, Spaces])];
            let mut safari = source("safari", "Safari", BrowserFamily::Safari);
            safari.requires_export = true;
            safari.profiles = vec![profile("safari", "Safari", &[Bookmarks, History, Tabs])];
            vec![arc, safari]
        }
        SourceList::Empty => Vec::new(),
    }
}

/// The flow on the choose step over `list`, with its first source chosen.
fn choosing(list: SourceList) -> ImportFixture {
    let browsers = sample_import_steps(list);
    let first = browsers.first().map(|b| b.id.clone());
    let mut f = model::sample_import_window();
    f.browsers = browsers;
    f.step = ImportStep::Choose { error: None };
    model::reset(f);
    if let Some(id) = first {
        model::choose_source(&id);
    }
    flow()
}

/// `sample_progress`: Chrome's import part way, one kind done, one active and the rest pending, for two profiles.
/// Later `state/import/runImport` replaces it.
pub fn sample_progress() -> ImportFixture {
    let mut f = choosing(SourceList::Ordinary);
    f.source_profiles = vec!["Default".to_owned(), "Profile 1".to_owned()];
    let mut step = staged(&f.kinds, 2.0);
    if let ImportStep::Progress { status, .. } = &mut step {
        status.insert("bookmarks".to_owned(), KindStatus::Done);
        status.insert("history".to_owned(), KindStatus::Active);
    }
    f.step = step;
    f
}

/// The results of [`sample_results`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultCase {
    Success,
    NothingNew,
    Partial,
    Failed,
}

fn counts_of(done: &[&str]) -> ImportCounts {
    let n = |id: &str, v: f64| Number(if done.contains(&id) { v } else { 0.0 });
    ImportCounts {
        bookmarks: n("bookmarks", 214.0),
        history: n("history", 1830.0),
        passwords: n("passwords", 42.0),
        cookies: n("cookies", 380.0),
        addresses: n("autofill", 2.0),
        cards: n("autofill", 1.0),
        tabs: n("tabs", 18.0),
        rules: n("linkRules", 3.0),
        archived: n("archive", 27.0),
        settings: Number(0.0),
    }
}

/// The done step of an import whose `done` kinds finished, as the source family leaves it.
fn results_of(done: &[&str], family: Option<BrowserFamily>) -> ImportStep {
    let chromium = family == Some(BrowserFamily::Chromium);
    ImportStep::Done {
        counts: counts_of(done),
        failures: Vec::new(),
        notes: if family == Some(BrowserFamily::Arc) {
            vec!["Boosts and Easels stay in Arc: Ria has no place for them.".to_owned()]
        } else {
            Vec::new()
        },
        extensions: if chromium {
            sample_extension_listing()
        } else {
            FoundExtensions::default()
        },
        search_engine: chromium.then(sample_engine_offer),
    }
}

/// `sample_results`: the done step of `case`. Later `state/import/runImport` replaces it.
pub fn sample_results(case: ResultCase) -> ImportFixture {
    let mut f = choosing(SourceList::Ordinary);
    let all = [
        "bookmarks",
        "history",
        "passwords",
        "cookies",
        "autofill",
        "tabs",
    ];
    f.step = match case {
        ResultCase::Success => results_of(&all, Some(BrowserFamily::Chromium)),
        ResultCase::NothingNew => results_of(&[], None),
        ResultCase::Partial | ResultCase::Failed => ImportStep::Done {
            counts: counts_of(if case == ResultCase::Partial {
                &["bookmarks", "history", "tabs"]
            } else {
                &[]
            }),
            failures: vec![failure("passwords", &["Work"]), failure("cookies", &[])],
            notes: vec![
                "Cards stay in Google Chrome: macOS didn't allow access to them.".to_owned(),
            ],
            extensions: FoundExtensions::default(),
            search_engine: None,
        },
    };
    f
}

fn listed(id: &str, name: &str, off: bool, pinned: bool) -> ListedExtension {
    ListedExtension {
        id: id.to_owned(),
        name: name.to_owned(),
        web_store_url: format!("https://chromewebstore.google.com/detail/{id}"),
        off_in_source: off,
        pinned_in_source: pinned,
    }
}

fn left_out(name: &str, reason: &str) -> LeftOutExtension {
    LeftOutExtension {
        name: name.to_owned(),
        reason: json_value(&text_value(reason)),
    }
}

/// `sample_extension_listing`: two destination profiles, an installed one and two that the store cannot add. Later
/// `state/import/extensionListing` replaces it.
pub fn sample_extension_listing() -> FoundExtensions {
    FoundExtensions {
        profile_id: "personal".to_owned(),
        list: Vec::new(),
        opened: false,
        listing: Some(ExtensionListing {
            targets: vec![
                ExtensionTarget {
                    profile_id: "personal".to_owned(),
                    profile_name: "Personal".to_owned(),
                    extensions: vec![
                        listed(
                            "cjpalhdlnbpafiamejdnhcphjbkeiagm",
                            "uBlock Origin",
                            false,
                            true,
                        ),
                        listed("nngceckbapebfimnlniiiahkandclblb", "Bitwarden", true, false),
                    ],
                },
                ExtensionTarget {
                    profile_id: "work".to_owned(),
                    profile_name: "Work".to_owned(),
                    extensions: vec![listed(
                        "aeblfdkhhhdcdjpifhhbdiojplfjncoa",
                        "1Password",
                        false,
                        false,
                    )],
                },
            ],
            left_out: vec![
                left_out("Dark Reader", "installed"),
                left_out("Old Tab Saver", "manifestV2"),
                left_out("Local Helper", "unpacked"),
            ],
            store_opened: false,
        }),
    }
}

/// The brief extension list of a source that only names its extensions (DoneStep.tsx:38-60).
pub fn sample_brief_extensions() -> FoundExtensions {
    let entry = |name: &str| {
        json_value(&Json::Object(vec![
            ("name".to_owned(), text_value(name)),
            (
                "webStoreUrl".to_owned(),
                text_value("https://chromewebstore.google.com"),
            ),
        ]))
    };
    FoundExtensions {
        profile_id: "personal".to_owned(),
        list: vec![
            entry("uBlock Origin"),
            entry("Bitwarden"),
            entry("Grammarly"),
        ],
        opened: false,
        listing: None,
    }
}

/// `sample_engine_offer`: the source searches with DuckDuckGo and Ria kept its own engine. Later
/// `state/import/searchEngine` replaces it.
pub fn sample_engine_offer() -> EngineNotice {
    EngineNotice {
        name: "DuckDuckGo".to_owned(),
        offered: true,
        engine: json_value(&text_value("duckduckgo")),
    }
}

/// `sample_arc_folder_holders`: the destination profiles that hold imported Arc folders. Later `state/bookmarks`
/// replaces it.
pub fn sample_arc_folder_holders() -> Vec<String> {
    vec!["personal".to_owned()]
}

// ---- Sample states ----------------------------------------------------------------------------------------------

/// A sample state of the steps, for the dev row and `RIA_IMPORT_STEP`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Choose,
    EmptyCatalog,
    Protected,
    DiaChoose,
    ArcSpaces,
    ZenSpaces,
    Profiles,
    Unlock,
    UnlockWaiting,
    UnlockError,
    Progress,
    Success,
    NothingNew,
    Partial,
    Failed,
    BriefExtensions,
    SetupExtensions,
}

impl StepState {
    pub const ALL: [StepState; 17] = [
        StepState::Choose,
        StepState::EmptyCatalog,
        StepState::Protected,
        StepState::DiaChoose,
        StepState::ArcSpaces,
        StepState::ZenSpaces,
        StepState::Profiles,
        StepState::Unlock,
        StepState::UnlockWaiting,
        StepState::UnlockError,
        StepState::Progress,
        StepState::Success,
        StepState::NothingNew,
        StepState::Partial,
        StepState::Failed,
        StepState::BriefExtensions,
        StepState::SetupExtensions,
    ];

    pub fn title(self) -> &'static str {
        match self {
            StepState::Choose => "Choose",
            StepState::EmptyCatalog => "Empty catalog",
            StepState::Protected => "Protected",
            StepState::DiaChoose => "Dia",
            StepState::ArcSpaces => "Arc spaces",
            StepState::ZenSpaces => "Zen spaces",
            StepState::Profiles => "Profiles",
            StepState::Unlock => "Unlock",
            StepState::UnlockWaiting => "Unlock waiting",
            StepState::UnlockError => "Unlock error",
            StepState::Progress => "Progress",
            StepState::Success => "Success",
            StepState::NothingNew => "Nothing new",
            StepState::Partial => "Partial",
            StepState::Failed => "Failed",
            StepState::BriefExtensions => "Brief extensions",
            StepState::SetupExtensions => "Setup extensions",
        }
    }

    /// The state of `name`, its title in kebab case.
    pub fn parse(name: &str) -> Option<StepState> {
        StepState::ALL
            .into_iter()
            .find(|s| s.title().to_lowercase().replace(' ', "-") == name)
    }
}

/// Put the flow in `state`.
pub fn select_step(state: StepState) {
    ONBOARDING.set(state == StepState::SetupExtensions);
    ARC_HOLDERS.with(|h| h.borrow_mut().clear());
    UNLOCKED.with(|u| u.borrow_mut().clear());
    DUE.set(None);
    let unlock = |unlocking: bool, error: Option<&str>| {
        let mut f = choosing(SourceList::Ordinary);
        f.step = ImportStep::Unlock {
            unlocking,
            error: error.map(str::to_owned),
        };
        f
    };
    let fixture = match state {
        StepState::Choose => choosing(SourceList::Ordinary),
        StepState::EmptyCatalog => choosing(SourceList::Empty),
        StepState::Protected => choosing(SourceList::Protected),
        StepState::DiaChoose => choosing(SourceList::Dia),
        StepState::ArcSpaces | StepState::ZenSpaces | StepState::Profiles => {
            let mut f = choosing(match state {
                StepState::ArcSpaces => SourceList::Arc,
                StepState::ZenSpaces => SourceList::Zen,
                _ => SourceList::Ordinary,
            });
            f.step = ImportStep::Profiles;
            f
        }
        StepState::Unlock => unlock(false, None),
        StepState::UnlockWaiting => unlock(true, None),
        StepState::UnlockError => unlock(
            false,
            Some(
                "macOS didn't allow access to Google Chrome's keychain item. Try again, or skip the encrypted data.",
            ),
        ),
        StepState::Progress => sample_progress(),
        StepState::Success | StepState::SetupExtensions => sample_results(ResultCase::Success),
        StepState::NothingNew => sample_results(ResultCase::NothingNew),
        StepState::Partial => sample_results(ResultCase::Partial),
        StepState::Failed => sample_results(ResultCase::Failed),
        StepState::BriefExtensions => {
            let mut f = sample_results(ResultCase::Success);
            if let ImportStep::Done { extensions, .. } = &mut f.step {
                *extensions = sample_brief_extensions();
            }
            ARC_HOLDERS.with(|h| *h.borrow_mut() = sample_arc_folder_holders());
            f
        }
    };
    model::reset(fixture);
}

/// The first view of the steps puts the flow in the state `RIA_IMPORT_STEP` names.
fn name_once() {
    if NAMED.replace(true) {
        return;
    }
    if let Some(state) = std::env::var("RIA_IMPORT_STEP")
        .ok()
        .and_then(|n| StepState::parse(&n))
    {
        select_step(state);
    }
}

/// The dev row of the steps: one chip per sample state. Debug builds only.
fn dev_row<S: 'static>() -> Option<El> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let theme = use_theme();
    Some(
        row()
            .key("import-steps-dev")
            .w_full()
            .mt(space::XL)
            .gap(space::S)
            .items_center()
            .flex_wrap()
            .child(
                Text::new("Steps")
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_tertiary)
                    .build(),
            )
            .children(StepState::ALL.map(|state| {
                Pill::chip(state.title()).build(&theme, move |_: &mut S| select_step(state))
            })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step_of(f: &ImportFixture) -> &'static str {
        crate::import::window::dev_handle::step_name(&f.step)
    }

    #[test]
    fn continue_routes_to_profiles_unlock_and_progress() {
        select_step(StepState::Choose);
        continue_import();
        assert_eq!(step_of(&flow()), "profiles");
        continue_import();
        assert_eq!(step_of(&flow()), "unlock");
        skip_encrypted_data();
        let f = flow();
        assert_eq!(step_of(&f), "progress");
        assert!(!f.kinds.contains(&ImportKind::Passwords));
        select_step(StepState::Choose);
        model::update(|f| f.source_profiles.truncate(1));
        model::update(|f| f.step = ImportStep::Profiles);
        unlock_and_import();
        assert_eq!(step_of(&flow()), "progress");
    }

    #[test]
    fn progress_moves_one_kind_at_a_time_to_the_results() {
        select_step(StepState::Choose);
        run_import(vec![ImportKind::Bookmarks, ImportKind::History]);
        advance_progress();
        let ImportStep::Progress { status, .. } = flow().step else {
            panic!("still in progress");
        };
        assert_eq!(status["bookmarks"], KindStatus::Done);
        assert_eq!(status["history"], KindStatus::Active);
        advance_progress();
        advance_progress();
        let ImportStep::Done {
            counts, failures, ..
        } = flow().step
        else {
            panic!("done");
        };
        assert_eq!(counts.bookmarks.0, 214.0);
        assert_eq!(counts.passwords.0, 0.0);
        assert!(failures.is_empty());
    }

    #[test]
    fn each_sample_state_reaches_its_step() {
        for state in StepState::ALL {
            select_step(state);
            assert_eq!(
                StepState::parse(&state.title().to_lowercase().replace(' ', "-")),
                Some(state)
            );
            let want = match state {
                StepState::Choose
                | StepState::EmptyCatalog
                | StepState::Protected
                | StepState::DiaChoose => "choose",
                StepState::ArcSpaces | StepState::ZenSpaces | StepState::Profiles => "profiles",
                StepState::Unlock | StepState::UnlockWaiting | StepState::UnlockError => "unlock",
                StepState::Progress => "progress",
                _ => "done",
            };
            assert_eq!(step_of(&flow()), want, "{state:?}");
        }
        select_step(StepState::EmptyCatalog);
        assert!(flow().browsers.is_empty());
    }

    #[test]
    fn the_brief_list_takes_and_opens() {
        select_step(StepState::BriefExtensions);
        open_found_extensions();
        take_offered_engine();
        let ImportStep::Done {
            extensions,
            search_engine,
            ..
        } = flow().step
        else {
            panic!("done");
        };
        assert!(extensions.opened);
        assert!(!search_engine.unwrap().offered);
        restore_arc_folders();
        assert!(arc_folder_holders().is_empty());
    }
}
