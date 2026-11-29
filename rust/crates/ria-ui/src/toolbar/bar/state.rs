// Ported from ardia apps/browser/src/components/toolbar/Toolbar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The placeholder store of the toolbar: the `ToolbarTab` of each pane (Toolbar.tsx:52-57), its live page
//! (`isLoading`, `security`, `themeColor`), its history availability, and the settings that the row reads.
//!
//! Changes from Ardia: the tabs, pages and settings stores are not ported yet, so [`ToolbarStore`] is the one
//! source of the row and a later `ria-state` tabs and settings module replaces [`Placeholder`]. The store keeps
//! the pointer hover and the Site Controls popover of each field, which Ardia keeps in `useHover` and `pages`.

use std::cell::RefCell;

use ria_state::bookmarks::OpenMode;
use rune::Color;

use crate::extensions::toolbar::fixture::fixture;
use crate::extensions::toolbar::toolbar::toolbar_extensions_width;
use crate::plugins::chrome::fixture::{WINDOW as PLUGINS_WINDOW, fixture as plugin_fixture};

/// A press that the tabs store runs and the host does not: Ria's host takes only the presses on the active tab.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolbarAction {
    /// `openUrl(url, windowId, mode)` in a mode other than the current tab.
    Open { url: String, mode: OpenMode },
    /// Shift-click of Reload (`page.forceReload()`).
    ForceReload(String),
    /// `closePane(tabId)`.
    ClosePane(String),
    /// `openSplitPane(windowId, { anchorTabId })`.
    OpenSplit(String),
}

/// The window of the extension fixture whose controls the toolbar shows.
pub const EXTENSIONS_WINDOW: &str = "wide";

/// `insecureLevel` (Toolbar.tsx:66-67): the security level that draws the lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insecure {
    Insecure,
    CertificateError,
}

/// The `addressBarButtons` setting with Ria's third value: the field buttons show on hover, always, or never.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldButtonsMode {
    #[default]
    Hover,
    Always,
    Never,
}

/// The toolbar of one pane: its tab, its live page and the state of its field.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    /// The tab id; a test and a handler find the pane by it.
    pub tab: String,
    pub title: String,
    /// The page address; empty when the tab has no url.
    pub url: String,
    pub is_loading: bool,
    /// `pageProgressOf`, 0 to 1.
    pub progress: f32,
    /// The first history item behind and ahead (`historyItems(tabId, direction, 1)`); none disables the button.
    pub back_url: Option<String>,
    pub forward_url: Option<String>,
    /// A press of Back closes the tab, as in a tab opened from another (`useHistoryAvailability().backCloses`).
    pub back_closes_pane: bool,
    /// The `themeColor` of the page.
    pub site_colour: Option<Color>,
    pub insecure: Option<Insecure>,
    pub in_split: bool,
    /// The pane has the focus of the window; a pane without it dims its row.
    pub focused: bool,
    /// `useDeveloperMode(url)`: the field shows the full address in monospace.
    pub developer_mode: bool,
    pub hovered: bool,
    /// The Site Controls popover of the field shows.
    pub site_controls: bool,
    pub bookmarked: bool,
    /// The presses of Back and Forward; a change hands the glyph off (`HISTORY_BUTTON_MOTION`).
    pub handoff: [u32; 2],
}

impl Pane {
    /// A focused pane at `url`, not loading, with history both ways.
    pub fn new(tab: &str, title: &str, url: &str) -> Pane {
        Pane {
            tab: tab.to_owned(),
            title: title.to_owned(),
            url: url.to_owned(),
            is_loading: false,
            progress: 0.0,
            back_url: Some("https://example.com/previous".to_owned()),
            forward_url: None,
            back_closes_pane: false,
            site_colour: None,
            insecure: None,
            in_split: false,
            focused: true,
            developer_mode: false,
            hovered: false,
            site_controls: false,
            bookmarked: false,
            handoff: [0, 0],
        }
    }

    /// `useHistoryAvailability().back`.
    pub fn can_go_back(&self) -> bool {
        self.back_url.is_some()
    }

    /// `useHistoryAvailability().forward`.
    pub fn can_go_forward(&self) -> bool {
        self.forward_url.is_some()
    }

    /// The history item one step in `direction` (-1 back, 1 forward).
    pub fn history_target(&self, direction: i8) -> Option<&str> {
        if direction < 0 {
            self.back_url.as_deref()
        } else {
            self.forward_url.as_deref()
        }
    }
}

/// What the toolbar reads. A later `ria-state` tabs and settings module implements it.
pub trait ToolbarStore {
    /// The panes whose rows show, top first.
    fn panes(&self) -> &[Pane];
    fn pane_mut(&mut self, tab: &str) -> Option<&mut Pane>;
    /// `extendWebsiteColor`: the toolbar takes the site colour.
    fn theme_look(&self) -> bool;
    fn compact_toolbar(&self) -> bool;
    fn address_bar_buttons(&self) -> FieldButtonsMode;
    fn show_full_url(&self) -> bool;
    /// `useToolbarExtensionsWidth`: the width of the extension controls at the trailing edge.
    fn extension_width(&self) -> f32;
    /// The width of the plugin toolbar items after the extensions (`PluginToolbarItems` `onWidth`).
    fn plugins_width(&self) -> f32;
    /// Run a press that the host does not take.
    fn act(&mut self, action: ToolbarAction);
}

/// The placeholder store: one pane in each state that the proof of issue #319 shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Placeholder {
    pub panes: Vec<Pane>,
    pub theme_look: bool,
    pub compact_toolbar: bool,
    pub address_bar_buttons: FieldButtonsMode,
    pub show_full_url: bool,
    /// The presses of [`ToolbarStore::act`], oldest first.
    pub actions: Vec<ToolbarAction>,
}

impl Default for Placeholder {
    fn default() -> Placeholder {
        let colour = |hex: &str| rune::color::hex(hex).expect("static colour");
        let mut rest = Pane::new("rest", "Ria", "https://example.com/");
        rest.forward_url = Some("https://example.com/next".to_owned());
        let mut band = Pane::new("band", "GitHub", "https://github.com/i098/ria/issues/319");
        band.site_colour = Some(colour("#24292F"));
        let mut hover = Pane::new("hover", "Rust", "https://www.rust-lang.org/learn");
        hover.hovered = true;
        let mut lock = Pane::new("lock", "Expired", "https://expired.badssl.com/");
        lock.insecure = Some(Insecure::CertificateError);
        let mut loading = Pane::new("loading", "", "https://en.wikipedia.org/wiki/Rust");
        (loading.is_loading, loading.progress) = (true, 0.45);
        let mut left = Pane::new("split-left", "Docs", "https://docs.rs/rune");
        left.in_split = true;
        let mut right = Pane::new("split-right", "Crates", "https://crates.io/");
        (right.in_split, right.focused, right.back_url) = (true, false, None);
        let mut dev = Pane::new(
            "dev",
            "Local",
            "http://user:secret@localhost:8080/api/v1?q=1",
        );
        (dev.developer_mode, dev.back_closes_pane) = (true, true);
        Placeholder {
            panes: vec![rest, band, hover, lock, loading, left, right, dev],
            theme_look: true,
            compact_toolbar: false,
            address_bar_buttons: FieldButtonsMode::Hover,
            show_full_url: false,
            actions: Vec::new(),
        }
    }
}

impl ToolbarStore for Placeholder {
    fn panes(&self) -> &[Pane] {
        &self.panes
    }
    fn pane_mut(&mut self, tab: &str) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|p| p.tab == tab)
    }
    fn theme_look(&self) -> bool {
        self.theme_look
    }
    fn compact_toolbar(&self) -> bool {
        self.compact_toolbar
    }
    fn address_bar_buttons(&self) -> FieldButtonsMode {
        self.address_bar_buttons
    }
    fn show_full_url(&self) -> bool {
        self.show_full_url
    }
    fn extension_width(&self) -> f32 {
        toolbar_extensions_width(&fixture(), EXTENSIONS_WINDOW, usize::MAX)
    }
    fn plugins_width(&self) -> f32 {
        let plugins = plugin_fixture();
        plugins
            .toolbar_width
            .get(PLUGINS_WINDOW)
            .copied()
            .unwrap_or(0.0)
    }
    fn act(&mut self, action: ToolbarAction) {
        self.actions.push(action);
    }
}

thread_local! {
    static STORE: RefCell<Placeholder> = RefCell::new(Placeholder::default());
}

/// Read the store. Rune builds the views on one thread, so the store is thread local.
pub fn with_store<R>(f: impl FnOnce(&dyn ToolbarStore) -> R) -> R {
    STORE.with(|store| f(&*store.borrow()))
}

/// Change the store from a handler.
pub fn with_store_mut<R>(f: impl FnOnce(&mut dyn ToolbarStore) -> R) -> R {
    STORE.with(|store| f(&mut *store.borrow_mut()))
}

/// Change one pane of the store; nothing when no pane has `tab`.
pub fn with_pane_mut(tab: &str, f: impl FnOnce(&mut Pane)) {
    with_store_mut(|store| {
        if let Some(pane) = store.pane_mut(tab) {
            f(pane);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placeholder_has_each_proof_state() {
        let store = Placeholder::default();
        let pane = |tab: &str| store.panes.iter().find(|p| p.tab == tab).unwrap();
        assert!(pane("band").site_colour.is_some());
        assert!(pane("hover").hovered);
        assert_eq!(pane("lock").insecure, Some(Insecure::CertificateError));
        assert!(pane("loading").is_loading);
        assert!(pane("split-left").focused && !pane("split-right").focused);
        assert!(pane("dev").developer_mode);
    }

    #[test]
    fn a_handler_changes_one_pane() {
        with_pane_mut("loading", |p| p.is_loading = false);
        with_store(|s| assert!(s.panes().iter().all(|p| !p.is_loading)));
        with_pane_mut("missing", |p| p.is_loading = true);
    }
}
