// Ria original, no Ardia source.
// The placeholder store of the tab pane (issue #324). Ardia reads these values from its tab, window, page-state,
// settings, toolbar auto-hide and developer-mode stores; a later `ria-state` tabs and windows module replaces this
// file.

//! The data a tab pane reads, behind [`PaneStore`], and the [`PlaceholderPanes`] that feed it now. The placeholder
//! also stands in for the engine behind [`PageHandle`].
//!
//! `RIA_PANE` seeds the placeholder once, for a proof render: a comma list of `split` (two panes side by side),
//! `warm` (a warm pane under the first), `covered` (the first pane is covered), `fullscreen`, `small`, `auto-hide`
//! (the toolbar hides while scrolling), `scrolled` (the page scrolled down, so an auto-hidden bar is away),
//! `developer`, `new-tab` (the first tab has no page), `empty-card` (a new tab shows the empty card), `bar-always`
//! (the bookmarks bar shows on every page), `loading`, `status` (a hover status shows), `status-top`, `crashed` (the
//! first pane crashed), `unresponsive` (the last pane hangs), `light` and `dark`.

use std::cell::RefCell;

use ria_state::plugins::PageBarMatch;
use ria_state::settings::SettingsBookmarksBar;

use super::web_view::PageHandle;
use crate::window::card::geometry::Rect;

/// The ids of the placeholder window and its tabs.
pub const WINDOW: &str = "window-1";
const FIRST: &str = "pane-1";
const SECOND: &str = "pane-2";
const NEW_TAB: &str = "pane-new";
const WARM: &str = "pane-warm";

/// What the pane reads and does. Tab ids are Ardia's string ids.
pub trait PaneStore {
    /// The tabs that draw a pane, bottom first: the warm panes, then the shown ones.
    fn panes(&self) -> Vec<String>;
    /// The rect of a shown pane in a card `size` large, with `gap` between split panes; `None` when it does not show.
    fn pane_rect(&self, tab: &str, size: [f32; 2], gap: f32) -> Option<Rect>;
    /// The pane fills the whole card.
    fn fills(&self, tab: &str) -> bool;
    fn focused(&self, tab: &str) -> bool;
    /// The tab is a pane of the split that shows (for a warm pane: of any split).
    fn in_active_split(&self, tab: &str) -> bool;
    /// The window shows this tab full screen.
    fn fullscreen(&self, tab: &str) -> bool;
    /// Another surface covers the pane: it draws nothing and takes no pointer events.
    fn covered(&self, tab: &str) -> bool;
    /// The rect of a warm pane that keeps its layout and page under the card (`useWarmPanes`).
    fn warm_rect(&self, tab: &str, size: [f32; 2]) -> Option<Rect>;
    /// The page of the tab stays mounted (`useMountedTabIds`).
    fn mounted(&self, tab: &str) -> bool;
    /// The window is small (`useSmallWindow`).
    fn small(&self) -> bool;
    /// `settings.hideToolbarWhileScrolling`.
    fn auto_hide(&self) -> bool;
    /// The page scrolled down, so an auto-hidden bar is away (`useToolbarMode` is not `shown`).
    fn bar_away(&self, tab: &str) -> bool;
    /// `newTabOpensOf(settings) === "commandBar"`.
    fn new_tab_card(&self) -> bool;
    /// `settings.bookmarksBar`.
    fn bar_mode(&self) -> SettingsBookmarksBar;
    /// The plugin page bar of the tab (`usePageBar`).
    fn page_bar(&self, tab: &str) -> Option<PageBarMatch>;
    /// `useDeveloperMode(url)`.
    fn developer_mode(&self, tab: &str) -> bool;
    /// The new tab page shows over a live page (`pages[tab].newTabShown`).
    fn new_tab_shown(&self, tab: &str) -> bool;
    fn url(&self, tab: &str) -> String;
    fn title(&self, tab: &str) -> String;
    /// The profile of the tab, whose theme the pane takes.
    fn profile(&self, tab: &str) -> String;
    fn is_loading(&self, tab: &str) -> bool;
    /// The load progress, 0 to 1.
    fn progress(&self, tab: &str) -> f32;
    /// The hover status URL of the page (`pages[tab].status`).
    fn status(&self, tab: &str) -> Option<String>;
    /// The status bubble draws at the top: the pointer is near the bottom edge (`STATUS_FLIP_BAND`).
    fn status_at_top(&self, tab: &str) -> bool;
    /// The page painted once, so it no longer draws as an arriving page.
    fn ready(&self, tab: &str) -> bool;
    fn crashed(&self, tab: &str) -> bool;
    fn unresponsive(&self, tab: &str) -> bool;
    /// The window asks for a light or a dark look; `None` follows the system.
    fn dark(&self) -> Option<bool>;

    /// `activate(tabId)`: focus the pane.
    fn activate(&mut self, tab: &str);
    /// `hoverStatus`: the page reports the URL under the pointer, or `None` when it leaves the link.
    fn set_status(&mut self, tab: &str, status: Option<String>);
    /// `markTabReady`.
    fn mark_ready(&mut self, tab: &str);
    /// `patchPage(tab, { crashed: null })`.
    fn clear_crashed(&mut self, tab: &str);
    /// `patchPage(tab, { unresponsive: false })`.
    fn clear_unresponsive(&mut self, tab: &str);
}

/// One placeholder tab.
#[derive(Clone, Debug, PartialEq)]
struct Tab {
    id: &'static str,
    title: &'static str,
    url: &'static str,
}

static TABS: [Tab; 4] = [
    Tab {
        id: FIRST,
        title: "Example Domain",
        url: "https://example.com/",
    },
    Tab {
        id: SECOND,
        title: "Rust Standard Library",
        url: "https://doc.rust-lang.org/std/",
    },
    Tab {
        id: NEW_TAB,
        title: "New Tab",
        url: "",
    },
    Tab {
        id: WARM,
        title: "Release Notes",
        url: "https://ria.example/releases",
    },
];

/// The placeholder window: its panes, their pages and the settings the pane reads.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderPanes {
    pub split: bool,
    pub warm: bool,
    pub covered: bool,
    pub fullscreen: bool,
    pub small: bool,
    pub auto_hide: bool,
    pub scrolled: bool,
    pub developer: bool,
    pub new_tab: bool,
    pub new_tab_card: bool,
    pub bar_mode: SettingsBookmarksBar,
    pub status_top: bool,
    pub dark: Option<bool>,
    pub focus: String,
    pub loading: Vec<String>,
    pub status: Vec<(String, String)>,
    pub ready: Vec<String>,
    pub crashed: Vec<String>,
    pub unresponsive: Vec<String>,
    pub muted: Vec<String>,
    /// The engine calls the pane made, newest last, as the page handle receives them.
    pub calls: Vec<String>,
}

impl Default for PlaceholderPanes {
    fn default() -> Self {
        PlaceholderPanes {
            split: false,
            warm: false,
            covered: false,
            fullscreen: false,
            small: false,
            auto_hide: false,
            scrolled: false,
            developer: false,
            new_tab: false,
            new_tab_card: false,
            bar_mode: SettingsBookmarksBar::NewTab,
            status_top: false,
            dark: None,
            focus: FIRST.into(),
            loading: Vec::new(),
            status: Vec::new(),
            ready: Vec::new(),
            crashed: Vec::new(),
            unresponsive: Vec::new(),
            muted: Vec::new(),
            calls: Vec::new(),
        }
    }
}

/// What one `RIA_PANE` token sets.
type SceneSet = fn(&mut PlaceholderPanes);

const SCENE: &[(&str, SceneSet)] = &[
    ("split", |p| p.split = true),
    ("warm", |p| p.warm = true),
    ("covered", |p| p.covered = true),
    ("fullscreen", |p| p.fullscreen = true),
    ("small", |p| p.small = true),
    ("auto-hide", |p| p.auto_hide = true),
    ("scrolled", |p| p.scrolled = true),
    ("developer", |p| p.developer = true),
    ("new-tab", |p| {
        p.new_tab = true;
        p.focus = NEW_TAB.into();
    }),
    ("empty-card", |p| p.new_tab_card = true),
    ("bar-always", |p| p.bar_mode = SettingsBookmarksBar::Always),
    ("status-top", |p| p.status_top = true),
    ("light", |p| p.dark = Some(false)),
    ("dark", |p| p.dark = Some(true)),
];

impl PlaceholderPanes {
    /// The placeholder of the `RIA_PANE` tokens (see the module notes).
    pub fn from_scene(tokens: &str) -> Self {
        let mut p = PlaceholderPanes::default();
        let tokens: Vec<&str> = tokens.split(',').map(str::trim).collect();
        for token in &tokens {
            if let Some((_, apply)) = SCENE.iter().find(|(name, _)| name == token) {
                apply(&mut p);
            }
        }
        // The flags of a page land on the panes the layout tokens chose.
        let shown = p.shown();
        let (first, last) = (shown[0].clone(), shown[shown.len() - 1].clone());
        for token in tokens {
            match token {
                "loading" => p.loading.push(first.clone()),
                "status" => p
                    .status
                    .push((first.clone(), "https://example.com/more-information".into())),
                "crashed" => p.crashed.push(first.clone()),
                "unresponsive" => p.unresponsive.push(last.clone()),
                _ => {}
            }
        }
        p
    }

    /// The tabs whose pane shows, left to right.
    fn shown(&self) -> Vec<String> {
        let first = if self.new_tab { NEW_TAB } else { FIRST };
        if self.split {
            vec![first.into(), SECOND.into()]
        } else {
            vec![first.into()]
        }
    }

    fn tab(&self, id: &str) -> Option<&'static Tab> {
        TABS.iter().find(|t| t.id == id)
    }

    fn has(list: &[String], tab: &str) -> bool {
        list.iter().any(|t| t == tab)
    }
}

impl PaneStore for PlaceholderPanes {
    fn panes(&self) -> Vec<String> {
        let mut panes = Vec::new();
        if self.warm {
            panes.push(WARM.into());
        }
        panes.extend(self.shown());
        panes
    }

    fn pane_rect(&self, tab: &str, size: [f32; 2], gap: f32) -> Option<Rect> {
        let full = Rect::new(0.0, 0.0, size[0], size[1]);
        if self.fullscreen {
            return (self.focus == tab).then_some(full);
        }
        let shown = self.shown();
        let at = shown.iter().position(|t| t == tab)?;
        if shown.len() == 1 {
            return Some(full);
        }
        let width = (size[0] - gap) / 2.0;
        Some(Rect::new(at as f32 * (width + gap), 0.0, width, size[1]))
    }

    fn fills(&self, tab: &str) -> bool {
        (self.fullscreen && self.focus == tab) || (!self.split && Self::has(&self.shown(), tab))
    }

    fn focused(&self, tab: &str) -> bool {
        self.focus == tab
    }

    fn in_active_split(&self, tab: &str) -> bool {
        self.split && Self::has(&self.shown(), tab)
    }

    fn fullscreen(&self, tab: &str) -> bool {
        self.fullscreen && self.focus == tab
    }

    fn covered(&self, tab: &str) -> bool {
        self.covered && self.shown()[0] == tab
    }

    fn warm_rect(&self, tab: &str, size: [f32; 2]) -> Option<Rect> {
        (self.warm && tab == WARM).then(|| Rect::new(0.0, 0.0, size[0], size[1]))
    }

    fn mounted(&self, tab: &str) -> bool {
        self.tab(tab).is_some_and(|t| !t.url.is_empty())
    }

    fn small(&self) -> bool {
        self.small
    }

    fn auto_hide(&self) -> bool {
        self.auto_hide
    }

    fn bar_away(&self, _tab: &str) -> bool {
        self.auto_hide && self.scrolled
    }

    fn new_tab_card(&self) -> bool {
        self.new_tab_card
    }

    fn bar_mode(&self) -> SettingsBookmarksBar {
        self.bar_mode
    }

    fn page_bar(&self, _tab: &str) -> Option<PageBarMatch> {
        None
    }

    fn developer_mode(&self, _tab: &str) -> bool {
        self.developer
    }

    fn new_tab_shown(&self, _tab: &str) -> bool {
        false
    }

    fn url(&self, tab: &str) -> String {
        self.tab(tab).map(|t| t.url.to_owned()).unwrap_or_default()
    }

    fn title(&self, tab: &str) -> String {
        self.tab(tab)
            .map(|t| t.title.to_owned())
            .unwrap_or_default()
    }

    fn profile(&self, _tab: &str) -> String {
        "profile-1".into()
    }

    fn is_loading(&self, tab: &str) -> bool {
        Self::has(&self.loading, tab)
    }

    fn progress(&self, tab: &str) -> f32 {
        if self.is_loading(tab) { 0.4 } else { 1.0 }
    }

    fn status(&self, tab: &str) -> Option<String> {
        self.status
            .iter()
            .find(|(t, _)| t == tab)
            .map(|(_, s)| s.clone())
    }

    fn status_at_top(&self, _tab: &str) -> bool {
        self.status_top
    }

    fn ready(&self, tab: &str) -> bool {
        Self::has(&self.ready, tab)
    }

    fn crashed(&self, tab: &str) -> bool {
        Self::has(&self.crashed, tab)
    }

    fn unresponsive(&self, tab: &str) -> bool {
        Self::has(&self.unresponsive, tab)
    }

    fn dark(&self) -> Option<bool> {
        self.dark
    }

    fn activate(&mut self, tab: &str) {
        self.focus = tab.into();
    }

    fn set_status(&mut self, tab: &str, status: Option<String>) {
        self.status.retain(|(t, _)| t != tab);
        if let Some(status) = status {
            self.status.push((tab.into(), status));
        }
    }

    fn mark_ready(&mut self, tab: &str) {
        if !self.ready(tab) {
            self.ready.push(tab.into());
        }
    }

    fn clear_crashed(&mut self, tab: &str) {
        self.crashed.retain(|t| t != tab);
    }

    fn clear_unresponsive(&mut self, tab: &str) {
        self.unresponsive.retain(|t| t != tab);
    }
}

/// The engine of the placeholder: each call lands in `calls`, and a reload ends at once.
impl PageHandle for PlaceholderPanes {
    fn reload(&mut self, tab: &str) {
        self.loading.retain(|t| t != tab);
        self.calls.push(format!("reload {tab}"));
    }

    fn stop_loading(&mut self, tab: &str) {
        self.loading.retain(|t| t != tab);
        self.calls.push(format!("stop {tab}"));
    }

    fn set_muted(&mut self, tab: &str, muted: bool) {
        self.muted.retain(|t| t != tab);
        if muted {
            self.muted.push(tab.into());
        }
        self.calls.push(format!("mute {tab} {muted}"));
    }

    fn resolve_unresponsive(&mut self, tab: &str, exit: bool) {
        self.calls.push(format!("resolve {tab} exit={exit}"));
    }
}

thread_local! {
    static PANES: RefCell<PlaceholderPanes> =
        RefCell::new(PlaceholderPanes::from_scene(&std::env::var("RIA_PANE").unwrap_or_default()));
}

/// Read the store. Rune builds the views on one thread, so the store is thread local.
// shortcut: one in-memory window per UI thread, replace with the ria-state tabs and windows module when it lands.
pub fn with_panes<R>(f: impl FnOnce(&dyn PaneStore) -> R) -> R {
    PANES.with(|p| f(&*p.borrow()))
}

/// Change the store from a handler.
pub fn with_panes_mut<R>(f: impl FnOnce(&mut dyn PaneStore) -> R) -> R {
    PANES.with(|p| f(&mut *p.borrow_mut()))
}

/// `webviews.get(tabId)`: the page handle of the engine.
pub fn with_page<R>(f: impl FnOnce(&mut dyn PageHandle) -> R) -> R {
    PANES.with(|p| f(&mut *p.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_places_the_split_panes_and_their_page_flags() {
        let p = PlaceholderPanes::from_scene("split, warm, crashed, unresponsive");
        assert_eq!(p.panes(), [WARM, FIRST, SECOND]);
        assert_eq!(
            p.pane_rect(SECOND, [1000.0, 600.0], 10.0),
            Some(Rect::new(505.0, 0.0, 495.0, 600.0))
        );
        assert_eq!(p.pane_rect(WARM, [1000.0, 600.0], 10.0), None);
        assert!(p.warm_rect(WARM, [1000.0, 600.0]).is_some());
        assert!(p.crashed(FIRST) && !p.crashed(SECOND));
        assert!(p.unresponsive(SECOND) && !p.unresponsive(FIRST));
        assert!(!p.fills(FIRST) && p.in_active_split(FIRST));
    }

    #[test]
    fn a_full_screen_tab_takes_the_card_and_hides_the_others() {
        let p = PlaceholderPanes::from_scene("split,fullscreen");
        let full = Some(Rect::new(0.0, 0.0, 800.0, 500.0));
        assert_eq!(p.pane_rect(FIRST, [800.0, 500.0], 10.0), full);
        assert_eq!(p.pane_rect(SECOND, [800.0, 500.0], 10.0), None);
        assert!(p.fills(FIRST) && p.fullscreen(FIRST));
    }
}
