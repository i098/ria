// Ria original, no Ardia source.

//! The model of a shell window: what a host state gives ([`Host`]), the state of the window ([`Ui`]) with its
//! route stack, and the metrics of the chrome.
//!
//! A screen imports [`Host`] from here and never from [`crate::shell`]: the shell draws every screen, so a screen
//! that imports the shell makes a cycle.

use rune::TextEdit;

use crate::provider::Providers;
use crate::route::{Route, Target};
use crate::windows::{Kind, WindowKind};

/// The height of the tab strip row (`TOP_STRIP_HEIGHT`, `tabstrip/tokens.ts:4`).
pub const STRIP_HEIGHT: f32 = crate::tabstrip::chips::tokens::TOP_STRIP_HEIGHT;
/// The space before the first chip: the strip's left in a window whose strip row has no traffic lights
/// (`TopTabStrip.tsx`).
pub const STRIP_LEFT: f32 = 8.0;
/// The least room after the new tab pair, for the strip controls (`TopTabStrip.tsx`, `max(controls + 14, 84)`).
pub const STRIP_RIGHT: f32 = 84.0;
/// The space at the leading and trailing edge of a row.
pub const PAD: f64 = 12.0;
/// The height of the toolbar row (`lib/toolbarRow.ts:14`, regular row).
pub const TOOLBAR_HEIGHT: f32 = crate::ui::theme::TOOLBAR_ROWS[0].height;
/// The space between two controls of a row.
pub const GAP: f64 = 8.0;

/// The key of the page slot: `WindowSpec::page_slot` of the host. The native page shows in its rectangle.
pub const PAGE_SLOT: &str = "page";

/// One route of a window, with the stack that leads to it (`settingsWindows.ts:16-18`).
///
/// Ardia keeps a place per settings window: pane, profile and detail. A [`Route`] carries the same three in one
/// value (`SettingsSite { origin }` is the detail), so the stack is a stack of routes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Router {
    current: Route,
    back: Vec<Route>,
    forward: Vec<Route>,
}

/// Ardia keeps at most 30 places in `back` (`settingsWindows.ts:26`).
const STACK: usize = 30;

impl Default for Router {
    fn default() -> Self {
        Router {
            current: Route::home(),
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

impl Router {
    /// The route that shows.
    pub fn current(&self) -> Route {
        self.current.clone()
    }

    /// Show `route`. The route that showed goes on the back stack; the forward stack is empty, as in `goToSettingsPane`.
    /// A route that shows already does nothing.
    pub fn push(&mut self, route: Route) {
        if route == self.current {
            return;
        }
        let cut = self.back.len().saturating_sub(STACK - 1);
        self.back.drain(..cut);
        self.back.push(std::mem::replace(&mut self.current, route));
        self.forward.clear();
    }

    /// Show `route` in the place of the route that shows, as `replaceSettingsPlace` does. The back stack stays.
    pub fn replace(&mut self, route: Route) {
        if route == self.current {
            return;
        }
        // Ardia drops the top of the back stack when it is the place that replaces it.
        if self.back.last() == Some(&route) {
            self.back.pop();
        }
        self.forward.clear();
        self.current = route;
    }

    /// Step back (`settingsBack`). The route that shows goes on the front of the forward stack.
    pub fn back(&mut self) {
        if let Some(previous) = self.back.pop() {
            self.forward
                .insert(0, std::mem::replace(&mut self.current, previous));
        }
    }

    /// Step forward (`settingsForward`).
    pub fn forward(&mut self) {
        if let Some(next) = self.forward.first().cloned() {
            self.forward.remove(0);
            self.back.push(std::mem::replace(&mut self.current, next));
        }
    }

    /// Leave every screen and show the tab's page. The stacks are empty after it.
    pub fn home(&mut self) {
        self.replace(Route::home());
        self.back.clear();
        self.forward.clear();
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }
}

/// A tab as the strip draws it. The host reads the tabs of the window and gives them to the shell.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct StripTab {
    pub key: String,
    pub title: String,
    pub url: String,
    pub active: bool,
    pub pinned: bool,
    /// The innermost tab group of the tab (`innermostGroupOf`), from the `groups` store of the host.
    pub group: Option<StripGroup>,
    /// The ID of the split view that holds the tab, from the `splits` store of the host.
    pub split: Option<String>,
}

/// A tab group as the strip draws its header (`TabGroup`, `types.ts:106-120`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripGroup {
    pub id: String,
    pub name: String,
    pub color: Option<crate::sidebar::kit::tokens::GroupColor>,
    pub collapsed: bool,
    pub tab_count: usize,
}

/// A press on a tab of the strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StripAction {
    Select(String),
    TogglePin(String),
    Close(String),
    /// "New Group with Tab" of the tab menu (`tabMenu.ts:287`).
    NewGroup(String),
    /// "Remove from Group" of the tab menu (`tabMenu.ts:286` `removeTabsFromGroup`).
    Ungroup(String),
    /// "Open as Split" of the tab menu (`tabMenu.ts:244` `openAsSplit`).
    Split(String),
    /// "Remove from Split View" of the tab menu (`tabMenu.ts:288` `removeTabFromSplit`).
    Unsplit(String),
    /// A press on a group header folds or unfolds the group (`StripGroup.tsx` `updateGroup(id, { collapsed })`).
    ToggleGroup(String),
}

/// A press in the toolbar. The host runs it on the active tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabAction {
    Back,
    Forward,
    Reload,
    NewTab,
    /// The text of the address field, as the user typed it.
    Go(String),
}

/// What a host state gives the screens and the shell. `ria-host-mac` implements it on the state of its Rune layers;
/// the gallery and the tests implement it on a plain state. A host is `'static`, because Rune keeps the handlers of
/// a window for the life of its app.
pub trait Host: 'static {
    fn ui(&self) -> &Ui;
    fn ui_mut(&mut self) -> &mut Ui;
    /// The text of the address field. The field binds it with `on_edit`, so it is a field of the host state itself.
    fn address(&self) -> &TextEdit;
    fn address_mut(&mut self) -> &mut TextEdit;
    /// Whether the active tab can go back and forward.
    fn can_go_back(&self) -> bool;
    fn can_go_forward(&self) -> bool;
    /// The tabs of the browser window (window 1), in the order of the strip, read through `Providers::tabs` (#490).
    fn tabs(&self) -> Vec<StripTab> {
        self.ui()
            .providers
            .tabs()
            .tabs_of(1)
            .into_iter()
            .map(|t| StripTab {
                key: t.row.id,
                title: t.row.title,
                url: t.url,
                active: t.active,
                pinned: t.pinned,
                ..StripTab::default()
            })
            .collect()
    }
    /// Run a press of the strip or of the toolbar. The host posts it to its action queue.
    fn strip(&mut self, action: StripAction);
    fn tab(&mut self, action: TabAction);
    /// A context menu opened or closed. A host whose native page covers the chrome layer draws the open menu in a
    /// layer over the page.
    fn context_menu(&mut self, _open: bool) {}
}

/// The state of one Rune window: the route stack, the overlays that show and the providers.
#[derive(Clone, Default)]
pub struct Ui {
    /// The browser window, the small window or a utility window: it chooses what `crate::shell::view` draws.
    pub kind: WindowKind,
    /// The router of the page area. Its current route is `Route::home()` when the tab's page shows.
    pub router: Router,
    /// The screens that show in the overlay layer, bottom first.
    pub overlays: Vec<Route>,
    /// Which secondary windows the browser window opened.
    pub windows: crate::windows::Windows,
    /// The placeholder data of the screens.
    pub providers: Providers,
    pub find: crate::find::find_bar::FindBar, // The find bar of the window (issue #238).
    pub search_tabs: crate::sidebar::search_tabs::panel::SearchTabsUi, // Search Tabs field and selection (issue #232).
    pub report: crate::report::ReportSource, // The Report a Problem sheet of the window (issue #252).
    pub split: crate::split_view::SplitState, // Split view source, dividers and empty-pane field (issue #236).
    pub hover_card: crate::sidebar::hover_card::card::CardUi, // The query of the hover card's group panel (issue #233).
    pub rows: crate::sidebar::rows::placeholder::RowsUi, // The placeholder store of the sidebar rows (issue #235).
    pub icon_picker: crate::icon_picker::panel::PickerUi, // The field, tab and grid state of the icon picker (issue #231).
    pub bookmark_dialogs: crate::bookmarks::dialogs::source::DialogUi, // The bookmark dialogs and their fields (issue #263).
    pub settings: crate::settings::window::SettingsUi, // Nav, search, sheet and effects of the Settings window (issue #257).
    pub air_traffic: crate::settings::air_traffic::AirTrafficUi, // The link routing rule sheet (issue #269).
    pub surface_kit: crate::plugins::surface_kit::fixture::SurfaceKitUi, // The placeholder plugin surfaces (issue #262).
    pub history: crate::pages::history::HistoryUi, // The query, selection and confirmation of the History page (issue #266).
    pub bookmarks_page: crate::pages::bookmarks::BookmarksPageUi, // The folder, query, selection, drag and undo of the Bookmarks page (issue #288).
    pub downloads_query: rune::TextEdit, // The search query of the Downloads page (issue #290).
    pub autofill: crate::settings::autofill::AutofillUi, // The Saved addresses and Saved cards pages and sheets (issue #271).
    pub connect_account: crate::settings::connect_account::connect_sheet::ConnectUi, // The Connect Account sheet and its fields (issue #272).
    pub bar: crate::omnibox::bar::omnibox::BarUi, // The command bar and its panel (issue #268).
    pub search_engines: crate::settings::search_engines::SearchEnginesUi, // The search engine sheet (issue #275).
    pub profile_extensions: crate::settings::profile_extensions::ExtensionsUi, // The Extensions section and page (issue #278).
    pub passwords: crate::settings::passwords::PasswordsUi, // The query, notes and password sheet of the Passwords page (issue #276).
    pub plugins_pane: crate::settings::plugins::PluginsUi, // The fields and notes of the Settings Plugins pane (issue #277).
    pub create_profile: crate::profiles::create::CreateUi, // The Create a Profile sheet and its fields (issue #283).
    pub filter_lists: crate::settings::filter_lists::FilterListsUi, // The Filter lists page field and notes (issue #274).
    pub tabs_pane: crate::settings::tabs::TabsUi, // The new tab URL draft and the clean-up sheet of the Tabs pane (issue #281).
    pub shortcuts: crate::settings::shortcuts::ShortcutsUi, // The query, filter and recording of the Shortcuts pane (issue #279).
    pub automations: crate::settings::automations::AutomationsUi, // The test link and the app links profile of the Automations pane (issue #294).
    pub general: crate::settings::general::GeneralUi, // The fields, notes and sheet states of the General pane (issue #295).
    pub profiles_pane: crate::settings::profiles::ProfilesUi, // The drafts, export status and bar drag of the Profiles pane (issue #296).
    pub setup_code: rune::TextEdit, // The setup-code field of the onboarding source step (issue #302).
    pub advanced: crate::settings::advanced::AdvancedUi, // The open sheet of the Advanced pane (issue #307).
    pub field_hovered: bool, // The pointer is over the toolbar's address field: its fill and buttons show (issue #483).
}

impl Ui {
    /// Show `route` where it opens: in the card area, in the overlay layer, or in a window of its own.
    /// Returns what the host must do for a window of its own.
    pub fn open(&mut self, route: Route) -> Option<Kind> {
        match route.target() {
            Target::Page | Target::Chrome => self.router.push(route.clone()),
            Target::Overlay => {
                // A screen that shows already comes to the top; Ardia mounts one instance of each overlay.
                self.overlays.retain(|shown| *shown != route);
                self.overlays.push(route.clone());
                // `openFind`: the bar of the page's tab takes the focus and searches its query again.
                if route == Route::Find
                    && let Some(tab) = crate::find::find_bar::page_tab(self)
                {
                    self.find
                        .open(&mut *self.providers.find().borrow_mut(), &tab, false);
                }
            }
            Target::Window => {}
        }
        match self.windows.open(&route) {
            crate::windows::Open::Create => crate::windows::Kind::of(&route),
            _ => None,
        }
    }

    /// Start a command's route.
    pub fn command(&mut self, command: crate::entry::Command) -> Option<Kind> {
        if command.is_tab_action() {
            return None;
        }
        self.open(command.route())
    }

    /// Close the overlay that shows on top.
    pub fn dismiss(&mut self) {
        self.overlays.pop();
    }

    /// Close every overlay.
    pub fn dismiss_all(&mut self) {
        self.overlays.clear();
    }

    /// Whether the overlay layer must draw.
    pub fn overlay_visible(&self) -> bool {
        !self.overlays.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_router_keeps_a_small_stack() {
        let mut router = Router::default();
        assert_eq!(router.current(), Route::home());
        router.push(Route::SettingsGeneral);
        router.push(Route::SettingsAppearance);
        assert_eq!(router.current(), Route::SettingsAppearance);
        assert!(router.can_go_back());
        router.back();
        assert_eq!(router.current(), Route::SettingsGeneral);
        assert!(router.can_go_forward());
        router.forward();
        assert_eq!(router.current(), Route::SettingsAppearance);
        // A push after a back empties the forward stack.
        router.back();
        router.push(Route::SettingsTabs);
        assert!(!router.can_go_forward());
        assert_eq!(router.back, [Route::home(), Route::SettingsGeneral]);
    }

    #[test]
    fn push_replace_and_home_follow_ardia() {
        let mut router = Router::default();
        router.push(Route::SettingsProfiles);
        router.push(Route::SettingsSite {
            origin: "a.com".into(),
        });
        // `replaceSettingsPlace`: the detail changes, and the top of the back stack goes when it is the new place.
        router.replace(Route::SettingsProfiles);
        assert_eq!(router.back, [Route::home()]);
        assert_eq!(router.forward, Vec::<Route>::new());
        // A route that shows already does nothing.
        router.replace(Route::SettingsProfiles);
        router.push(Route::SettingsProfiles);
        assert_eq!(router.back, [Route::home()]);
        router.home();
        assert_eq!(router.current(), Route::home());
        assert!(!router.can_go_back() && !router.can_go_forward());
    }

    #[test]
    fn the_back_stack_keeps_30_places() {
        let mut router = Router::default();
        for _ in 0..40 {
            router.push(Route::SettingsGeneral);
            router.push(Route::SettingsAdvanced);
        }
        assert_eq!(router.back.len(), 30);
    }

    #[test]
    fn open_puts_a_route_where_it_shows() {
        let mut ui = Ui::default();
        // The card area.
        ui.open(Route::HistoryPage);
        assert_eq!(ui.router.current(), Route::HistoryPage);
        assert!(ui.overlays.is_empty());
        // The overlay layer: bottom first, one instance of each, the last one on top.
        ui.open(Route::Find);
        ui.open(Route::CommandBar);
        ui.open(Route::Find);
        assert_eq!(ui.overlays, [Route::CommandBar, Route::Find]);
        assert!(ui.overlay_visible());
        ui.dismiss();
        ui.dismiss();
        assert!(!ui.overlay_visible());
        // A window of its own opens once.
        assert_eq!(ui.open(Route::Settings), Some(Kind::Settings));
        assert_eq!(
            ui.open(Route::Settings),
            None,
            "the window is open: show it"
        );
        assert_eq!(
            ui.router.current(),
            Route::HistoryPage,
            "a window does not change the browser window"
        );
        // A tab action opens no screen.
        assert_eq!(ui.command(crate::entry::Command::NewTab), None);
        assert_eq!(ui.command(crate::entry::Command::Settings), None);
        assert_eq!(ui.command(crate::entry::Command::Find), None);
        assert_eq!(ui.overlays.last(), Some(&Route::Find));
    }
}
