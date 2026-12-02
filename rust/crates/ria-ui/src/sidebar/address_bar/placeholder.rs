// Ported from ardia apps/browser/src/components/sidebar/AddressBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the sidebar address bar reads from stores that Ria does not have yet.
//!
//! - [`SidebarFieldSource`] stands in for `state/browser/hooks` (the active tab, the side, the settings),
//!   `state/windows/layout`, `state/tabs/navigation` (`useHistoryAvailability`, `goBack`, `goForward`),
//!   `state/extensions/store` and `state/plugins/chrome`.
//! - [`PlaceholderField`] keeps [`placeholder_sidebar_field_state`] in memory, so a press changes what the next
//!   frame shows.
//! - [`placeholder_anchor`] is the field rect before the first layout reports one; [`set_url_anchor`] keeps the
//!   rect that the layout measured (`setUrlAnchor`, `state/windows/layout.ts`).

use std::cell::RefCell;

use ria_state::browser::SidebarSide;

use crate::sidebar::kit::hover::Rect;

/// The window of the placeholder.
pub const PLACEHOLDER_WINDOW: &str = "w1";

/// The active tab of a window (`useToolbarTab` with `useTabLive`, AddressBar.tsx:53, :104).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActiveTab {
    pub id: String,
    /// `None` for an empty tab, which shows the empty field (AddressBar.tsx:170).
    pub url: Option<String>,
    pub title: String,
    pub favicon: Option<String>,
    pub profile: String,
    pub loading: bool,
    /// The load progress of the page, 0 to 1, while it loads (`FieldLoadFill`).
    pub progress: f32,
}

/// `useHistoryAvailability` (`state/tabs/navigation`): whether the tab can go back and forward, and whether
/// back closes the tab because it has no earlier entry and an opener to return to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistoryAvailability {
    pub back: bool,
    pub forward: bool,
    pub back_closes: bool,
}

/// The `addressBarButtons` setting (`state/settings/settings.ts:147`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AddressButtons {
    #[default]
    Hover,
    Always,
}

/// One extension button or plugin item of the field accessory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldItem {
    pub id: String,
    pub name: String,
    pub icon: &'static str,
}

/// The extension buttons and the plugin toolbar items of a window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldExtensions {
    pub extensions: Vec<FieldItem>,
    pub plugin_items: Vec<FieldItem>,
}

/// The data and the actions of the sidebar address bar. A store replaces [`PlaceholderField`] with its own
/// implementation.
pub trait SidebarFieldSource {
    fn active_tab(&self, window: &str) -> Option<ActiveTab>;
    fn history_availability(&self, tab: &str) -> HistoryAvailability;
    fn sidebar_side(&self, window: &str) -> SidebarSide;
    /// Whether the sidebar shows (`toggleSidebar` hides it).
    fn sidebar_open(&self, window: &str) -> bool;
    /// The `showSidebarButton` setting with the `sidebarButton` sidebar part (AddressBar.tsx:54-55).
    fn sidebar_button_shown(&self, window: &str) -> bool;
    fn address_button_mode(&self) -> AddressButtons;
    /// The extension buttons and the plugin items of the window.
    fn field_extensions(&self, window: &str) -> FieldExtensions;
    /// `useToolbarExtensionsWidth` (ToolbarExtensions.tsx:57-62): the width of at most `limit` extension buttons.
    fn field_extensions_width(&self, window: &str, limit: usize) -> f32;
    /// `usePluginChrome(PLUGIN_CHROME.toolbar)`.
    fn plugin_toolbar_shown(&self) -> bool;
    /// Load the text of the field in the active tab.
    fn navigate(&mut self, text: &str);
    fn go_back(&mut self, tab: &str);
    fn go_forward(&mut self, tab: &str);
    /// Reload the tab, or stop it while it loads (NavButtons.tsx:140).
    fn reload(&mut self, tab: &str);
    fn toggle_sidebar(&mut self, window: &str);
}

/// The width of one extension button and the gap between two (ToolbarExtensions.tsx:35, `TOOLBAR_TRAILING`).
pub const EXTENSION_BUTTON: f32 = 28.0;
pub const EXTENSION_GAP: f32 = 2.0;

/// One tab of the placeholder, with its history.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceholderTab {
    pub tab: ActiveTab,
    pub back: Vec<String>,
    pub forward: Vec<String>,
    /// The tab has an opener, so back on its first entry closes it.
    pub opened: bool,
}

/// The in-memory store of the placeholder.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderField {
    pub tabs: Vec<PlaceholderTab>,
    pub active: usize,
    pub side: SidebarSide,
    pub open: bool,
    pub sidebar_button: bool,
    pub buttons: AddressButtons,
    pub extensions: FieldExtensions,
    pub plugin_toolbar: bool,
    /// The width of the sidebar and the height of the field.
    pub width: f32,
    pub height: f32,
    /// The pointer is over the field (`useHover` of `EmptyField`, SidebarField.tsx:31).
    pub hovered: bool,
}

impl Default for PlaceholderField {
    fn default() -> Self {
        placeholder_sidebar_field_state()
    }
}

/// The placeholder: one tab with a long HTTPS URL and a favicon, one empty tab; back disabled, forward enabled,
/// not loading; a sidebar 280 wide with a field 36 high.
pub fn placeholder_sidebar_field_state() -> PlaceholderField {
    PlaceholderField {
        tabs: vec![
            PlaceholderTab {
                tab: ActiveTab {
                    id: "t1".into(),
                    url: Some(
                        "https://github.com/i098/ria/issues/227?view=sidebar-address-bar&tab=header-tools"
                            .into(),
                    ),
                    title: "Build the sidebar address bar and sidebar header tools".into(),
                    favicon: Some("https://github.com/favicon.ico".into()),
                    profile: "default".into(),
                    ..ActiveTab::default()
                },
                forward: vec!["https://github.com/i098/ria/milestone/1".into()],
                ..PlaceholderTab::default()
            },
            PlaceholderTab {
                tab: ActiveTab {
                    id: "t2".into(),
                    title: "New Tab".into(),
                    profile: "default".into(),
                    ..ActiveTab::default()
                },
                ..PlaceholderTab::default()
            },
        ],
        active: 0,
        side: SidebarSide::Left,
        open: true,
        sidebar_button: true,
        buttons: AddressButtons::Hover,
        extensions: placeholder_extensions(),
        plugin_toolbar: true,
        width: 280.0,
        height: 36.0,
        hovered: false,
    }
}

/// The field rect before the layout reports one.
pub fn placeholder_anchor() -> Rect {
    Rect {
        x: 12.0,
        y: 96.0,
        width: 256.0,
        height: 36.0,
    }
}

/// Two extension buttons and one plugin item.
pub fn placeholder_extensions() -> FieldExtensions {
    let item = |id: &str, name: &str, icon| FieldItem {
        id: id.into(),
        name: name.into(),
        icon,
    };
    FieldExtensions {
        extensions: vec![
            item("ublock", "uBlock Origin", "hand.raised"),
            item("1password", "1Password", "key.fill"),
        ],
        plugin_items: vec![item("notes", "Quick Notes", "pencil")],
    }
}

/// `resolveInput`: a text with a dot and no space is an address, `https://` when it has no scheme; any other text
/// is a search.
fn resolve(text: &str) -> String {
    let text = text.trim();
    if text.contains("://") {
        text.into()
    } else if text.contains('.') && !text.contains(' ') {
        format!("https://{text}")
    } else {
        format!(
            "https://www.google.com/search?q={}",
            text.split_whitespace().collect::<Vec<_>>().join("+")
        )
    }
}

impl PlaceholderField {
    fn tab_mut(&mut self, id: &str) -> Option<&mut PlaceholderTab> {
        self.tabs.iter_mut().find(|t| t.tab.id == id)
    }

    /// Make tab `index` the active one (the tab swipe steps through them).
    pub fn select(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
        }
    }

    fn step(&mut self, tab: &str, back: bool) {
        let Some(t) = self.tab_mut(tab) else { return };
        let (from, to) = if back {
            (&mut t.back, &mut t.forward)
        } else {
            (&mut t.forward, &mut t.back)
        };
        let Some(url) = from.pop() else { return };
        if let Some(now) = t.tab.url.replace(url) {
            to.push(now);
        }
        t.tab.loading = false;
    }
}

impl SidebarFieldSource for PlaceholderField {
    fn active_tab(&self, _window: &str) -> Option<ActiveTab> {
        self.tabs.get(self.active).map(|t| t.tab.clone())
    }

    fn history_availability(&self, tab: &str) -> HistoryAvailability {
        self.tabs
            .iter()
            .find(|t| t.tab.id == tab)
            .map_or_else(HistoryAvailability::default, |t| {
                let back_closes = t.back.is_empty() && t.opened;
                HistoryAvailability {
                    back: !t.back.is_empty() || back_closes,
                    forward: !t.forward.is_empty(),
                    back_closes,
                }
            })
    }

    fn sidebar_side(&self, _window: &str) -> SidebarSide {
        self.side
    }

    fn sidebar_open(&self, _window: &str) -> bool {
        self.open
    }

    fn sidebar_button_shown(&self, _window: &str) -> bool {
        self.sidebar_button
    }

    fn address_button_mode(&self) -> AddressButtons {
        self.buttons
    }

    fn field_extensions(&self, _window: &str) -> FieldExtensions {
        self.extensions.clone()
    }

    fn field_extensions_width(&self, _window: &str, limit: usize) -> f32 {
        let count = self.extensions.extensions.len().min(limit);
        if count == 0 {
            0.0
        } else {
            count as f32 * (EXTENSION_BUTTON + EXTENSION_GAP) - EXTENSION_GAP
        }
    }

    fn plugin_toolbar_shown(&self) -> bool {
        self.plugin_toolbar
    }

    fn navigate(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let url = resolve(text);
        let Some(t) = self.tabs.get_mut(self.active) else {
            return;
        };
        if let Some(now) = t.tab.url.replace(url.clone()) {
            t.back.push(now);
        }
        t.forward.clear();
        t.tab.title = url;
        t.tab.loading = false;
    }

    fn go_back(&mut self, tab: &str) {
        let closes = self.history_availability(tab).back_closes;
        if closes && self.tabs.len() > 1 {
            self.tabs.retain(|t| t.tab.id != tab);
            self.active = self.active.min(self.tabs.len() - 1);
            return;
        }
        self.step(tab, true);
    }

    fn go_forward(&mut self, tab: &str) {
        self.step(tab, false);
    }

    fn reload(&mut self, tab: &str) {
        if let Some(t) = self.tab_mut(tab).filter(|t| t.tab.url.is_some()) {
            t.tab.loading = !t.tab.loading;
            t.tab.progress = if t.tab.loading { 0.35 } else { 0.0 };
        }
    }

    fn toggle_sidebar(&mut self, _window: &str) {
        self.open = !self.open;
    }
}

thread_local! {
    static FIELD: RefCell<PlaceholderField> = RefCell::new(PlaceholderField::default());
    static ANCHOR: RefCell<Option<Rect>> = const { RefCell::new(None) };
}

/// Run `body` on the placeholder source of the UI thread.
// shortcut: one in-memory store per UI thread, replace with the browser, tabs and extension stores when they land.
pub fn with_source<R>(body: impl FnOnce(&mut PlaceholderField) -> R) -> R {
    FIELD.with(|field| body(&mut field.borrow_mut()))
}

/// `setUrlAnchor` (`state/windows/layout.ts`): the field rect in window points, where the command bar opens.
pub fn set_url_anchor(rect: Rect) {
    ANCHOR.with(|anchor| *anchor.borrow_mut() = Some(rect));
}

/// The rect of the last [`set_url_anchor`], else [`placeholder_anchor`].
pub fn url_anchor() -> Rect {
    ANCHOR.with(|anchor| anchor.borrow().unwrap_or_else(placeholder_anchor))
}
