// Ria original, no Ardia source.
// The placeholder store of the page overlays (issue #314). Ardia reads these values from its tab, site, pin and
// program-control stores; a later `ria-state` tabs, site and media module replaces this file.

//! The data the page overlays read, behind [`OverlayStore`], and the [`Placeholder`] that feeds them now.

use std::cell::RefCell;

use ria_state::pins::TabPlacement;
use rune::Pixels;

use super::tab_drop_area::DroppedItem;

/// `usePages((s) => s.popover[tabId])`: the popover that shows from the site button of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popover {
    Popups,
    SiteControls,
    Zoom,
    HiddenElements,
}

/// `useFrozenPages((f) => f.bridges[windowId])`: another window's frozen copy that this window shows during a
/// pin handoff (`pinHandoff.ts`).
#[derive(Clone)]
pub struct FrozenPass {
    pub copy_id: String,
    pub frame: Option<Pixels>,
}

/// `useControlIndicator((s) => s.caller)` (`programControl.ts`): the program that drives the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlCaller {
    /// The path of the caller app, whose icon the pill shows (`fileIcon`).
    pub app: Option<String>,
    pub name: String,
}

/// What the page overlays read and do. Tab and window ids are Ardia's string ids.
pub trait OverlayStore {
    /// The link or load status of the page (`PaneOverlays.tsx` `StatusBubble`).
    fn page_status(&self, tab: &str) -> Option<String>;
    /// The status bubble flips to the top while the pointer is near the bottom edge (`STATUS_FLIP_BAND`).
    fn status_at_top(&self, tab: &str) -> bool;
    /// `useLastingLoad`: the tab has been loading long enough to show the pill.
    fn lasting_load(&self, tab: &str) -> bool;
    /// The load progress of the tab, 0 to 1. The pill of Ardia sweeps and does not read it.
    fn load_progress(&self, tab: &str) -> f32;
    /// `usePaneNewTabNotice`: the id of the tab that opened in the background of this pane.
    fn new_tab_notice(&self, window: &str, tab: &str) -> Option<String>;
    /// Whether the new tab page shows in this pane.
    fn new_tab_shown(&self, window: &str) -> bool;
    /// `useFrozenPages((f) => f.frames[tabId])` for a tab whose page is frozen.
    fn frozen_frame(&self, tab: &str) -> Option<Pixels>;
    /// Whether the page of the tab is frozen (`t.page.kind === "frozen"`).
    fn frozen(&self, tab: &str) -> bool;
    fn frozen_handoff(&self, window: &str) -> Option<FrozenPass>;
    /// `Some` while a program controls the browser; the caller is `None` when it is not known.
    fn control_caller(&self) -> Option<Option<ControlCaller>>;
    /// The app icon of a caller, at the size of the pill dot.
    fn app_icon(&self, app: &str) -> Option<Pixels>;
    /// `useSettings((s) => s.compactCliPill)`.
    fn compact_cli_pill(&self) -> bool;
    fn popover(&self, tab: &str) -> Option<Popover>;
    /// The pane draws the program-control pill.
    fn cli_pill(&self) -> bool;
    /// The new tab page takes drops of links and text.
    fn drop_enabled(&self, tab: &str) -> bool;

    /// `holdNewTabNotice`: hover holds the notice open.
    fn hold_new_tab_notice(&mut self, window: &str, noticed: &str, hold: bool);
    /// `goToNoticedTab`.
    fn go_to_noticed_tab(&mut self, window: &str, noticed: &str);
    /// `stopProgramControl`.
    fn stop_control(&mut self);
    /// `activate(tabId)`: bring the tab to this window.
    fn activate(&mut self, tab: &str);
    /// `openDroppedInTab`.
    fn open_dropped_in_tab(&mut self, tab: &str, items: &[DroppedItem]);
    /// `installDroppedCrx`: installs the extension files and returns the other URLs.
    fn install_dropped_crx(&mut self, window: &str, urls: Vec<String>) -> Vec<String>;
    /// `openDroppedUrls`: open `urls` at `placement`, or where the window chooses.
    fn open_dropped_urls(
        &mut self,
        window: &str,
        placement: Option<TabPlacement>,
        urls: Vec<String>,
    );
}

/// The ids of the one placeholder window and its tab.
pub const WINDOW: &str = "window-1";
pub const TAB: &str = "tab-1";

/// One of each overlay at once, so `RIA_OPEN=page-overlays` shows every part. Actions change the fields the way
/// the real store would, so a press shows its result.
pub struct Placeholder {
    pub status: Option<String>,
    pub loading: bool,
    pub notice: Option<String>,
    pub held: bool,
    pub frozen: bool,
    pub frame: Option<Pixels>,
    pub controlled: bool,
    pub compact: bool,
    pub popover: Option<Popover>,
    /// The drops the store received, newest last.
    pub dropped: Vec<String>,
}

impl Default for Placeholder {
    fn default() -> Self {
        Placeholder {
            status: Some("https://example.com/docs/getting-started".into()),
            loading: true,
            notice: Some("tab-2".into()),
            held: false,
            frozen: true,
            frame: Some(frozen_picture()),
            controlled: true,
            compact: false,
            popover: None,
            dropped: Vec::new(),
        }
    }
}

/// A soft two-tone picture that stands in for the frozen page.
fn frozen_picture() -> Pixels {
    const W: u32 = 64;
    const H: u32 = 40;
    let mut rgba = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let band = if (y / 6) % 2 == 0 { 236 } else { 214 };
            let edge = if x < 14 { 190 } else { band };
            rgba.extend_from_slice(&[edge, edge, edge + 12, 255]);
        }
    }
    let pixels = Pixels::new();
    pixels.set(W, H, rgba);
    pixels
}

impl OverlayStore for Placeholder {
    fn page_status(&self, _tab: &str) -> Option<String> {
        self.status.clone()
    }
    fn status_at_top(&self, _tab: &str) -> bool {
        false
    }
    fn lasting_load(&self, _tab: &str) -> bool {
        self.loading
    }
    fn load_progress(&self, _tab: &str) -> f32 {
        0.4
    }
    fn new_tab_notice(&self, _window: &str, _tab: &str) -> Option<String> {
        self.notice.clone()
    }
    fn new_tab_shown(&self, _window: &str) -> bool {
        false
    }
    fn frozen_frame(&self, _tab: &str) -> Option<Pixels> {
        self.frame.clone()
    }
    fn frozen(&self, _tab: &str) -> bool {
        self.frozen
    }
    fn frozen_handoff(&self, _window: &str) -> Option<FrozenPass> {
        None
    }
    fn control_caller(&self) -> Option<Option<ControlCaller>> {
        self.controlled.then(|| {
            Some(ControlCaller {
                app: None,
                name: "Terminal".into(),
            })
        })
    }
    fn app_icon(&self, _app: &str) -> Option<Pixels> {
        None
    }
    fn compact_cli_pill(&self) -> bool {
        self.compact
    }
    fn popover(&self, _tab: &str) -> Option<Popover> {
        self.popover
    }
    fn cli_pill(&self) -> bool {
        true
    }
    fn drop_enabled(&self, _tab: &str) -> bool {
        true
    }

    fn hold_new_tab_notice(&mut self, _window: &str, _noticed: &str, hold: bool) {
        self.held = hold;
    }
    fn go_to_noticed_tab(&mut self, _window: &str, _noticed: &str) {
        self.notice = None;
    }
    fn stop_control(&mut self) {
        self.controlled = false;
    }
    fn activate(&mut self, _tab: &str) {
        self.frozen = false;
    }
    fn open_dropped_in_tab(&mut self, _tab: &str, items: &[DroppedItem]) {
        self.dropped
            .extend(super::tab_drop_area::dropped_urls(items));
    }
    fn install_dropped_crx(&mut self, _window: &str, urls: Vec<String>) -> Vec<String> {
        urls.into_iter()
            .filter(|url| !url.ends_with(".crx"))
            .collect()
    }
    fn open_dropped_urls(
        &mut self,
        _window: &str,
        _placement: Option<TabPlacement>,
        urls: Vec<String>,
    ) {
        self.dropped.extend(urls);
    }
}

thread_local! {
    static STORE: RefCell<Placeholder> = RefCell::new(Placeholder::default());
}

/// Read the store. Rune builds the views on one thread, so the store is thread local.
pub fn with_store<R>(f: impl FnOnce(&dyn OverlayStore) -> R) -> R {
    STORE.with(|store| f(&*store.borrow()))
}

/// Change the store from a handler.
pub fn with_store_mut<R>(f: impl FnOnce(&mut dyn OverlayStore) -> R) -> R {
    STORE.with(|store| f(&mut *store.borrow_mut()))
}
