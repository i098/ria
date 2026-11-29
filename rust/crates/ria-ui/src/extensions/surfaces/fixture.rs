// Ported from ardia apps/browser/src/state/extensions/store.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the extension surfaces (issue #260): the open action popup and the page sizes it
//! measures, the install request and its utility sheet, the pin dialog, the side panel of each window with its
//! retained cards and width, and the CRX drop. It ports the parts of `state/extensions/store.ts`, `installSheet.ts`,
//! `sidePanels.ts`, `crxDrop.ts` and `components/sidebar/resizeDrag.ts` that the surfaces call.
//!
//! Changes from Ardia:
//! - Every change and action result stays in this thread's fixture: nothing installs a package, runs extension code
//!   or opens a page. An action that would reach the platform writes a line to [`SurfacesFixture::log`].
//! - An install finishes only when the screen says so ([`SurfacesFixture::finish_install`]), so the busy state stays.
//! - A popup keeps the slot of its toolbar button and reads the slot's anchor as it draws, not a copy taken at the
//!   press.
//! - A side panel belongs to one tab. A tab switch hides it on another tab and shows it again on its own tab.
//! - The card that fades out as the panel closes stays until the next change of the panel state, not until its
//!   animation ends: Rune gives the view no end of an animation. The rail is closed then, so the card does not show.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use rune::Phase;

use crate::extensions::toolbar::fixture::Extension;

/// The browser window of the screen.
pub const MAIN: &str = "main";
/// A private window: it takes no CRX drop and shows only the extensions allowed there.
pub const PRIVATE: &str = "private";
/// The Settings window, a utility window that shows an install request in its sheet (`SETTINGS_WINDOW_ID`).
pub const SETTINGS: &str = "settings";
/// The profile of the windows.
pub const PROFILE: &str = "default";

/// `MIN` and `MAX` (`ActionPopup.tsx:11-12`): the popup page size, before the interface scale.
pub const POPUP_MIN: (f32, f32) = (25.0, 25.0);
pub const POPUP_MAX: (f32, f32) = (800.0, 600.0);
/// The gap from the window side that the popup keeps (`ActionPopup.tsx:61`).
const POPUP_EDGE: f32 = 8.0;
/// The gap under the anchor (`ActionPopup.tsx:62`).
const POPUP_DROP: f32 = 6.0;

/// `MIN_WIDTH`, `MAX_WIDTH` (`SidePanel.tsx:18-19`) and `extensionSidePanelWidth` (`settings.ts:136`).
pub const PANEL_MIN_WIDTH: f32 = 320.0;
pub const PANEL_MAX_WIDTH: f32 = 600.0;
pub const PANEL_DEFAULT_WIDTH: f32 = 360.0;

/// `BAND` and `BAND_SCALE` (`resizeDrag.ts:4-5`).
const BAND: f32 = 36.0;
const BAND_SCALE: f32 = 90.0;

/// A local preview page: what a popup or a side panel shows in place of extension code, with the size of its
/// document in CSS pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub url: String,
    pub title: String,
    pub lines: Vec<String>,
    pub size: (f32, f32),
}

/// The open action popup (`store.ts:27` `popup`).
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub window: String,
    pub page_profile: String,
    pub extension: String,
    pub url: String,
    /// The toolbar slot whose anchor the popup hangs from.
    pub slot: String,
    /// The tab that was shown when the popup opened (`openedOn`, `ActionPopup.tsx:30`).
    pub tab: String,
    pub opened: u32,
}

impl Popup {
    /// The key of the popup (`ExtensionOverlays.tsx:14`): a new extension, URL or open stamp remounts it.
    pub fn key(&self) -> String {
        format!("{}|{}|{}", self.extension, self.url, self.opened)
    }
}

/// The source of an install request (`InstallRequest.source`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    WebStore,
    Unpacked,
}

/// `ExtensionInstallPrompt.type`: a prompt to add, to turn back on, or to allow new permissions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptKind {
    Install,
    ReEnable,
    Permissions,
}

/// `ExtensionPackage`: the permission warnings are already words (`permissionWarnings`).
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub name: String,
    pub icon: Option<String>,
    pub warnings: Vec<String>,
    pub path: String,
}

/// `ExtensionInstallPrompt`.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub kind: PromptKind,
    pub name: String,
    pub icon: Option<String>,
    pub warnings: Vec<String>,
}

/// `InstallRequest.status` with its data.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Error(String),
    Ready(Package),
    Installing(Package),
    Prompt(Prompt),
}

/// `InstallRequest` (`store.ts:20-24`).
#[derive(Clone, Debug, PartialEq)]
pub struct InstallRequest {
    pub key: u32,
    pub window: String,
    pub profile: String,
    pub source: Source,
    pub status: Status,
}

/// What the install dialog shows for a request (`InstallDialog.tsx:17-25`).
#[derive(Clone, Debug, PartialEq)]
pub struct InstallWords {
    pub title: String,
    pub action: &'static str,
    pub icon: Option<String>,
    pub warnings: Vec<String>,
    /// The folder of an unpacked package (`Loaded from …`).
    pub path: Option<String>,
}

impl InstallRequest {
    /// `busy` (`InstallDialog.tsx:26`).
    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Installing(_))
    }

    pub fn words(&self) -> InstallWords {
        let (pkg, prompt) = match &self.status {
            Status::Ready(p) | Status::Installing(p) => (Some(p), None),
            Status::Prompt(p) => (None, Some(p)),
            Status::Error(_) => (None, None),
        };
        let name = pkg
            .map(|p| p.name.as_str())
            .or(prompt.map(|p| p.name.as_str()))
            .unwrap_or("Extension");
        let icon = pkg
            .and_then(|p| p.icon.clone())
            .or(prompt.and_then(|p| p.icon.clone()));
        let warnings = prompt
            .map(|p| p.warnings.clone())
            .or(pkg.map(|p| p.warnings.clone()))
            .unwrap_or_default();
        let (title, action) = match prompt.map(|p| p.kind) {
            Some(PromptKind::ReEnable) => {
                (format!("Turn \u{201c}{name}\u{201d} back on?"), "Turn On")
            }
            Some(PromptKind::Permissions) => (
                format!("\u{201c}{name}\u{201d} needs new permissions"),
                "Allow",
            ),
            _ => (format!("Add \u{201c}{name}\u{201d}?"), "Add Extension"),
        };
        let path = (self.source == Source::Unpacked)
            .then(|| pkg.map(|p| p.path.clone()).unwrap_or_default());
        InstallWords {
            title,
            action,
            icon,
            warnings,
            path,
        }
    }
}

/// A side panel of a window (`store.ts:38` `SidePanel`): it belongs to the tab it opened on.
#[derive(Clone, Debug, PartialEq)]
pub struct SidePanel {
    pub window: String,
    pub extension: String,
    pub profile: String,
    pub page_profile: String,
    pub url: String,
    pub opened: u32,
    pub tab: Option<String>,
    pub hidden: bool,
}

impl SidePanel {
    /// `panelKey` (`sidePanels.ts:204`).
    pub fn key(&self) -> String {
        format!("{}|{}|{}", self.extension, self.page_profile, self.url)
    }
}

/// The state of a window's side panel (`SidePanel.tsx:31`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelState {
    Closed,
    Hidden,
    Shown,
}

/// What the side panel saw before a change (`lastSeen` and `lastShown`, `SidePanel.tsx:36-37`).
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    state: PanelState,
    tab: String,
    shown: Option<SidePanel>,
}

/// One resize of the rail: the width at rest when it started (`resizeGesture`, `resizeDrag.ts:37-82`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Resize {
    rest: f32,
}

/// The whole placeholder state.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfacesFixture {
    /// The window the screen draws (`useWindowId`).
    pub window: String,
    pub tabs: Vec<String>,
    /// The shown tab of the window.
    pub tab: String,
    /// The extensions of the profile.
    pub extensions: Vec<Extension>,
    pub pages: Vec<Page>,
    pub popup: Option<Popup>,
    /// The measured page size of the popup, by popup key.
    pub popup_size: Option<(String, (f32, f32))>,
    /// The popup layer's rect in window points: anchors are in window points, the popup in layer points.
    pub layer: [f32; 4],
    pub install: Option<InstallRequest>,
    /// The Settings window shows its install sheet (`utilitySheetHost`).
    pub utility_sheet: bool,
    /// The window whose pin dialog shows (`store.ts:29`).
    pub pin_dialog: Option<String>,
    /// The side panel of each window (`sidePanels`).
    pub side_panels: Vec<SidePanel>,
    /// The retained cards of the side panels (`sidePanelCards`), each with its window.
    pub cards: Vec<SidePanel>,
    /// The card that fades out as the panel closes.
    pub leaving: Option<SidePanel>,
    /// The last panel change skips the motion (a tab switch).
    pub instant: bool,
    /// The saved width (`extensionSidePanelWidth`) and the width of a live drag.
    pub panel_width: f32,
    pub drag_width: Option<f32>,
    resize: Option<Resize>,
    /// The cards whose page loaded.
    pub loaded: Vec<String>,
    /// The card that takes focus once its page loads (`takeSidePanelFocus`).
    pub focus_wanted: Option<String>,
    /// A CRX drag is over the page.
    pub drop_over: bool,
    /// What the actions did, newest last.
    pub log: Vec<String>,
    next_key: u32,
    opened: u32,
}

fn extension(
    id: &str,
    name: &str,
    pinned: Option<u32>,
    side_panel: bool,
    incognito: bool,
) -> Extension {
    Extension {
        id: id.into(),
        name: name.into(),
        enabled: true,
        incognito,
        pinned: pinned.is_some(),
        pinned_index: pinned,
        action_title: String::new(),
        action_icon: Some(format!("icon:{id}")),
        icon: None,
        popup: format!("chrome-extension://{id}/popup.html"),
        options_url: true,
        side_panel,
        may_modify: true,
    }
}

fn page(url: &str, title: &str, size: (f32, f32), lines: &[&str]) -> Page {
    Page {
        url: url.into(),
        title: title.into(),
        lines: lines.iter().map(|l| l.to_string()).collect(),
        size,
    }
}

fn warnings(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| l.to_string()).collect()
}

/// The install requests that the screen can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    WebStore,
    NoPermissions,
    Unpacked,
    ReEnable,
    Permissions,
    Error,
}

/// `extension_surfaces_fixture()`: five extensions (three with a popup of a small, a tiny and a huge page, two with a
/// side panel), a main window on the first of two tabs whose Notes panel shows over a retained Reader card, and no
/// open popup, install request or pin dialog.
pub fn extension_surfaces_fixture() -> SurfacesFixture {
    let mut f = SurfacesFixture {
        window: MAIN.into(),
        tabs: vec!["tab-a".into(), "tab-b".into()],
        tab: "tab-a".into(),
        extensions: vec![
            extension("pass", "Bitwarden", Some(0), false, true),
            extension("tiny", "Tiny Timer", Some(1), false, false),
            extension("huge", "Huge Board", Some(2), false, false),
            extension("notes", "Notes Clipper", None, true, false),
            extension("reader", "Reader View", None, true, true),
        ],
        pages: vec![
            page(
                "chrome-extension://pass/popup.html",
                "Bitwarden",
                (320.0, 220.0),
                &["Vault unlocked", "3 logins match example.com"],
            ),
            page("chrome-extension://tiny/popup.html", "", (12.0, 8.0), &[]),
            page(
                "chrome-extension://huge/popup.html",
                "Huge Board",
                (1040.0, 900.0),
                &["This page asks for 1040 x 900 points; the popup stops at 800 x 600."],
            ),
            page(
                "chrome-extension://notes/panel.html",
                "Notes",
                (360.0, 600.0),
                &["Clipped from example.com", "Meeting notes", "Reading list"],
            ),
            page(
                "chrome-extension://reader/panel.html",
                "Reader",
                (360.0, 600.0),
                &["Reader keeps this page warm while Notes shows."],
            ),
        ],
        popup: None,
        popup_size: None,
        layer: [0.0; 4],
        install: None,
        utility_sheet: false,
        pin_dialog: None,
        side_panels: Vec::new(),
        cards: Vec::new(),
        leaving: None,
        instant: false,
        panel_width: PANEL_DEFAULT_WIDTH,
        drag_width: None,
        resize: None,
        loaded: Vec::new(),
        focus_wanted: None,
        drop_over: false,
        log: Vec::new(),
        next_key: 0,
        opened: 0,
    };
    f.open_side_panel("reader");
    f.open_side_panel("notes");
    f.log.clear();
    f
}

/// `RIA_EXTENSION_SURFACE`: the fixture with one surface open at launch, for a background proof run. `install`,
/// `installing` and `error` show the install dialog in those states, `pin` the pin dialog, `popup` the popup of the
/// first action and `panel-wide` the side panel at its widest.
pub fn launch_fixture(surface: Option<&str>) -> SurfacesFixture {
    let mut f = extension_surfaces_fixture();
    match surface {
        Some("install") => {
            f.ask_install(Sample::WebStore, MAIN);
        }
        Some("installing") => {
            f.ask_install(Sample::Unpacked, MAIN);
            let key = f.install.as_ref().map(|r| r.key);
            f.confirm_install(key);
        }
        Some("error") => {
            f.ask_install(Sample::Error, MAIN);
        }
        Some("pin") => f.open_pin_dialog(),
        Some("popup") => f.open_popup("pass"),
        Some("panel-wide") => f.panel_width = PANEL_MAX_WIDTH,
        _ => {}
    }
    f
}

thread_local! {
    // shortcut: the surfaces live here because `Ui` has no field for them; move them into the host state when the
    // extension store gives the screens their state.
    static FIXTURE: RefCell<SurfacesFixture> =
        RefCell::new(launch_fixture(std::env::var("RIA_EXTENSION_SURFACE").ok().as_deref()));
}

/// The fixture of this thread.
pub fn fixture() -> SurfacesFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the fixture of this thread.
pub fn update<T>(f: impl FnOnce(&mut SurfacesFixture) -> T) -> T {
    FIXTURE.with(|fixture| f(&mut fixture.borrow_mut()))
}

/// The popup page size of a measured `w` x `h`, at the interface `scale`, held to [`POPUP_MIN`]..[`POPUP_MAX`]
/// (`resizePage`, `ActionPopup.tsx:37-41`).
pub fn popup_page_size(w: f32, h: f32, scale: f32) -> (f32, f32) {
    (
        (w * scale).ceil().clamp(POPUP_MIN.0, POPUP_MAX.0),
        (h * scale).ceil().clamp(POPUP_MIN.1, POPUP_MAX.1),
    )
}

/// The frame of the popup, `[left, top, width, height]`, below `anchor` (`[x, y, w, h]`) and inside the window
/// sides (`ActionPopup.tsx:58-62`). The page is [`POPUP_MIN`] until it has a size.
pub fn popup_frame(
    anchor: [f32; 4],
    page: Option<(f32, f32)>,
    scale: f32,
    window_width: f32,
) -> [f32; 4] {
    let (pw, ph) = page.unwrap_or(POPUP_MIN);
    let width = pw / scale + 1.0;
    let height = ph / scale + 1.0;
    let [x, y, w, h] = anchor;
    let left = if window_width > 0.0 {
        (x + w - width)
            .min(window_width - width - POPUP_EDGE)
            .max(POPUP_EDGE)
    } else {
        (x + w - width).max(POPUP_EDGE)
    };
    [left, y + h + POPUP_DROP, width, height]
}

/// `rubberBand` (`resizeDrag.ts:12-16`): past a bound the width stretches less and less.
pub fn rubber_band(width: f32) -> f32 {
    let band = |over: f32| BAND * (1.0 - (-over / BAND_SCALE).exp());
    if width > PANEL_MAX_WIDTH {
        PANEL_MAX_WIDTH + band(width - PANEL_MAX_WIDTH)
    } else if width < PANEL_MIN_WIDTH {
        PANEL_MIN_WIDTH - band(PANEL_MIN_WIDTH - width)
    } else {
        width
    }
}

/// `unstretch` (`resizeDrag.ts:18-22`): the width a stretched width came from.
pub fn unstretch(width: f32) -> f32 {
    let unband = |stretch: f32| -BAND_SCALE * (1.0 - stretch.min(BAND - 0.01) / BAND).ln();
    if width > PANEL_MAX_WIDTH {
        PANEL_MAX_WIDTH + unband(width - PANEL_MAX_WIDTH)
    } else if width < PANEL_MIN_WIDTH {
        PANEL_MIN_WIDTH - unband(PANEL_MIN_WIDTH - width)
    } else {
        width
    }
}

/// The paths of a drop that are extension packages (`crxPath`, `crxDrop.ts`).
pub fn crx_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths.iter().filter(|p| is_crx(p)).cloned().collect()
}

/// `accepts="extensionPackages"`: a `.crx` file.
pub fn is_crx(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("crx"))
}

impl SurfacesFixture {
    fn note(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }

    pub fn extension(&self, id: &str) -> Option<&Extension> {
        self.extensions.iter().find(|x| x.id == id)
    }

    pub fn page(&self, url: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.url == url)
    }

    pub fn private(&self) -> bool {
        self.window == PRIVATE
    }

    /// The window the screen draws.
    pub fn show_window(&mut self, window: &str) {
        self.window = window.into();
    }

    /// The popup of `window` (`ExtensionOverlays.tsx:9`).
    pub fn popup_for(&self, window: &str) -> Option<&Popup> {
        self.popup.as_ref().filter(|p| p.window == window)
    }

    /// The install request of `window` (`ExtensionOverlays.tsx:10`).
    pub fn install_for(&self, window: &str) -> Option<&InstallRequest> {
        self.install.as_ref().filter(|r| r.window == window)
    }

    /// Whether the pin dialog of `window` shows (`ExtensionOverlays.tsx:11`).
    pub fn pin_for(&self, window: &str) -> bool {
        self.pin_dialog.as_deref() == Some(window)
    }

    /// `useWindowExtensions`: the turned-on extensions, only those allowed in a private window there.
    pub fn window_extensions(&self) -> Vec<Extension> {
        let private = self.private();
        self.extensions
            .iter()
            .filter(|x| x.enabled && (!private || x.incognito))
            .cloned()
            .collect()
    }

    /// The press of an action with a popup: the popup of `id` opens on the shown tab with a new stamp.
    pub fn open_popup(&mut self, id: &str) {
        let Some(url) = self.extension(id).map(|x| x.popup.clone()) else {
            return;
        };
        self.opened += 1;
        self.popup = Some(Popup {
            window: self.window.clone(),
            page_profile: PROFILE.into(),
            extension: id.into(),
            url,
            slot: id.into(),
            tab: self.tab.clone(),
            opened: self.opened,
        });
        self.popup_size = None;
    }

    /// `closeExtensionPopup`.
    pub fn close_popup(&mut self) {
        self.popup = None;
        self.popup_size = None;
    }

    /// The measured page size of the popup keyed `key`.
    pub fn popup_size_of(&self, key: &str) -> Option<(f32, f32)> {
        self.popup_size
            .as_ref()
            .filter(|(k, _)| k == key)
            .map(|(_, s)| *s)
    }

    /// `resizePage` (`ActionPopup.tsx:37-46`): the popup keyed `key` takes the size of its page; true for its first
    /// size, which reveals it.
    pub fn size_popup(&mut self, key: &str, w: f32, h: f32, scale: f32) -> bool {
        if self.popup.as_ref().map(Popup::key).as_deref() != Some(key) {
            return false;
        }
        let first = self.popup_size_of(key).is_none();
        self.popup_size = Some((key.into(), popup_page_size(w, h, scale)));
        first
    }

    /// `onOpenWindow` of the popup page (`ActionPopup.tsx:91-94`): a background tab keeps the popup open.
    pub fn popup_open_window(&mut self, background: bool) {
        let how = if background {
            "a background tab"
        } else {
            "a new tab"
        };
        self.note(format!("The popup opened a link in {how}"));
        if !background {
            self.close_popup();
        }
    }

    /// The window shows `tab`: the popup of another tab closes (`ActionPopup.tsx:31-33`) and a side panel shows only
    /// on its own tab. True when the panel change skips its motion.
    pub fn show_tab(&mut self, tab: &str) -> bool {
        let before = self.seen();
        self.tab = tab.into();
        if self.popup.as_ref().is_some_and(|p| p.tab != tab) {
            self.close_popup();
        }
        let window = self.window.clone();
        for p in self.side_panels.iter_mut().filter(|p| p.window == window) {
            p.hidden = p.tab.as_deref().is_some_and(|t| t != tab);
        }
        self.settle(before);
        self.instant
    }

    /// `showInstallSheet` (`installSheet.ts:39-45`): a request replaces the current one unless that one installs.
    pub fn show_install(&mut self, window: &str, source: Source, status: Status) -> bool {
        if self.install.as_ref().is_some_and(InstallRequest::busy) {
            self.note("An install is running; the request waits");
            return false;
        }
        self.next_key += 1;
        self.install = Some(InstallRequest {
            key: self.next_key,
            window: window.into(),
            profile: PROFILE.into(),
            source,
            status,
        });
        true
    }

    /// Ask for one of the sample requests in `window`. The Settings window opens its sheet for it.
    pub fn ask_install(&mut self, sample: Sample, window: &str) -> bool {
        let package = |name: &str, lines: &[&str]| Package {
            name: name.into(),
            icon: Some(format!("icon:{name}")),
            warnings: warnings(lines),
            path: format!(
                "/Users/me/Projects/{}",
                name.to_lowercase().replace(' ', "-")
            ),
        };
        let prompt = |kind: PromptKind, name: &str, lines: &[&str]| Prompt {
            kind,
            name: name.into(),
            icon: Some(format!("icon:{name}")),
            warnings: warnings(lines),
        };
        let (source, status) = match sample {
            Sample::WebStore => (
                Source::WebStore,
                Status::Ready(package(
                    "Grammar Helper",
                    &[
                        "Read and change all your data on all websites",
                        "Read your browsing history",
                        "Display notifications",
                        "Communicate with cooperating native applications",
                    ],
                )),
            ),
            Sample::NoPermissions => (Source::WebStore, Status::Ready(package("Calm Theme", &[]))),
            Sample::Unpacked => (
                Source::Unpacked,
                Status::Ready(package("Tab Counter", &["Read your browsing history"])),
            ),
            Sample::ReEnable => (
                Source::WebStore,
                Status::Prompt(prompt(PromptKind::ReEnable, "Dark Reader", &[])),
            ),
            Sample::Permissions => (
                Source::WebStore,
                Status::Prompt(prompt(
                    PromptKind::Permissions,
                    "uBlock Origin",
                    &["Read and change your data on example.com"],
                )),
            ),
            Sample::Error => (
                Source::Unpacked,
                Status::Error("Manifest file is missing or unreadable.".into()),
            ),
        };
        let shown = self.show_install(window, source, status);
        if shown && window == SETTINGS {
            self.utility_sheet = true;
        }
        shown
    }

    /// `confirmInstall` (`installSheet.ts:119-123`): a prompt is answered; a ready package starts installing.
    pub fn confirm_install(&mut self, key: Option<u32>) {
        let Some(request) = self.own_request(key).cloned() else {
            return;
        };
        match request.status {
            Status::Prompt(p) => {
                self.note(format!("Accepted the prompt of {}", p.name));
                self.clear_install();
            }
            Status::Ready(pkg) => {
                self.note(format!("Adding {}", pkg.name));
                if let Some(r) = self.install.as_mut() {
                    r.status = Status::Installing(pkg);
                }
            }
            _ => {}
        }
    }

    /// `cancelInstall` (`installSheet.ts:125-131`): nothing while it installs.
    pub fn cancel_install(&mut self, key: Option<u32>) {
        let Some(request) = self.own_request(key) else {
            return;
        };
        if request.busy() {
            return;
        }
        self.clear_install();
    }

    /// The end of `installExtension` (`installSheet.ts:105-117`): the package is added, or the request shows `error`.
    pub fn finish_install(&mut self, error: Option<&str>) {
        let Some(Status::Installing(pkg)) = self.install.as_ref().map(|r| r.status.clone()) else {
            return;
        };
        match error {
            Some(error) => {
                if let Some(r) = self.install.as_mut() {
                    r.status = Status::Error(error.into());
                }
            }
            None => {
                let id = pkg.name.to_lowercase().replace(' ', "-");
                if self.extension(&id).is_none() {
                    let mut added = extension(&id, &pkg.name, None, false, false);
                    added.action_icon = pkg.icon.clone();
                    self.extensions.push(added);
                }
                self.note(format!("Added {}", pkg.name));
                self.clear_install();
            }
        }
    }

    fn own_request(&self, key: Option<u32>) -> Option<&InstallRequest> {
        self.install
            .as_ref()
            .filter(|r| key.is_none_or(|k| r.key == k))
    }

    /// The request goes; the Settings sheet that showed it closes with it (`InstallDialogHost`, `onClosed`).
    fn clear_install(&mut self) {
        if self.install.take().is_some_and(|r| r.window == SETTINGS) {
            self.utility_sheet = false;
        }
    }

    /// `openPinDialog` (`actions.ts:174`), from the Pin Extensions… command.
    pub fn open_pin_dialog(&mut self) {
        self.pin_dialog = Some(self.window.clone());
    }

    /// `closePinDialog`.
    pub fn close_pin_dialog(&mut self) {
        self.pin_dialog = None;
    }

    /// `setPinned`: a newly pinned extension goes last.
    pub fn set_pinned(&mut self, id: &str, pinned: bool) {
        let next = self
            .extensions
            .iter()
            .filter_map(|x| x.pinned_index)
            .max()
            .map_or(0, |i| i + 1);
        if let Some(x) = self.extensions.iter_mut().find(|x| x.id == id) {
            x.pinned = pinned;
            x.pinned_index = pinned.then_some(next);
        }
    }

    /// `installDroppedCrx` (`crxDrop.ts`): a private window takes no drop; the `.crx` files of a drop ask to install.
    /// Returns the packages it took.
    pub fn drop_crx(&mut self, paths: &[PathBuf]) -> Vec<PathBuf> {
        self.drop_over = false;
        if self.private() {
            return Vec::new();
        }
        let packages = crx_paths(paths);
        for path in &packages {
            let name = path
                .file_stem()
                .map_or("Extension".into(), |s| s.to_string_lossy().into_owned());
            self.note(format!("Dropped {}", path.display()));
            let window = self.window.clone();
            self.show_install(
                &window,
                Source::WebStore,
                Status::Prompt(Prompt {
                    kind: PromptKind::Install,
                    name: name.clone(),
                    icon: Some(format!("icon:{name}")),
                    warnings: warnings(&["Read and change your data on all websites"]),
                }),
            );
        }
        packages
    }

    /// The side panel of `window` (`sidePanels[windowId]`).
    pub fn panel_entry(&self, window: &str) -> Option<&SidePanel> {
        self.side_panels.iter().find(|p| p.window == window)
    }

    /// The panel that shows in `window`.
    pub fn shown_panel(&self, window: &str) -> Option<&SidePanel> {
        self.panel_entry(window).filter(|p| !p.hidden)
    }

    pub fn panel_state(&self, window: &str) -> PanelState {
        match self.panel_entry(window) {
            None => PanelState::Closed,
            Some(p) if p.hidden => PanelState::Hidden,
            Some(_) => PanelState::Shown,
        }
    }

    /// The retained cards of `window`, then the card that fades out (`rendered`, `SidePanel.tsx:73-74`).
    pub fn rendered_cards(&self, window: &str) -> Vec<(SidePanel, bool)> {
        let mut cards: Vec<(SidePanel, bool)> = self
            .cards
            .iter()
            .filter(|c| c.window == window)
            .map(|c| (c.clone(), false))
            .collect();
        if let Some(leaving) = self.leaving.as_ref().filter(|l| l.window == window)
            && !cards.iter().any(|(c, _)| c.key() == leaving.key())
        {
            cards.push((leaving.clone(), true));
        }
        cards
    }

    fn seen(&self) -> Seen {
        Seen {
            state: self.panel_state(&self.window),
            tab: self.tab.clone(),
            shown: self.shown_panel(&self.window).cloned(),
        }
    }

    /// The exit of `SidePanel.tsx:38-45`: on a change of the panel state, a change that keeps a panel and switches the
    /// tab is instant, and a shown panel that goes fades out as the leaving card.
    fn settle(&mut self, before: Seen) {
        let state = self.panel_state(&self.window);
        if state == before.state {
            return;
        }
        self.instant = before.state != PanelState::Closed
            && state != PanelState::Closed
            && self.tab != before.tab;
        let gone = self.shown_panel(&self.window).is_none();
        self.leaving = if gone && !self.instant && before.state == PanelState::Shown {
            before.shown
        } else {
            None
        };
    }

    /// `openSidePanel`: the panel of `id` shows on the shown tab and keeps a card; the card takes focus once loaded.
    pub fn open_side_panel(&mut self, id: &str) {
        let Some(ext) = self.extension(id).filter(|x| x.side_panel) else {
            return;
        };
        let url = ext.popup.replace("popup.html", "panel.html");
        let before = self.seen();
        self.opened += 1;
        let panel = SidePanel {
            window: self.window.clone(),
            extension: id.into(),
            profile: PROFILE.into(),
            page_profile: PROFILE.into(),
            url,
            opened: self.opened,
            tab: Some(self.tab.clone()),
            hidden: false,
        };
        let key = panel.key();
        let window = self.window.clone();
        self.side_panels.retain(|p| p.window != window);
        self.side_panels.push(panel.clone());
        match self.cards.iter_mut().find(|c| c.key() == key) {
            Some(card) => *card = panel,
            None => self.cards.push(panel),
        }
        self.focus_wanted = Some(key);
        self.note(format!("Opened the side panel of {id}"));
        self.settle(before);
    }

    /// `closeSidePanelOnTab`: the panel of the window closes and drops its card.
    pub fn close_side_panel(&mut self) {
        let before = self.seen();
        let window = self.window.clone();
        if let Some(at) = self.side_panels.iter().position(|p| p.window == window) {
            let key = self.side_panels.remove(at).key();
            self.cards.retain(|c| c.key() != key);
            self.note("Closed the side panel");
        }
        self.settle(before);
    }

    /// `closePanelCard` (`sidePanels.ts:263`): the page of card `key` closed itself.
    pub fn close_panel_card(&mut self, key: &str) {
        let before = self.seen();
        let window = self.window.clone();
        self.side_panels
            .retain(|p| p.window != window || p.key() != key);
        self.cards.retain(|c| c.key() != key);
        self.note("A side panel page closed itself");
        self.settle(before);
    }

    /// `dropSidePanelCard` (`sidePanels.ts:307`): a hidden card whose page crashed goes.
    pub fn drop_hidden_crash(&mut self) {
        let shown = self.shown_panel(&self.window).map(SidePanel::key);
        let window = self.window.clone();
        if let Some(at) = self
            .cards
            .iter()
            .position(|c| c.window == window && Some(c.key()) != shown)
        {
            let card = self.cards.remove(at);
            self.loaded.retain(|k| *k != card.key());
            self.note(format!("Dropped the crashed card of {}", card.extension));
        }
    }

    /// The page of card `key` loaded; true when it takes focus (`takeSidePanelFocus`).
    pub fn panel_loaded(&mut self, key: &str) -> bool {
        if !self.loaded.iter().any(|k| k == key) {
            self.loaded.push(key.into());
        }
        let current = self.shown_panel(&self.window).map(SidePanel::key);
        if current.as_deref() == Some(key) && self.focus_wanted.as_deref() == Some(key) {
            self.focus_wanted = None;
            return true;
        }
        false
    }

    /// A request to focus the side panel: the current card's key when its page has loaded.
    pub fn panel_focus(&mut self) -> Option<String> {
        let key = self.shown_panel(&self.window).map(SidePanel::key)?;
        if self.loaded.contains(&key) {
            return Some(key);
        }
        self.focus_wanted = Some(key);
        None
    }

    /// The rail's width: the live drag, else the saved width.
    pub fn rail_width(&self) -> f32 {
        self.drag_width.unwrap_or(self.panel_width)
    }

    /// The resize gesture of the rail's left handle (`resizeGesture`, direction −1): it rubber-bands past 320 and
    /// 600 points and commits the held width on release. A double click puts back the default width.
    pub fn resize(&mut self, phase: Phase, dx: f32, clicks: u32) {
        match phase {
            Phase::Down if clicks >= 2 => {
                self.resize = None;
                self.drag_width = None;
                self.panel_width = PANEL_DEFAULT_WIDTH;
            }
            Phase::Down => {
                let rest = unstretch(self.rail_width());
                self.resize = Some(Resize { rest });
                self.drag_width = Some(rubber_band(rest));
            }
            Phase::Move => {
                if let Some(r) = self.resize {
                    self.drag_width = Some(rubber_band(r.rest - dx));
                }
            }
            Phase::Up => {
                if let Some(r) = self.resize.take() {
                    let raw = rubber_band(r.rest - dx);
                    self.panel_width = raw.clamp(PANEL_MIN_WIDTH, PANEL_MAX_WIDTH);
                    self.drag_width = None;
                }
            }
        }
    }

    /// A choice of the extension menu of a side panel's More button.
    pub fn run_menu_choice(&mut self, id: &str, choice: &str) {
        match choice {
            "sidePanel" => self.close_side_panel(),
            "pin" => {
                let pinned = self.extension(id).is_some_and(|x| x.pinned);
                self.set_pinned(id, !pinned);
            }
            other => self.note(format!("Menu: {other} for {id}")),
        }
    }

    /// The page of a side panel opened a link (`openFromPage`).
    pub fn panel_open_window(&mut self) {
        self.note("The side panel opened a link in a new tab");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popup_page_size_is_held_between_the_bounds_before_the_scale() {
        assert_eq!(popup_page_size(12.0, 8.0, 1.0), (25.0, 25.0));
        assert_eq!(popup_page_size(1040.0, 900.0, 1.0), (800.0, 600.0));
        assert_eq!(popup_page_size(300.2, 219.5, 1.0), (301.0, 220.0));
        assert_eq!(popup_page_size(300.0, 200.0, 1.25), (375.0, 250.0));
    }

    #[test]
    fn the_popup_hangs_below_its_anchor_inside_the_window_sides() {
        let anchor = [900.0, 10.0, 28.0, 28.0];
        let [left, top, width, height] = popup_frame(anchor, Some((320.0, 220.0)), 1.0, 1000.0);
        assert_eq!((left, top, width, height), (607.0, 44.0, 321.0, 221.0));
        let [left, ..] = popup_frame([980.0, 10.0, 28.0, 28.0], Some((320.0, 220.0)), 1.0, 1000.0);
        assert_eq!(left, 1000.0 - 321.0 - 8.0);
        let [left, ..] = popup_frame([0.0, 10.0, 28.0, 28.0], Some((320.0, 220.0)), 1.0, 1000.0);
        assert_eq!(left, 8.0);
    }

    #[test]
    fn requests_show_only_in_their_window_and_a_new_press_rekeys_the_popup() {
        let mut f = extension_surfaces_fixture();
        f.open_popup("pass");
        let first = f.popup.as_ref().map(Popup::key);
        assert!(f.popup_for(MAIN).is_some() && f.popup_for(PRIVATE).is_none());
        assert!(f.size_popup(first.as_deref().unwrap(), 320.0, 220.0, 1.0));
        f.open_popup("pass");
        assert_ne!(f.popup.as_ref().map(Popup::key), first);
        assert_eq!(f.popup_size, None, "a remounted popup measures again");
        f.ask_install(Sample::WebStore, PRIVATE);
        assert!(f.install_for(MAIN).is_none() && f.install_for(PRIVATE).is_some());
        f.open_pin_dialog();
        assert!(f.pin_for(MAIN) && !f.pin_for(PRIVATE));
    }

    #[test]
    fn a_tab_switch_closes_the_popup_and_a_background_link_keeps_it() {
        let mut f = extension_surfaces_fixture();
        f.open_popup("pass");
        f.popup_open_window(true);
        assert!(f.popup.is_some());
        f.popup_open_window(false);
        assert!(f.popup.is_none());
        f.open_popup("pass");
        f.show_tab("tab-b");
        assert!(f.popup.is_none());
    }

    #[test]
    fn an_install_stays_while_it_runs_and_shows_its_error() {
        let mut f = extension_surfaces_fixture();
        f.ask_install(Sample::Unpacked, MAIN);
        let key = f.install.as_ref().map(|r| r.key);
        assert_eq!(
            f.install.as_ref().unwrap().words().path.as_deref(),
            Some("/Users/me/Projects/tab-counter")
        );
        f.confirm_install(key);
        assert!(f.install.as_ref().is_some_and(InstallRequest::busy));
        f.cancel_install(key);
        assert!(f.install.is_some(), "a running install has no cancel");
        assert!(
            !f.ask_install(Sample::WebStore, MAIN),
            "a running install keeps its sheet"
        );
        f.finish_install(Some("Disk full"));
        assert_eq!(
            f.install.as_ref().unwrap().status,
            Status::Error("Disk full".into())
        );
        f.cancel_install(key);
        assert!(f.install.is_none());
    }

    #[test]
    fn the_settings_sheet_closes_when_its_request_clears() {
        let mut f = extension_surfaces_fixture();
        f.ask_install(Sample::ReEnable, SETTINGS);
        assert!(f.utility_sheet);
        let words = f.install.as_ref().unwrap().words();
        assert_eq!(
            (words.title.as_str(), words.action),
            ("Turn \u{201c}Dark Reader\u{201d} back on?", "Turn On")
        );
        f.confirm_install(None);
        assert!(f.install.is_none() && !f.utility_sheet);
    }

    #[test]
    fn a_tab_switch_hides_the_panel_at_once_and_a_close_fades_its_card() {
        let mut f = extension_surfaces_fixture();
        assert_eq!(f.panel_state(MAIN), PanelState::Shown);
        assert_eq!(
            f.rendered_cards(MAIN).len(),
            2,
            "Reader stays warm behind Notes"
        );
        assert!(f.show_tab("tab-b"), "a tab switch skips the motion");
        assert_eq!(f.panel_state(MAIN), PanelState::Hidden);
        assert_eq!(f.leaving, None);
        assert!(f.show_tab("tab-a"));
        assert_eq!(f.panel_state(MAIN), PanelState::Shown);
        f.close_side_panel();
        assert!(!f.instant);
        let cards = f.rendered_cards(MAIN);
        assert_eq!(cards.iter().filter(|(_, leaving)| *leaving).count(), 1);
        assert_eq!(f.panel_state(MAIN), PanelState::Closed);
    }

    #[test]
    fn the_rail_rubber_bands_while_dragged_and_commits_inside_its_bounds() {
        let mut f = extension_surfaces_fixture();
        f.resize(Phase::Down, 0.0, 1);
        f.resize(Phase::Move, -400.0, 1);
        let live = f.drag_width.unwrap();
        assert!(live > PANEL_MAX_WIDTH && live < PANEL_MAX_WIDTH + BAND);
        f.resize(Phase::Up, -400.0, 1);
        assert_eq!((f.panel_width, f.drag_width), (PANEL_MAX_WIDTH, None));
        f.resize(Phase::Down, 0.0, 2);
        assert_eq!(f.panel_width, PANEL_DEFAULT_WIDTH);
        assert!((unstretch(rubber_band(650.0)) - 650.0).abs() < 1e-3);
    }

    #[test]
    fn only_crx_files_ask_to_install_and_never_in_a_private_window() {
        let mut f = extension_surfaces_fixture();
        let drop = [PathBuf::from("/tmp/a.crx"), PathBuf::from("/tmp/notes.txt")];
        assert_eq!(f.drop_crx(&drop), vec![PathBuf::from("/tmp/a.crx")]);
        assert!(f.install_for(MAIN).is_some());
        f.cancel_install(None);
        f.show_window(PRIVATE);
        assert!(f.drop_crx(&drop).is_empty());
        assert!(f.install.is_none());
    }

    #[test]
    fn a_new_panel_takes_focus_once_its_page_loads() {
        let mut f = extension_surfaces_fixture();
        let notes = f.shown_panel(MAIN).map(SidePanel::key).unwrap();
        assert!(!f.panel_loaded("reader|default|chrome-extension://reader/panel.html"));
        assert!(f.panel_loaded(&notes));
        assert_eq!(f.panel_focus(), Some(notes));
        f.drop_hidden_crash();
        assert_eq!(f.rendered_cards(MAIN).len(), 1);
    }
}
