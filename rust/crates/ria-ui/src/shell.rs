// Ria original, no Ardia source.

//! The window layout of `App.tsx` (`BrowserWindowRoot`, `BrowserWindow` at `:44-135`) and the route stack.
//!
//! - [`Router`] is the small stack of a window (`state/settings/settingsWindows.ts:22-47`): push, back, forward,
//!   replace. [`Ui`] holds it, the overlay stack and the placeholder [`Providers`].
//! - [`Host`] is what a host state gives the shell: its [`Ui`], the tab strip, the address field and the tab actions.
//! - [`view`] draws the browser window: the chrome column (strip area, toolbar row, page slot `page`), the card that
//!   the route fills, and the overlay stack. [`overlay`] draws the overlay layer.
//!
//! The handlers of every element are typed on the host state `S`, because Rune gives a handler the state of its app.

use rune::tok::{self, type_};
use rune::{Color, Cx, El, TextEdit, col, edit_access, el, row, text, text_input};

use crate::provider::Providers;
use crate::route::{Route, Target};
use crate::windows::{Kind, WindowKind};

/// The height of the tab strip row.
pub const STRIP_HEIGHT: f32 = 44.0;
/// The height of the toolbar row.
pub const TOOLBAR_HEIGHT: f32 = 40.0;
/// The space at the leading and trailing edge of the strip and of the toolbar.
pub const PAD: f64 = 12.0;
/// The space between two tab groups, and between two toolbar controls.
pub const GAP: f64 = 8.0;
/// The space between the three buttons of one tab group.
pub const INNER_GAP: f64 = 4.0;
/// The width of a tab's select button, of its pin button, of its close button and of a toolbar control.
pub const TAB_W: f64 = 112.0;
pub const PIN_W: f64 = 40.0;
pub const CLOSE_W: f64 = 28.0;
pub const NAV_W: f64 = 32.0;
/// The height of every strip and toolbar control.
pub const BUTTON_H: f64 = 28.0;
/// The characters of a tab title before the strip cuts it with an ellipsis.
pub const TITLE_CHARS: usize = 12;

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
        self.current
    }

    /// Show `route`. The route that showed goes on the back stack; the forward stack is empty, as in `goToSettingsPane`.
    /// A route that shows already does nothing.
    pub fn push(&mut self, route: Route) {
        if route == self.current {
            return;
        }
        self.back.push(self.current);
        let cut = self.back.len().saturating_sub(STACK);
        self.back.drain(..cut);
        self.forward.clear();
        self.current = route;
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
            self.forward.insert(0, self.current);
            self.current = previous;
        }
    }

    /// Step forward (`settingsForward`).
    pub fn forward(&mut self) {
        if let Some(next) = self.forward.first().copied() {
            self.forward.remove(0);
            self.back.push(self.current);
            self.current = next;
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripTab {
    pub key: String,
    pub title: String,
    pub active: bool,
    pub pinned: bool,
}

/// A press on a tab of the strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StripAction {
    Select(String),
    TogglePin(String),
    Close(String),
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

/// What a host state gives the shell. `ria-host-mac` implements it on the state of its Rune layers; the gallery and
/// the tests implement it on a plain state. A host is `'static`, because Rune keeps the handlers of a window for
/// the life of its app.
pub trait Host: 'static {
    fn ui(&self) -> &Ui;
    fn ui_mut(&mut self) -> &mut Ui;
    /// The text of the address field. The field binds it with `on_edit`, so it is a field of the host state itself.
    fn address(&self) -> &TextEdit;
    fn address_mut(&mut self) -> &mut TextEdit;
    /// Whether the active tab can go back and forward.
    fn can_go_back(&self) -> bool;
    fn can_go_forward(&self) -> bool;
    /// The tabs of the window, in the order of the strip.
    fn tabs(&self) -> Vec<StripTab>;
    /// Run a press of the strip or of the toolbar. The host posts it to its action queue.
    fn strip(&mut self, action: StripAction);
    fn tab(&mut self, action: TabAction);
}

/// The state of one Rune window: the route stack, the overlays that show and the providers.
#[derive(Clone, Default)]
pub struct Ui {
    /// The browser window, the small window or a utility window: it chooses what [`view`] draws.
    pub kind: WindowKind,
    /// The router of the page area. Its current route is `Route::home()` when the tab's page shows.
    pub router: Router,
    /// The screens that show in the overlay layer, bottom first.
    pub overlays: Vec<Route>,
    /// Which secondary windows the browser window opened.
    pub windows: crate::windows::Windows,
    /// The placeholder data of the screens.
    pub providers: Providers,
}

impl Ui {
    /// Show `route` where it opens: in the card area, in the overlay layer, or in a window of its own.
    /// Returns what the host must do for a window of its own.
    pub fn open(&mut self, route: Route) -> Option<Kind> {
        match route.target() {
            Target::Page | Target::Chrome => self.router.push(route),
            Target::Overlay => {
                // A screen that shows already comes to the top; Ardia mounts one instance of each overlay.
                self.overlays.retain(|shown| *shown != route);
                self.overlays.push(route);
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

/// The routes that Ardia draws over a page, bottom first: the order of `App.tsx:103-135`, and of
/// `PageOverlays.tsx:70-100` for the overlays of one page. A route that is not in the list draws above them.
const OVERLAY_ORDER: &[Route] = &[
    Route::PageOverlays,
    Route::Find,
    Route::SitePrompts,
    Route::SitePageOverlays,
    Route::SiteControls,
    Route::SharePicker,
    Route::SwipeOverlays,
    Route::CommandBar,
    Route::BookmarkFolderMenus,
    Route::DownloadsPopover,
    Route::ExtensionSurfaces,
    Route::ToolbarExtensions,
    Route::MediaPlayers,
    Route::BookmarkDialog,
    Route::CreateProfile,
    Route::ProfileIconPicker,
    Route::Sidebar,
    Route::SidebarAddressBar,
    Route::SidebarHoverCard,
    Route::SidebarIconPicker,
    Route::SidebarLiveFolders,
    Route::SidebarPinned,
    Route::SidebarTabList,
    Route::SidebarTabRows,
    Route::SearchTabs,
    Route::TabSwitcher,
    Route::SplitView,
    Route::Onboarding,
    Route::OnboardingHome,
    Route::OnboardingIntro,
    Route::OnboardingLayout,
    Route::OnboardingLook,
    Route::OnboardingOutro,
    Route::OnboardingPins,
    Route::OnboardingPlugins,
    Route::OnboardingPrivacy,
    Route::OnboardingSetupCode,
    Route::OnboardingSetupCodeOutro,
    Route::OnboardingSource,
    Route::OnboardingTabs,
    Route::ToolTour,
    Route::ReportSheet,
    Route::Peek,
    Route::IconPicker,
    Route::ContextMenus,
    Route::PluginChrome,
    Route::PluginConsent,
    Route::PluginQuickPick,
    Route::PluginSidePanel,
    Route::PluginSurfaceActions,
    Route::MeetingAlert,
];

/// The overlay layer draws the screens that show, in the order of Ardia (`App.tsx`), each on top of the one before.
pub fn overlay<S: Host>(state: &S, dark: bool, cx: &mut Cx<S>) -> El {
    let ui = state.ui();
    let mut shown = ui.overlays.clone();
    shown.sort_by_key(|route| {
        OVERLAY_ORDER
            .iter()
            .position(|ordered| ordered == route)
            .unwrap_or(OVERLAY_ORDER.len())
    });
    let layer = col()
        .key("overlays")
        .w_full()
        .h_full()
        .fill(Color::TRANSPARENT);
    layer.children(shown.iter().map(|route| screen(state, *route, dark, cx)))
}

/// The root of a window (`WindowRoot` of `App.tsx:33-41`): the small window and the utility windows draw only
/// their screen; the browser window draws the shell. The kind of the window chooses.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let ui = state.ui();
    match ui.kind {
        WindowKind::Browser => browser_window(state, cx),
        WindowKind::Small => crate::little_ardia::view(state, cx),
        WindowKind::Utility(kind) => {
            let dark = cx.system_dark();
            let root = match kind {
                Kind::Settings => crate::settings::window::view(state, cx),
                Kind::Import => crate::import::window::view(state, cx),
                Kind::LittleArdia => crate::little_ardia::view(state, cx),
            };
            el().key("utility").w_full().h_full().child(root)
        }
    }
}

/// `BrowserWindow`: the backdrop, the chrome column (strip area, toolbar row, the page slot or the card of the
/// route), and the overlay stack above the page (`App.tsx:103-135`).
fn browser_window<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let ui = state.ui();
    let dark = cx.system_dark();
    let theme = tok::theme(dark);
    let route = ui.router.current();
    let tabs = state
        .tabs()
        .into_iter()
        .fold(row().gap(GAP as f32), |tabs, tab| {
            tabs.child(tab_group(tab, dark))
        });
    col()
        .key("window")
        .w_full()
        .h_full()
        // Transparent as the host drew it: the page of the tab is a native view that shows in the page slot.
        .fill(Color::TRANSPARENT)
        .child(tabs.w_full().h(STRIP_HEIGHT).px(PAD as f32).center_y())
        .child(toolbar(state, dark))
        .child(card(state, route, dark, cx))
        .child(overlay(state, dark, cx))
}

/// What shows under the toolbar: the tab's page in its slot, or the screen of the route.
fn card<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    if route == Route::home() {
        // The page slot: `WindowSpec::page_slot` of the host. Its rectangle is where the native page shows.
        el().key(PAGE_SLOT).w_full().grow(1.0)
    } else {
        el().key("card")
            .w_full()
            .grow(1.0)
            .child(screen(state, route, dark, cx))
    }
}

/// One screen: the `view` of the module of the route, over the placeholder providers of the window.
fn screen<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::KitGallery => crate::ui::gallery::view(state, cx),
        Route::SettingsFormGallery => crate::settings::form::view(state, cx),
        Route::SettingsThemeGallery => crate::settings::theme::view(state, cx),
        Route::Settings => crate::settings::index::view(state, cx),
        Route::SettingsGeneral => crate::settings::general::view(state, cx),
        Route::SettingsProfiles => crate::settings::profiles::view(state, cx),
        Route::SettingsTabs => crate::settings::tabs::view(state, cx),
        Route::SettingsAppearance => crate::settings::appearance::view(state, cx),
        Route::SettingsAutomations => crate::settings::automations::view(state, cx),
        Route::SettingsPlugins => crate::settings::plugins::view(state, cx),
        Route::SettingsPlugin { .. } => crate::plugins::page::view(state, cx),
        Route::SettingsShortcuts => crate::settings::shortcuts::view(state, cx),
        Route::SettingsAdvanced => crate::settings::advanced::view(state, cx),
        Route::SettingsAirTraffic => crate::settings::air_traffic::view(state, cx),
        Route::SettingsAddresses | Route::SettingsCards => {
            crate::settings::autofill::view(state, cx)
        }
        Route::SettingsConnectAccount => crate::settings::connect_account::view(state, cx),
        Route::SettingsCrashDetails => crate::settings::crash_details::view(state, cx),
        Route::SettingsFilterLists => crate::settings::filter_lists::view(state, cx),
        Route::SettingsOtherEngines => crate::settings::search_engines::view(state, cx),
        Route::SettingsPasswords => crate::settings::passwords::view(state, cx),
        Route::SettingsExtension { .. } => crate::settings::profile_extensions::view(state, cx),
        Route::SettingsSites | Route::SettingsSite { .. } => {
            crate::settings::sites::view(state, cx)
        }
        Route::BookmarksBar => crate::bookmarks::bar::view(state, cx),
        Route::BookmarkDialog => crate::bookmarks::dialogs::view(state, cx),
        Route::BookmarkFolderMenus => crate::bookmarks::folder_menus::view(state, cx),
        Route::AppMenu => crate::commands::view(state, cx),
        Route::DevTools => crate::dev::view(state, cx),
        Route::DownloadsPopover => crate::downloads::view(state, cx),
        Route::ExtensionSurfaces => crate::extensions::surfaces::view(state, cx),
        Route::ToolbarExtensions => crate::extensions::toolbar::view(state, cx),
        Route::Find => crate::find::view(state, cx),
        Route::IconPicker => crate::icon_picker::view(state, cx),
        Route::Import => crate::import::window::view(state, cx),
        Route::LittleArdia => crate::little_ardia::view(state, cx),
        Route::MeetingAlert => crate::live::view(state, cx),
        Route::MediaPlayers => crate::media::players::view(state, cx),
        Route::SharePicker => crate::media::share::view(state, cx),
        Route::ContextMenus => crate::menus::view(state, cx),
        Route::NewTab => crate::ntp::page::view(state, cx),
        Route::Onboarding => crate::onboarding::frame::view(state, cx),
        Route::OnboardingHome => crate::onboarding::home::view(state, cx),
        Route::OnboardingIntro => crate::onboarding::intro::view(state, cx),
        Route::OnboardingLayout | Route::OnboardingTabs => {
            crate::onboarding::layout::view(state, cx)
        }
        Route::OnboardingLook => crate::onboarding::look::view(state, cx),
        Route::OnboardingOutro | Route::OnboardingSetupCodeOutro => {
            crate::onboarding::outro::view(state, cx)
        }
        Route::OnboardingPins => crate::onboarding::pins::view(state, cx),
        Route::OnboardingPlugins => crate::onboarding::plugins::view(state, cx),
        Route::OnboardingPreviewGallery => crate::onboarding::preview_window::view(state, cx),
        Route::OnboardingPrivacy => crate::onboarding::privacy::view(state, cx),
        Route::OnboardingSetupCode | Route::OnboardingSource => {
            crate::onboarding::source::view(state, cx)
        }
        Route::ToolTour => crate::onboarding::tour::view(state, cx),
        Route::Peek => crate::peek::view(state, cx),
        Route::PluginChrome => crate::plugins::chrome::view(state, cx),
        Route::PluginConsent => crate::plugins::consent::view(state, cx),
        Route::PluginPage => crate::plugins::page::view(state, cx),
        Route::PluginQuickPick => crate::plugins::overlays::view(state, cx),
        Route::PluginSidePanel => crate::plugins::side_panel::view(state, cx),
        Route::PluginSurfaceActions => crate::plugins::surface_runtime::view(state, cx),
        Route::PluginSurfaceGallery => crate::plugins::surface_kit::view(state, cx),
        Route::CreateProfile => crate::profiles::create::view(state, cx),
        Route::ProfileIconPicker => crate::profiles::switcher::view(state, cx),
        Route::ReportSheet => crate::report::view(state, cx),
        Route::BookmarksPage => crate::pages::bookmarks::view(state, cx),
        Route::ClearDataDialog => crate::pages::clear_data::view(state, cx),
        Route::DownloadsPage => crate::pages::downloads::view(state, cx),
        Route::HistoryPage => crate::pages::history::view(state, cx),
        Route::SidebarAddressBar => crate::sidebar::address_bar::view(state, cx),
        Route::SidebarHoverCard => crate::sidebar::hover_card::view(state, cx),
        Route::SidebarIconPicker => crate::sidebar::icon_picker::view(state, cx),
        Route::SidebarLiveFolders => crate::sidebar::live::view(state, cx),
        Route::SidebarPinned => crate::sidebar::pinned::view(state, cx),
        Route::SidebarTabList => crate::sidebar::list::view(state, cx),
        Route::SidebarTabRows => crate::sidebar::rows::view(state, cx),
        Route::SearchTabs => crate::sidebar::search_tabs::view(state, cx),
        Route::TabSwitcher => crate::sidebar::tab_switcher::view(state, cx),
        Route::Sidebar => crate::sidebar::frame::view(state, cx),
        Route::SiteControls => crate::site::controls::view(state, cx),
        Route::SitePageOverlays => crate::site::page_overlays::view(state, cx),
        Route::SitePrompts => crate::site::prompts::view(state, cx),
        Route::SplitView => crate::split_view::view(state, cx),
        Route::CommandBar => crate::omnibox::bar::view(state, cx),
        // The parts of the chrome of issues #313 to #324 own their files; the shell draws them when they land.
        _ => pending(route, dark),
    }
}

/// A route whose screen issue did not land: its name, so a user who opens it with `RIA_OPEN` sees that the scaffold
/// took the route and the screen is not built.
fn pending(route: Route, dark: bool) -> El {
    let theme = tok::theme(dark);
    col()
        .key("pending")
        .w_full()
        .h_full()
        .center()
        .child(text(route.name()).font(type_::TITLE).color(theme.text))
        .child(
            text("This screen is not built yet.")
                .font(type_::BODY)
                .color(theme.text_secondary),
        )
}

/// The toolbar row: back, forward, reload and new tab, then the address field. A key such as `back` is the name a
/// test finds the control by.
fn toolbar<S: Host>(state: &S, dark: bool) -> El {
    let theme = tok::theme(dark);
    let tool = |key: &'static str,
                label: &'static str,
                caption: &'static str,
                enabled: bool,
                action: TabAction| {
        let tool = button(dark, key, "button", label, NAV_W, false, caption);
        if enabled {
            tool.on_press(move |state: &mut S| state.tab(action.clone()))
        } else {
            tool.disabled(true).opacity(0.4)
        }
    };
    let field = text_input(state.address(), type_::BODY)
        .single_line()
        .key("address")
        .label("Address")
        .grow(1.0)
        .min_w(0.0)
        .color(theme.text)
        .placeholder("Search or enter address", theme.text_secondary)
        .caret(theme.text, tok::accent(0, dark).alpha(0.4))
        .on_edit(edit_access(|state: &mut S| state.address_mut()))
        .on_submit(|state: &mut S, _| {
            let text = state.address().text.clone();
            state.tab(TabAction::Go(text));
        });
    row()
        .w_full()
        .h(TOOLBAR_HEIGHT)
        .px(PAD as f32)
        .gap(GAP as f32)
        .center_y()
        .child(tool(
            "back",
            "Back",
            "\u{2190}",
            state.can_go_back(),
            TabAction::Back,
        ))
        .child(tool(
            "forward",
            "Forward",
            "\u{2192}",
            state.can_go_forward(),
            TabAction::Forward,
        ))
        .child(tool(
            "reload",
            "Reload",
            "\u{21bb}",
            true,
            TabAction::Reload,
        ))
        .child(tool("new-tab", "New tab", "+", true, TabAction::NewTab))
        .child(
            row()
                .h(BUTTON_H as f32)
                .grow(1.0)
                .min_w(0.0)
                .px(10.0)
                .radius(8.0)
                .fill(theme.control_off)
                .center_y()
                .child(field)
                // A key event needs the key window, so an assistive client cannot press Return while Ria runs in the
                // background. This control takes the same action and draws nothing: zero size, no gap, no padding.
                .child(
                    el().key("go")
                        .role("button")
                        .label("Go")
                        .size(0.0, 0.0)
                        .on_press(|state: &mut S| {
                            let text = state.address().text.clone();
                            state.tab(TabAction::Go(text));
                        }),
                ),
        )
}

/// One rounded control of the strip or the toolbar; `on` fills it with the accent.
fn button(
    dark: bool,
    key: &str,
    role: &'static str,
    label: &str,
    width: f64,
    on: bool,
    caption: &str,
) -> El {
    let theme = tok::theme(dark);
    let fill = if on {
        tok::accent(0, dark)
    } else {
        theme.control_off
    };
    el().key(key)
        .role(role)
        .label(label)
        .focusable(true)
        .h(BUTTON_H as f32)
        .w(width as f32)
        .radius(8.0)
        .fill(fill)
        .center()
        .child(text(caption).font(type_::LABEL).color(theme.text))
}

fn tab_group<S: Host>(tab: StripTab, dark: bool) -> El {
    let group = |name: &str, role: &'static str, label: String, width, on, caption: &str| {
        button(
            dark,
            &format!("{name}:{}", tab.key),
            role,
            &label,
            width,
            on,
            caption,
        )
    };
    let (select, pin, close) = (
        strip_key(&tab.key, StripAction::Select),
        strip_key(&tab.key, StripAction::TogglePin),
        strip_key(&tab.key, StripAction::Close),
    );
    row()
        .gap(INNER_GAP as f32)
        .child(
            group(
                "select",
                "tab",
                tab.title.clone(),
                TAB_W,
                tab.active,
                &short(&tab.title),
            )
            .focus_selected(tab.active)
            .checked(tab.active)
            .on_press(select),
        )
        .child(
            group(
                "pin",
                "button",
                format!("{} {}", if tab.pinned { "Unpin" } else { "Pin" }, tab.title),
                PIN_W,
                tab.pinned,
                if tab.pinned { "Pinned" } else { "Pin" },
            )
            .on_press(pin),
        )
        .child(
            group(
                "close",
                "button",
                format!("Close {}", tab.title),
                CLOSE_W,
                false,
                "x",
            )
            .on_press(close),
        )
}

/// The press handler that sends `make(key)` through the host.
fn strip_key<S: Host>(key: &str, make: fn(String) -> StripAction) -> impl Fn(&mut S) + 'static {
    let key = key.to_owned();
    move |state: &mut S| state.strip(make(key.clone()))
}

fn short(title: &str) -> String {
    if title.chars().count() <= TITLE_CHARS {
        return title.to_owned();
    }
    let head: String = title.chars().take(TITLE_CHARS - 1).collect();
    format!("{head}\u{2026}")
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

    #[test]
    fn overlays_draw_in_the_order_of_ardia() {
        let mut ui = Ui::default();
        for route in [
            Route::ReportSheet,
            Route::Find,
            Route::CommandBar,
            Route::BookmarkDialog,
            Route::Onboarding,
        ] {
            ui.open(route);
        }
        let mut shown = ui.overlays.clone();
        shown.sort_by_key(|route| {
            OVERLAY_ORDER
                .iter()
                .position(|ordered| ordered == route)
                .unwrap_or(OVERLAY_ORDER.len())
        });
        // `App.tsx`: the command panel, the window overlays, the onboarding overlay, the report sheet.
        assert_eq!(
            shown,
            [
                Route::Find,
                Route::CommandBar,
                Route::BookmarkDialog,
                Route::Onboarding,
                Route::ReportSheet
            ]
        );
    }

    #[test]
    fn every_overlay_route_has_a_place_in_the_order() {
        for route in Route::all() {
            if route.target() == Target::Overlay {
                assert!(OVERLAY_ORDER.contains(&route), "{route:?}");
            }
        }
    }
}
