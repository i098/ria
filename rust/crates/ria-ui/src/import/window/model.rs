// Ported from ardia apps/browser/src/components/import/model.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The model of the import window: the source types, the look of each data kind, the Dia tabs note, and the
//! placeholder flow that stands in for `state/import/flow` until the import store is wired.
//!
//! Changes from Ardia:
//! - `APP` is "Ria".
//! - The types of `packages/import/src/index.ts` (`BrowserSource`, `BrowserProfile`, `SpaceSummary`, `ImportKind`)
//!   are here, typed, because `ria-state` keeps the browsers as JSON.
//! - [`ImportFixture`] is the placeholder of `useImportFlow` (`state/import/flow.ts:47-62`) and of the destination
//!   profiles (`useProfiles`). Its actions simulate the store and the native module: they read no system file
//!   and ask for no privilege. Each action appends its Ardia name to [`ImportFixture::log`].

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::import::{ImportStep, ImportStepProgressStatusValue};
use ria_state::kernel::Number;

pub const APP: &str = "Ria";

/// `ImportKind` (`packages/import/src/index.ts:4-15`), in the order of `IMPORT_KINDS` (`state/import/flow.ts:40`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImportKind {
    Bookmarks,
    History,
    Passwords,
    Cookies,
    Autofill,
    Tabs,
    Spaces,
    PinnedTabs,
    Favorites,
    LinkRules,
    Archive,
}

impl ImportKind {
    /// The name of the kind in the store, as the progress status keys it.
    pub fn id(self) -> &'static str {
        match self {
            ImportKind::Bookmarks => "bookmarks",
            ImportKind::History => "history",
            ImportKind::Passwords => "passwords",
            ImportKind::Cookies => "cookies",
            ImportKind::Autofill => "autofill",
            ImportKind::Tabs => "tabs",
            ImportKind::Spaces => "spaces",
            ImportKind::PinnedTabs => "pinnedTabs",
            ImportKind::Favorites => "favorites",
            ImportKind::LinkRules => "linkRules",
            ImportKind::Archive => "archive",
        }
    }
}

/// One row of `KINDS` (model.ts:31): a kind, its title and its symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindLook {
    pub kind: ImportKind,
    pub title: &'static str,
    pub icon: &'static str,
}

/// `KIND_LOOK` in the order of `IMPORT_KINDS` (model.ts:17-31).
pub const KINDS: [KindLook; 11] = [
    look(ImportKind::Bookmarks, "Bookmarks", "bookmark"),
    look(ImportKind::History, "History", "clock"),
    look(ImportKind::Passwords, "Passwords", "key"),
    look(
        ImportKind::Cookies,
        "Cookies (stay signed in)",
        "person.badge.key",
    ),
    look(ImportKind::Autofill, "Addresses and cards", "creditcard"),
    look(ImportKind::Tabs, "Tabs", "square.on.square"),
    look(ImportKind::Spaces, "Spaces", "square.stack"),
    look(ImportKind::PinnedTabs, "Pinned tabs", "pin"),
    look(ImportKind::Favorites, "Favorites", "star"),
    look(ImportKind::LinkRules, "Air Traffic Control", "airplane"),
    look(ImportKind::Archive, "Archived tabs", "archivebox"),
];

const fn look(kind: ImportKind, title: &'static str, icon: &'static str) -> KindLook {
    KindLook { kind, title, icon }
}

/// `kindTitle` (model.ts:32).
pub fn kind_title(kind: ImportKind) -> &'static str {
    KINDS
        .iter()
        .find(|k| k.kind == kind)
        .map_or("", |k| k.title)
}

/// `BrowserFamily` (`packages/import/src/index.ts:17`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserFamily {
    Chromium,
    Firefox,
    Safari,
    Arc,
}

/// `SpaceSummary` (`packages/import/src/index.ts:19-30`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpaceSummary {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub emoji: Option<String>,
    pub icon: Option<String>,
    pub pinned_count: u32,
    pub tab_count: u32,
    pub theme: Option<String>,
    pub container: Option<u32>,
    pub container_name: Option<String>,
}

/// `BrowserProfile` (`packages/import/src/index.ts:32-44`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
    pub path: String,
    pub email: Option<String>,
    pub avatar_path: Option<String>,
    pub color: Option<String>,
    pub is_default: bool,
    pub available: Vec<ImportKind>,
    pub spaces: Option<Vec<SpaceSummary>>,
    pub tabs_need_key: bool,
    pub dia_sidebar: bool,
}

/// `BrowserSource` (`packages/import/src/index.ts:46-59`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserSource {
    pub id: String,
    pub name: String,
    pub family: BrowserFamily,
    pub app_path: Option<String>,
    pub icon_path: Option<String>,
    pub requires_export: bool,
    pub needs_keychain: bool,
    pub needs_full_disk_access: bool,
    pub keychain_service: Option<String>,
    pub profiles: Vec<BrowserProfile>,
    /// `"arc"` or `"zen"`.
    pub sidebar: Option<&'static str>,
    pub asks_app_for_tabs: bool,
}

const DIA_NOT_SHARED: &str = "Custom tab names, colours, spaces and folders stay in Dia: its AppleScript doesn't share them.";

/// `diaTabsNote` (model.ts:34-41).
pub fn dia_tabs_note(profiles: &[BrowserProfile]) -> String {
    let asked = format!(
        "{APP} asks Dia for its open and pinned tabs, opening it in the background if it isn't running."
    );
    let read = format!(
        "{APP} reads Dia's sidebar from its own files, without opening Dia: spaces, folders, groups, split views and renamed tabs come over as they are."
    );
    let files = profiles.iter().filter(|p| p.dia_sidebar).count();
    if files == 0 {
        return format!("{asked} {DIA_NOT_SHARED}");
    }
    if files == profiles.len() {
        return read;
    }
    format!(
        "{read} For a profile last opened in an older Dia, {APP} asks Dia for its open and pinned tabs instead."
    )
}

/// A profile that the import writes into (`useProfiles` of `TargetPicker`, Parts.tsx:47-59).
#[derive(Clone, Debug, PartialEq, Eq)]
// shortcut: static ids and names because the kit `PopUp` takes `&'static str`; owned strings when `state/profiles` lands.
pub struct DestinationProfile {
    pub id: &'static str,
    pub name: &'static str,
}

/// The placeholder of `useImportFlow` (`ImportFlow`, `state/import/flow.ts:47-57`) and of the native permission.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportFixture {
    pub browsers: Vec<BrowserSource>,
    pub source: Option<BrowserSource>,
    pub source_profiles: Vec<String>,
    pub spaces: Vec<String>,
    pub kinds: Vec<ImportKind>,
    pub target: &'static str,
    pub safari_cookies: bool,
    pub full_disk_access: bool,
    pub step: ImportStep,
    /// The destination profiles. The pop-up shows only when there is more than one.
    pub profiles: Vec<DestinationProfile>,
    /// What macOS would answer for Full Disk Access now. Opening its settings pane turns it on, as a user does.
    pub system_access: bool,
    /// A `.zip` file is over the drop target.
    pub drop_over: bool,
    /// The source the setup flow asked for (`takePreferredImportSource`).
    pub preferred: Option<String>,
    /// The loading step waits: the catalog does not return until a dev state moves on.
    pub hold_loading: bool,
    /// The window was closed (`closeImport`).
    pub closed: bool,
    /// The actions run, oldest first, by their Ardia names.
    pub log: Vec<String>,
}

thread_local! {
    static FIXTURE: RefCell<Option<ImportFixture>> = const { RefCell::new(None) };
}

/// The flow of the window, built from [`sample_import_window`] on first use.
pub fn flow() -> ImportFixture {
    FIXTURE.with(|cell| {
        cell.borrow_mut()
            .get_or_insert_with(sample_import_window)
            .clone()
    })
}

/// Change the flow, as `patchImport` does.
pub fn update(change: impl FnOnce(&mut ImportFixture)) {
    FIXTURE.with(|cell| change(cell.borrow_mut().get_or_insert_with(sample_import_window)));
}

fn logged(f: &mut ImportFixture, action: &str) {
    f.log.push(action.to_owned());
}

fn profile(id: &str, name: &str, available: &[ImportKind]) -> BrowserProfile {
    BrowserProfile {
        id: id.to_owned(),
        name: name.to_owned(),
        path: format!("~/Library/Application Support/{name}"),
        is_default: true,
        available: available.to_vec(),
        ..BrowserProfile::default()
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

/// The detected browsers of the placeholder: Chrome, Safari (export or direct) and Arc behind Full Disk Access.
fn sample_browsers() -> Vec<BrowserSource> {
    use ImportKind::*;
    let mut chrome = source("chrome", "Google Chrome", BrowserFamily::Chromium);
    chrome.needs_keychain = true;
    chrome.keychain_service = Some("Chrome Safe Storage".to_owned());
    chrome.profiles = vec![profile(
        "Default",
        "Person 1",
        &[Bookmarks, History, Passwords, Cookies, Autofill, Tabs],
    )];
    let mut safari = source("safari", "Safari", BrowserFamily::Safari);
    safari.requires_export = true;
    safari.profiles = vec![profile("safari", "Safari", &[Bookmarks, History, Tabs])];
    let mut arc = source("arc", "Arc", BrowserFamily::Arc);
    arc.needs_full_disk_access = true;
    arc.sidebar = Some("arc");
    arc.profiles = vec![profile("Default", "Arc", &[Bookmarks, History, Spaces])];
    vec![chrome, safari, arc]
}

/// `sample_import_window`: the flow as `startImport` leaves it (`freshFlow`), loading, with two destination profiles.
/// Later `state/import/flow` and `state/profiles` replace it.
pub fn sample_import_window() -> ImportFixture {
    ImportFixture {
        browsers: Vec::new(),
        source: None,
        source_profiles: Vec::new(),
        spaces: Vec::new(),
        kinds: Vec::new(),
        target: "personal",
        safari_cookies: true,
        full_disk_access: false,
        step: ImportStep::Loading,
        profiles: vec![
            DestinationProfile {
                id: "personal",
                name: "Personal",
            },
            DestinationProfile {
                id: "work",
                name: "Work",
            },
        ],
        system_access: false,
        drop_over: false,
        preferred: None,
        hold_loading: false,
        closed: false,
        log: Vec::new(),
    }
}

/// A Full Disk Access state of the Safari page that [`sample_safari_access`] builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafariAccess {
    /// Access is granted: direct import, the cookie choice and the export option.
    Granted,
    /// Access is not granted: the three steps and the export instructions.
    Denied,
    /// Access is not granted yet, but macOS grants it now: Check Again moves on.
    Changed,
}

/// `sample_safari_access`: the Safari page in `access`, with the cookie choice and an optional error.
/// Later `state/import/fileImports` and `state/import/flow` replace it.
pub fn sample_safari_access(
    access: SafariAccess,
    cookies: bool,
    error: Option<&str>,
) -> ImportFixture {
    let mut f = sample_import_window();
    f.browsers = sample_browsers();
    f.preferred = Some("safari".to_owned());
    let safari = f.browsers.iter().find(|b| b.id == "safari").cloned();
    f.system_access = access != SafariAccess::Denied;
    if let Some(safari) = safari {
        choose(&mut f, safari);
    }
    f.full_disk_access = access == SafariAccess::Granted;
    f.safari_cookies = cookies;
    f.step = ImportStep::Safari {
        error: error.map(str::to_owned),
    };
    f
}

/// Put back `fixture`, as a fresh store would.
pub fn reset(fixture: ImportFixture) {
    FIXTURE.with(|cell| *cell.borrow_mut() = Some(fixture));
}

/// `startImport` (flow.ts:76-103): a fresh flow in the loading step.
pub fn start_import() {
    reset(sample_import_window());
    update(|f| logged(f, "startImport"));
}

/// The catalog of `listBrowsers` returns (flow.ts:82-94): the preferred source, else the first that needs no access and
/// no export, else the first, is chosen. A held loading step does not move.
pub fn catalog_returned() {
    update(|f| {
        if f.step != ImportStep::Loading || f.hold_loading {
            return;
        }
        f.browsers = sample_browsers();
        let first = f
            .preferred
            .as_ref()
            .and_then(|id| f.browsers.iter().find(|b| &b.id == id))
            .or_else(|| {
                f.browsers
                    .iter()
                    .find(|b| !b.needs_full_disk_access && !b.requires_export)
            })
            .or(f.browsers.first())
            .cloned();
        match first {
            Some(first) => choose(f, first),
            None => f.step = ImportStep::Choose { error: None },
        }
    });
}

/// `chooseSource` (flow.ts:105-117).
fn choose(f: &mut ImportFixture, b: BrowserSource) {
    let defaults: Vec<&BrowserProfile> = b.profiles.iter().filter(|p| p.is_default).collect();
    let picked: Vec<&BrowserProfile> = if b.asks_app_for_tabs {
        b.profiles.iter().collect()
    } else if !defaults.is_empty() {
        defaults.clone()
    } else {
        b.profiles.iter().take(1).collect()
    };
    f.source_profiles = picked.iter().map(|p| p.id.clone()).collect();
    let space_profiles: Vec<&BrowserProfile> = if b.sidebar == Some("arc") || defaults.is_empty() {
        b.profiles.iter().collect()
    } else {
        defaults
    };
    f.spaces = space_profiles
        .iter()
        .flat_map(|p| p.spaces.iter().flatten().map(|s| s.id.clone()))
        .collect();
    f.kinds = if b.requires_export {
        vec![
            ImportKind::Bookmarks,
            ImportKind::History,
            ImportKind::Passwords,
        ]
    } else {
        let mut kinds: Vec<ImportKind> = Vec::new();
        for kind in b.profiles.iter().flat_map(|p| p.available.iter().copied()) {
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        kinds
    };
    if b.family == BrowserFamily::Safari {
        f.full_disk_access = f.system_access;
    }
    f.source = Some(b);
    f.step = ImportStep::Choose { error: None };
}

/// `chooseSource` by id. Returns whether the catalog has that source.
pub fn choose_source(id: &str) -> bool {
    let mut found = false;
    update(|f| {
        if let Some(b) = f.browsers.iter().find(|b| b.id == id).cloned() {
            logged(f, "chooseSource");
            choose(f, b);
            found = true;
        }
    });
    found
}

/// The access and Safari routes of `continueImport` (`state/import/runImport.ts:43-44`). The other routes run the
/// import, so they move to progress here.
pub fn continue_import() {
    update(|f| {
        logged(f, "continueImport");
        let Some(source) = f.source.clone() else {
            return;
        };
        f.step = if source.needs_full_disk_access {
            ImportStep::Access
        } else if source.requires_export {
            ImportStep::Safari { error: None }
        } else {
            progress(f.kinds.iter().map(|k| k.id()))
        };
    });
}

fn progress<'a>(kinds: impl Iterator<Item = &'a str>) -> ImportStep {
    ImportStep::Progress {
        status: kinds
            .map(|k| (k.to_owned(), ImportStepProgressStatusValue::Active))
            .collect::<HashMap<_, _>>(),
        preparing: Number(1.0),
    }
}

/// `backTo("choose")` (flow.ts).
pub fn back_to_choose() {
    update(|f| {
        logged(f, "backTo");
        f.step = ImportStep::Choose { error: None };
    });
}

/// `closeImport`.
pub fn close_import() {
    update(|f| {
        logged(f, "closeImport");
        f.closed = true;
    });
}

/// `setImportTarget`.
pub fn set_import_target(id: &'static str) {
    update(|f| {
        logged(f, "setImportTarget");
        f.target = id;
    });
}

/// `setSafariCookies`.
pub fn set_safari_cookies(on: bool) {
    update(|f| {
        logged(f, "setSafariCookies");
        f.safari_cookies = on;
    });
}

/// `openFullDiskAccessSettings`: the mock opens no pane; the user turns access on there.
pub fn open_full_disk_access_settings() {
    update(|f| {
        logged(f, "openFullDiskAccessSettings");
        f.system_access = true;
    });
}

/// `recheckAccess` (flow.ts:137-146): the Safari page reads the permission; the access page lists the browsers again
/// and chooses the source once it no longer needs access.
pub fn recheck_access() {
    update(|f| {
        logged(f, "recheckAccess");
        if matches!(f.step, ImportStep::Safari { .. }) {
            f.full_disk_access = f.system_access;
            return;
        }
        if f.system_access {
            for b in &mut f.browsers {
                b.needs_full_disk_access = false;
            }
        }
        let updated = f
            .source
            .as_ref()
            .and_then(|s| f.browsers.iter().find(|b| b.id == s.id))
            .filter(|b| !b.needs_full_disk_access)
            .cloned();
        if let Some(updated) = updated {
            choose(f, updated);
        }
    });
}

/// `importSafariDirect` (`state/import/fileImports.ts:30-53`): without access it fails as `locked` does.
pub fn import_safari_direct() {
    update(|f| {
        logged(f, "importSafariDirect");
        if !f.system_access {
            f.full_disk_access = false;
            f.step = ImportStep::Safari {
                error: Some(format!(
                    "{APP} still doesn't have Full Disk Access. Grant it above, or use the export file below."
                )),
            };
            return;
        }
        let mut kinds = vec!["bookmarks", "history", "tabs"];
        if f.safari_cookies {
            kinds.push("cookies");
        }
        f.step = progress(kinds.into_iter());
    });
}

/// `importSafariExport(path)` (`state/import/fileImports.ts:12-28`). The mock reads no file: a `.zip` or a folder
/// (no extension) starts the import, and any other file is `unsupported`.
pub fn import_safari_export(path: &str) {
    update(|f| {
        logged(f, "importSafariExport");
        f.drop_over = false;
        let extension = std::path::Path::new(path)
            .extension()
            .map(|e| e.to_ascii_lowercase());
        f.step = match extension.as_ref().and_then(|e| e.to_str()) {
            None | Some("zip") => {
                progress(["bookmarks", "history", "passwords", "autofill"].into_iter())
            }
            Some(_) => ImportStep::Safari {
                error: Some("Please select a folder or zip file.".to_owned()),
            },
        };
    });
}

/// The drop target's highlight follows a `.zip` drag over it.
pub fn set_drop_over(over: bool) {
    update(|f| f.drop_over = over);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step_name(step: &ImportStep) -> &'static str {
        match step {
            ImportStep::Loading => "loading",
            ImportStep::Choose { .. } => "choose",
            ImportStep::Profiles => "profiles",
            ImportStep::Access => "access",
            ImportStep::Safari { .. } => "safari",
            ImportStep::Unlock { .. } => "unlock",
            ImportStep::Progress { .. } => "progress",
            ImportStep::Done { .. } => "done",
        }
    }

    #[test]
    fn the_catalog_chooses_the_first_source_without_access_or_export() {
        start_import();
        assert_eq!(step_name(&flow().step), "loading");
        catalog_returned();
        let f = flow();
        assert_eq!(f.source.map(|s| s.id).as_deref(), Some("chrome"));
        assert_eq!(step_name(&f.step), "choose");
        assert!(f.kinds.contains(&ImportKind::Passwords));
    }

    #[test]
    fn a_protected_browser_waits_for_access_and_moves_on_when_it_is_granted() {
        start_import();
        catalog_returned();
        assert!(choose_source("arc"));
        continue_import();
        assert_eq!(step_name(&flow().step), "access");
        // Check Again before the user turns access on changes nothing.
        recheck_access();
        assert_eq!(step_name(&flow().step), "access");
        open_full_disk_access_settings();
        recheck_access();
        assert_eq!(step_name(&flow().step), "choose");
    }

    #[test]
    fn safari_routes_by_access_and_by_the_dropped_file() {
        reset(sample_safari_access(SafariAccess::Denied, true, None));
        import_safari_direct();
        assert!(matches!(flow().step, ImportStep::Safari { error: Some(_) }));
        import_safari_export("/tmp/Notes.pdf");
        assert_eq!(
            flow().step,
            ImportStep::Safari {
                error: Some("Please select a folder or zip file.".to_owned())
            }
        );
        import_safari_export("/tmp/Safari Export.ZIP");
        assert_eq!(step_name(&flow().step), "progress");

        reset(sample_safari_access(SafariAccess::Changed, false, None));
        assert!(!flow().full_disk_access);
        recheck_access();
        assert!(flow().full_disk_access);
        import_safari_direct();
        let ImportStep::Progress { status, .. } = flow().step else {
            panic!("direct import starts progress");
        };
        assert!(!status.contains_key("cookies"));
    }

    #[test]
    fn the_dia_note_follows_the_profiles_with_sidebar_files() {
        let with = |files: &[bool]| {
            files
                .iter()
                .map(|&dia_sidebar| BrowserProfile {
                    dia_sidebar,
                    ..BrowserProfile::default()
                })
                .collect::<Vec<_>>()
        };
        assert!(dia_tabs_note(&with(&[false])).ends_with(DIA_NOT_SHARED));
        assert!(dia_tabs_note(&with(&[true, true])).starts_with("Ria reads"));
        assert!(dia_tabs_note(&with(&[true, false])).contains("older Dia"));
    }
}
