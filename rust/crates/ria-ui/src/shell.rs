// Ria original, no Ardia source.

//! The window layout of `App.tsx` (`BrowserWindowRoot`, `BrowserWindow` at `:44-135`): the drawing of a window
//! over the model of [`crate::host`].
//!
//! - [`view`] draws the browser window: the sidebar (`crate::sidebar::window`), the chrome column (toolbar row,
//!   bookmarks bar, page slot `page`), the card that the route fills, and the overlay stack. [`overlay`] draws the
//!   overlay layer.
//!
//! The handlers of every element are typed on the host state `S`, because Rune gives a handler the state of its app.
//! The shell draws every screen, so a screen imports [`crate::host::Host`] and never this module.

use std::rc::Rc;

use ria_state::shared::toolbar_row::{ToolbarTrailingOptions, toolbar_row_of, toolbar_trailing};
use ria_state::shared::window_layout::{CARD_INSET, PageFrame, page_frame_of};
use rune::tok;
use rune::{Color, Cx, El, TextStyle, col, edit_access, el, row, text, text_input};

use crate::host::{
    Host, PAGE_SLOT, STRIP_HEIGHT, STRIP_LEFT, STRIP_RIGHT, StripAction, StripGroup, StripTab,
    TabAction,
};
use crate::plugins::chrome::page_bar_buttons::icon_palette;
use crate::route::Route;
use crate::sidebar::hover_card::placeholder::CardTab;
use crate::sidebar::kit::tokens::sidebar_tokens;
use crate::sidebar::rows::placeholder::CloseControl;
use crate::tabstrip::chips::new_tab_button::new_tab_button;
use crate::tabstrip::chips::placeholder_chips::with_chips;
use crate::tabstrip::chips::tab_chip::{ChipFacts, host_chip};
use crate::tabstrip::chips::tokens::{GAP as CHIP_GAP, MAX_CHIP};
use crate::tabstrip::groups::group::strip_group_icon;
use crate::tabstrip::groups::split_chip::split_chip;
use crate::tabstrip::groups::state::{Group, GroupStore, GroupTab, StripMember};
use crate::tabstrip::surface::layout::{WidthsInput, strip_tab_widths};
use crate::tabstrip::surface::tokens::{
    COMPACT_CHIP, GROUP_CHIP_PAD, GROUP_TITLE_GAP, ITEM_HEIGHT, ITEM_TOP, NEW_TAB_ROOM,
    SELECTED_MIN_CHIP, TITLED_CHIP, tab_radius,
};
use crate::toolbar::bar::handlers::tooltip;
use crate::toolbar::bar::tokens::{GLYPH, HISTORY_GLYPH, SYMBOL_BOX};
use crate::toolbar::bar::toolbar::{geometry, url_text_left};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconLook, Lit};
use crate::ui::primitives::{Divider, Text, symbol};
use crate::ui::theme::look::{self, TypeSize, WeightName};
use crate::ui::theme::{TOOLBAR_ROWS, Theme, ToolbarPalette, theme_for, toolbar_palette};
use crate::windows::{Kind, WindowKind};

/// The corner radius of an Ardia window (`ArdiaTrafficLights.mm:27-28` `WindowCornerRadius`, before it measures).
const WINDOW_RADIUS: f64 = 19.0;

/// The key of the toolbar address field plate, the anchor of the command panel (`setUrlAnchor`, `Toolbar.tsx`).
pub const URL_FIELD: &str = "url-field";

/// The routes that Ardia draws over a page, bottom first: the order of `App.tsx:103-135`, and of
/// `PageOverlays.tsx:70-100` for the overlays of one page. A route that is not in the list draws above them.
const OVERLAY_ORDER: &[Route] = &[
    Route::PageOverlays,
    Route::Find,
    Route::SharePicker,
    Route::SwipeOverlays,
    Route::CommandBar,
    Route::BookmarkFolderMenus,
    Route::DownloadsPopover,
    Route::ExtensionSurfaces,
    Route::MediaPlayers,
    Route::BookmarkDialog,
    Route::CreateProfile,
    Route::SidebarIconPicker,
    Route::SearchTabs,
    Route::TabSwitcher,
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
    Route::PluginChrome,
    Route::PluginConsent,
    Route::PluginQuickPick,
    Route::PluginSidePanel,
];

/// The overlay routes whose screen is a full canvas of samples (a gallery, the sidebar column, a page with its
/// triggers), not a panel that floats over the page (issue #445). They open and close as overlays, but draw in the
/// card area in place of the page, so they never cover the strip, the toolbar or the page.
const CARD_OVERLAYS: &[Route] = &[
    Route::KitGallery,
    Route::SettingsFormGallery,
    Route::SettingsThemeGallery,
    Route::ContextMenus,
    Route::MeetingAlert,
    Route::OnboardingPreviewGallery,
    Route::PluginPage,
    Route::PluginSurfaceActions,
    Route::ProfileIconPicker,
    Route::SplitView,
    Route::SiteControls,
    Route::SitePageOverlays,
    Route::SitePrompts,
    Route::ToolbarExtensions,
    Route::Sidebar,
    Route::SidebarAddressBar,
    Route::SidebarHoverCard,
    Route::SidebarLiveFolders,
    Route::SidebarPinned,
    Route::SidebarTabList,
    Route::SidebarTabRows,
];

/// Whether an overlay route floats over the page, so a host whose native page covers the chrome draws it above.
pub fn floats(route: &Route) -> bool {
    !CARD_OVERLAYS.contains(route)
}

/// The overlay layer draws the screens that show, in the order of Ardia (`App.tsx`), each on top of the one before.
/// A route of [`CARD_OVERLAYS`] draws in the card instead.
pub fn overlay<S: Host>(state: &S, dark: bool, cx: &mut Cx<S>) -> El {
    let ui = state.ui();
    let mut shown: Vec<Route> = ui
        .overlays
        .iter()
        .filter(|route| !CARD_OVERLAYS.contains(route))
        .cloned()
        .collect();
    shown.sort_by_key(|route| {
        OVERLAY_ORDER
            .iter()
            .position(|ordered| ordered == route)
            .unwrap_or(OVERLAY_ORDER.len())
    });
    // Out of flow above the window: in the column, a full-height layer took the height of the route's card.
    let layer = col()
        .key("overlays")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::TRANSPARENT);
    layer.children(
        shown
            .into_iter()
            .map(|route| screen(state, route, dark, cx)),
    )
}

/// The root of a window (`WindowRoot` of `App.tsx:33-41`): the small window and the utility windows draw only
/// their screen; the browser window draws the shell. The kind of the window chooses.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let ui = state.ui();
    match ui.kind {
        WindowKind::Browser => browser_window(state, cx),
        WindowKind::Small => crate::little_ardia::view(state, cx),
        WindowKind::Utility(kind) => {
            let root = match kind {
                Kind::Settings => crate::settings::window::view(state, cx),
                Kind::Import => crate::import::window::view(state, cx),
                Kind::LittleArdia => crate::little_ardia::view(state, cx),
            };
            el().key("utility").w_full().h_full().child(root)
        }
    }
}

/// The poll hook of a window (`AppSpec::poll`): the timers of the screens that the window draws. True when the state
/// changed. The Settings window shows no pane until its pane hold runs (issue #455).
pub fn poll<S: Host>(state: &mut S, _now: f64, tx: &mut rune::Tx) -> bool {
    match state.ui().kind {
        WindowKind::Utility(Kind::Settings) => {
            crate::settings::window::window::poll(state, tx)
                | crate::settings::general::poll(state, tx)
        }
        _ => false,
    }
}

/// The frame of the content card: inset `CARD_INSET` from the window edges, radius concentric with the window
/// (`windowLayout.ts:56-66`). The host rounds the native page to it.
pub fn content_card() -> PageFrame {
    page_frame_of(CARD_INSET, WINDOW_RADIUS, None)
}

/// `BrowserWindow`: the backdrop, the sidebar of the default layout (`tabLayout: "sidebar"`, `settings.ts:68`) at
/// the left, the content card (toolbar row, bookmarks bar, the page slot or the card of the route) beside it, and
/// the overlay stack above the page (`App.tsx:103-135`).
///
/// The backdrop is the plum window tint, top to bottom (`App.tsx:97` `WindowBackdrop`, `theme.windowTint` of
/// `windowTint.ts:17-24`). The content card is the `TabPane` (`TabPane.tsx:135-143`): `theme.card` with no border
/// and no shadow, inset `CARD_INSET` from the window edges and rounded concentric with the window
/// (`windowLayout.ts:56-66`). Change from Ardia: no grain. The packaged Linux build of Ardia draws none
/// (`expo-windows/src/views/backdrop.tsx:79`), and Rune has no grain fill.
fn browser_window<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let ui = state.ui();
    let dark = cx.system_dark();
    let route = ui.router.current();
    let theme = theme_for(if dark { "plum:dark" } else { "plum:light" }, None);
    let [top, bottom] = theme.window_tint;
    let radius = content_card().radius as f32;
    let inset = CARD_INSET as f32;
    // `tabLayout` (`settings.ts:68`): the sidebar by default, the top strip when the menu turns the sidebar off.
    let in_sidebar = crate::menus::source::read(|s| s.settings.tabs_in_sidebar);
    let content = col()
        .key("content-card")
        .w_full()
        .grow(1.0)
        .fill(theme.roles.card)
        .radius(radius)
        .clip_rounded(radius)
        .child(toolbar(state, dark))
        // The bookmarks bar is a child of the column (`TabPane.tsx:150`), so the page starts below it.
        .child(crate::bookmarks::bar::view(state, cx))
        .child(card(state, route, dark, cx));
    col()
        .key("window")
        .w_full()
        .h_full()
        .fill(top)
        .gradient(top, bottom)
        .child(if in_sidebar {
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(crate::sidebar::window::view(state))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .pt(inset)
                        .pr(inset)
                        .pb(inset)
                        .child(content),
                )
        } else {
            let strip = tab_strip::<S>(
                state.tabs(),
                &theme,
                cx.layout_size("window").map_or(1360.0, |[w, _]| w),
            );
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(strip)
                .child(col().w_full().grow(1.0).px(inset).pb(inset).child(content))
        })
        .child(overlay(state, dark, cx))
}

/// What shows under the toolbar: the tab's page in its slot, or the screen of the route. The last opened route of
/// [`CARD_OVERLAYS`] takes the place of both, so the page slot goes and the host hides the native page.
fn card<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    let shown = state
        .ui()
        .overlays
        .iter()
        .rev()
        .find(|shown| CARD_OVERLAYS.contains(shown))
        .cloned()
        .unwrap_or(route);
    if shown == Route::home() {
        // The page slot: `WindowSpec::page_slot` of the host. Its rectangle is where the native page shows.
        el().key(PAGE_SLOT).w_full().grow(1.0)
    } else {
        el().key("card")
            .w_full()
            .grow(1.0)
            // `DevErrorBoundary` (`main.tsx:97-99`): a debug build shows a failed screen's error in its place.
            .child(crate::window::controls::dev_error::boundary(|| {
                screen(state, shown, dark, cx)
            }))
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
        _ => screen_settings_b(state, route, dark, cx),
    }
}

fn screen_settings_b<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::SettingsPlugins => crate::settings::plugins::view(state, cx),
        Route::SettingsPlugin { name } => crate::settings::plugins::page_view(state, &name, cx),
        Route::SettingsShortcuts => crate::settings::shortcuts::view(state, cx),
        Route::SettingsAdvanced => crate::settings::advanced::view(state, cx),
        Route::SettingsAirTraffic => crate::settings::air_traffic::view(state, cx),
        Route::SettingsAddresses | Route::SettingsCards => {
            crate::settings::autofill::view(state, cx)
        }
        _ => screen_settings_c(state, route, dark, cx),
    }
}

fn screen_settings_c<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::SettingsConnectAccount => crate::settings::connect_account::view(state, cx),
        Route::SettingsCrashDetails => crate::settings::crash_details::view(state, cx),
        Route::SettingsFilterLists => crate::settings::filter_lists::view(state, cx),
        Route::SettingsOtherEngines => crate::settings::search_engines::view(state, cx),
        Route::SettingsPasswords => crate::settings::passwords::view(state, cx),
        Route::SettingsExtension { .. } => crate::settings::profile_extensions::view(state, cx),
        Route::SettingsSites | Route::SettingsSite { .. } => {
            crate::settings::sites::view(state, cx)
        }
        _ => screen_bookmarks(state, route, dark, cx),
    }
}

fn screen_bookmarks<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        // The bar is a child of the chrome column (`browser_window`), so the route draws no screen.
        Route::BookmarksBar => el(),
        Route::BookmarkDialog => crate::bookmarks::dialogs::view(state, cx),
        Route::BookmarkFolderMenus => crate::bookmarks::folder_menus::view(state, cx),
        Route::AppMenu => crate::commands::view(state, cx),
        Route::DevTools => crate::dev::view(state, cx),
        Route::DownloadsPopover => crate::downloads::view(state, cx),
        Route::ExtensionSurfaces => crate::extensions::surfaces::view(state, cx),
        Route::ToolbarExtensions => crate::extensions::toolbar::view(state, cx),
        Route::Find => crate::find::view(state, cx),
        _ => screen_chrome(state, route, dark, cx),
    }
}

fn screen_chrome<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::IconPicker => crate::icon_picker::view(state, cx),
        Route::Import => crate::import::window::view(state, cx),
        Route::LittleArdia => crate::little_ardia::view(state, cx),
        Route::MeetingAlert => crate::live::view(state, cx),
        Route::MediaPlayers => crate::media::players::view(state, cx),
        Route::SharePicker => crate::media::share::view(state, cx),
        Route::ContextMenus => crate::menus::view(state, cx),
        Route::Toolbar => crate::toolbar::bar::view(state, cx),
        Route::ToolbarField => crate::toolbar::field::view(state, cx),
        Route::NewTab => crate::ntp::page::view(state, cx),
        Route::Onboarding => crate::onboarding::frame::view(state, cx),
        Route::TopTabStrip => crate::tabstrip::surface::top_strip::view(state, cx),
        Route::TabStripGroups => crate::tabstrip::groups::view(state, cx),
        _ => screen_onboarding(state, route, dark, cx),
    }
}

fn screen_onboarding<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::OnboardingHome => crate::onboarding::home::view(state, cx),
        Route::OnboardingIntro => crate::onboarding::intro::view(state, cx),
        Route::OnboardingLayout | Route::OnboardingTabs => {
            crate::onboarding::layout::view(state, cx)
        }
        Route::OnboardingLook => crate::onboarding::look::view(state, cx),
        Route::OnboardingOutro | Route::OnboardingSetupCodeOutro => {
            crate::onboarding::outro::view(state, cx)
        }
        _ => screen_onboarding_b(state, route, dark, cx),
    }
}

fn screen_onboarding_b<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::OnboardingPins => crate::onboarding::pins::view(state, cx),
        Route::OnboardingPlugins => crate::onboarding::plugins::view(state, cx),
        Route::OnboardingPreviewGallery => crate::onboarding::preview_window::view(state, cx),
        Route::OnboardingPrivacy => crate::onboarding::privacy::view(state, cx),
        Route::OnboardingSetupCode | Route::OnboardingSource => {
            crate::onboarding::source::view(state, cx)
        }
        Route::ToolTour => crate::onboarding::tour::view(state, cx),
        Route::Peek => crate::peek::view(state, cx),
        _ => screen_plugins(state, route, dark, cx),
    }
}

fn screen_plugins<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::PluginChrome => crate::plugins::chrome::view(state, cx),
        Route::PluginConsent => crate::plugins::consent::view(state, cx),
        Route::PluginPage => crate::plugins::page::view(state, cx),
        Route::PluginQuickPick => crate::plugins::overlays::view(state, cx),
        Route::PluginSidePanel => crate::plugins::side_panel::view(state, cx),
        Route::PluginSurfaceActions => crate::plugins::surface_runtime::view(state, cx),
        Route::PluginSurfaceGallery => crate::plugins::surface_kit::view(state, cx),
        _ => screen_pages(state, route, dark, cx),
    }
}

fn screen_pages<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::CreateProfile => crate::profiles::create::view(state, cx),
        Route::ProfileIconPicker => crate::profiles::create::profile_icon_picker::view(state, cx),
        Route::ReportSheet => crate::report::view(state, cx),
        Route::BookmarksPage => crate::pages::bookmarks::view(state, cx),
        Route::ClearDataDialog => crate::pages::clear_data::view(state, cx),
        Route::DownloadsPage => crate::pages::downloads::view(state, cx),
        Route::HistoryPage => crate::pages::history::view(state, cx),
        _ => screen_sidebar(state, route, dark, cx),
    }
}

fn screen_sidebar<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::SidebarAddressBar => crate::sidebar::address_bar::view(state, cx),
        Route::SidebarHoverCard => crate::sidebar::hover_card::view(state, cx),
        Route::SidebarIconPicker => crate::sidebar::icon_picker::view(state, cx),
        Route::SidebarLiveFolders => crate::sidebar::live::view(state, cx),
        Route::SidebarPinned => crate::sidebar::pinned::view(state, cx),
        Route::SidebarTabList => crate::sidebar::list::view(state, cx),
        Route::SidebarTabRows => crate::sidebar::rows::view(state, cx),
        Route::SearchTabs => crate::sidebar::search_tabs::view(state, cx),
        _ => screen_site(state, route, dark, cx),
    }
}

fn screen_site<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::TabSwitcher => crate::sidebar::tab_switcher::view(state, cx),
        Route::Sidebar => crate::sidebar::frame::view(state, cx),
        Route::SiteControls => crate::site::controls::view(state, cx),
        Route::SitePageOverlays => crate::site::page_overlays::view(state, cx),
        Route::SitePrompts => crate::site::prompts::view(state, cx),
        Route::SplitView => crate::split_view::view(state, cx),
        Route::CommandBar => crate::omnibox::bar::view(state, cx),
        Route::TabStripChips => crate::tabstrip::chips::view(state, cx),
        Route::TabStripPinned => crate::tabstrip::pinned::view(state, cx),
        _ => screen_window(state, route, dark, cx),
    }
}

fn screen_window<S: Host>(state: &S, route: Route, dark: bool, cx: &mut Cx<S>) -> El {
    match route {
        Route::PageOverlays => crate::window::overlays::view(state, cx),
        Route::WindowDock => crate::window::dock::view(state, cx),
        Route::WindowCard => crate::window::card::view(state, cx),
        Route::WindowControls => crate::window::controls::view(state, cx),
        Route::SwipeOverlays => crate::window::swipe::view(state, cx),
        Route::TabPane => crate::window::pane::view(state, cx),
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
        .child(
            text(route.name())
                .font(TextStyle {
                    weight: look::weight(WeightName::Semibold),
                    ..look::text_style(TypeSize::Body)
                })
                .color(theme.text),
        )
        .child(
            text("This screen is not built yet.")
                .font(look::text_style(TypeSize::Body))
                .color(theme.text_secondary),
        )
}

/// The toolbar row (`Toolbar.tsx:206-242`): the sidebar button, back, forward and reload as SF Symbols with no plate at
/// rest, at the centres of `layout.toolbarIconCenters`, then the address field from `urlLeft`. A key such as `back` is
/// the name a test finds the control by.
fn toolbar<S: Host>(state: &S, dark: bool) -> El {
    let theme = theme_for(if dark { "plum:dark" } else { "plum:light" }, None);
    let palette = toolbar_palette(&theme, None);
    let row_ = TOOLBAR_ROWS[0];
    // shortcut: the toolbar spans the window from x 0, so the sidebar button shows; pass the dock state once the window draws the sidebar (#480).
    let at = geometry(true);
    let top = row_.center - row_.button / 2.0;
    // A 16-point symbol box: `HISTORY_GLYPH` for the chevrons, regular weight for the others (NavButtons.tsx:26-121).
    let tool = |key: &'static str,
                icon: &'static str,
                tip: String,
                weight: WeightName,
                enabled: bool,
                center: f32,
                press: fn(&mut S)| {
        let ink = if enabled {
            palette.icon
        } else {
            palette.icon_disabled
        };
        IconButton::new(icon)
            .toolbar()
            .look(IconLook::Row)
            .palette(icon_palette(&palette))
            .disabled(!enabled)
            .tooltip(tip)
            .child(
                el().size(SYMBOL_BOX, SYMBOL_BOX)
                    .center()
                    .child(symbol(icon, GLYPH, weight, ink)),
            )
            .build(&theme, &Lit::new(true), move |s: &mut S, _| press(s), None)
            .key(key)
            .absolute(center - row_.button / 2.0, top)
    };
    let medium = HISTORY_GLYPH.1;
    let regular = WeightName::Regular;
    let trailing = toolbar_trailing(
        &toolbar_row_of(false),
        &ToolbarTrailingOptions {
            pinned_width: 0.0,
            split: false,
            card_radius: None,
        },
    );
    let layer = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .children(at.sidebar_button.map(|center| {
            let tip = tooltip("Hide Tabs", "toggleSidebar");
            tool(
                "sidebar",
                "sidebar.left",
                tip,
                regular,
                true,
                center,
                |_| crate::toolbar::bar::handlers::toggle_tabs(),
            )
        }))
        .child(tool(
            "back",
            "chevron.left",
            tooltip("Go Back", "back"),
            medium,
            state.can_go_back(),
            at.back,
            |s| s.tab(TabAction::Back),
        ))
        .child(tool(
            "forward",
            "chevron.right",
            tooltip("Go Forward", "forward"),
            medium,
            state.can_go_forward(),
            at.forward,
            |s| s.tab(TabAction::Forward),
        ))
        .child(tool(
            "reload",
            "arrow.clockwise",
            tooltip("Refresh", "reload"),
            regular,
            true,
            at.reload,
            |s| s.tab(TabAction::Reload),
        ))
        .child(address_field(state, &theme, &palette).pin(
            Some(at.url_left),
            Some(row_.center - row_.field / 2.0),
            Some(trailing.field_right as f32),
            None,
        ));
    // The bottom hairline shows when the tab has a URL (Toolbar.tsx:170).
    let has_url = !state.address().text.is_empty();
    el().w_full()
        .h(row_.height)
        .child(layer)
        .children(has_url.then(|| {
            Divider::new()
                .color(palette.divider)
                .build()
                .pin(Some(0.0), None, Some(0.0), Some(0.0))
        }))
}

/// `ToolbarUrlField` (`Toolbar.tsx:223-251`): 13 pt medium text 8 points in, a fill and the field buttons only under
/// the pointer. Ria keeps the field editable, so a typed address goes to the tab with Return.
fn address_field<S: Host>(
    state: &S,
    theme: &crate::ui::theme::Theme,
    palette: &ToolbarPalette,
) -> El {
    let row_ = TOOLBAR_ROWS[0];
    let hovered = state.ui().field_hovered;
    let field = text_input(
        state.address(),
        // Body size at medium weight, as Ardia's address field text (`toolbar/Toolbar.tsx:308`).
        TextStyle {
            weight: look::weight(WeightName::Medium),
            ..look::text_style(TypeSize::Body)
        },
    )
    .single_line()
    .key("address")
    .label("Address")
    .grow(1.0)
    .min_w(0.0)
    .color(palette.text)
    .placeholder("Search or enter address", palette.secondary)
    .caret(palette.text, theme.accent.alpha(0.4))
    .on_edit(edit_access(|state: &mut S| state.address_mut()))
    .on_submit(|state: &mut S, _| {
        let text = state.address().text.clone();
        state.tab(TabAction::Go(text));
    });
    let field_button = |key: &'static str, icon: &'static str, tip: &str, route: Route| {
        let open = state.ui().overlays.contains(&route);
        IconButton::new(icon)
            .toolbar()
            .look(IconLook::Field)
            .palette(icon_palette(palette))
            .active(open)
            .tooltip(tip)
            .build(
                theme,
                &Lit::new(true),
                move |state: &mut S, _| {
                    let ui = state.ui_mut();
                    if ui.overlays.contains(&route) {
                        ui.overlays.retain(|shown| *shown != route);
                    } else {
                        ui.open(route.clone());
                    }
                },
                None,
            )
            .key(key)
    };
    let site_controls = state.ui().overlays.contains(&Route::SiteControls);
    // The plate is the panel's anchor; the text starts 8 points in, as `urlTextLeft` (`Toolbar.tsx:64`) adds.
    row()
        .key(URL_FIELD)
        .h(row_.field)
        .radius(row_.field_radius)
        .pl(url_text_left(false))
        .center_y()
        .fill(if hovered || site_controls {
            palette.pill
        } else {
            Color::TRANSPARENT
        })
        .on_hover_change(|state: &mut S, inside: bool, _: &mut rune::Tx| {
            state.ui_mut().field_hovered = inside
        })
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
        )
        .children((hovered || site_controls).then(|| {
            row()
                .pr(crate::ui::theme::tokens::space::XS)
                .center_y()
                .child(field_button(
                    "split",
                    "rectangle.split.2x1",
                    &tooltip("Open Split View", "openSplitPane"),
                    Route::SplitView,
                ))
                .child(field_button(
                    "site-controls",
                    "slider.horizontal.3",
                    "Site Controls",
                    Route::SiteControls,
                ))
        }))
}

/// The top tab strip (`TopTabStrip`, `tabLayout: "top"`): one chip per tab, fitted to the window `width`
/// (`stripTabWidths`), then the new tab pair. A group draws its header chip before its members
/// (`StripGroup.tsx:177-199`), a collapsed group keeps only its shown tab, and the panes of a split view draw as
/// one `SplitChip`.
// shortcut: pinned tabs draw as chips in the row, not as `PinnedFace` cells in a dock; upgrade with the pinned dock.
// shortcut: the header has no glide, close button or member drag of `strip_group`, whose handlers write the
// placeholder group store; upgrade when `tabstrip::groups` reads `Host`.
fn tab_strip<S: Host>(tabs: Vec<StripTab>, theme: &Rc<Theme>, width: f32) -> El {
    let hidden = |t: &StripTab| !t.active && t.group.as_ref().is_some_and(|g| g.collapsed);
    let shown = tabs.iter().filter(|t| !hidden(t)).count();
    let selected = tabs.iter().any(|t| t.active);
    let widths = strip_tab_widths(&WidthsInput {
        page_width: width - STRIP_LEFT - STRIP_RIGHT,
        dock_width: 0.0,
        groups: Vec::new(),
        compact_units: 0,
        titled_units: shown - usize::from(selected),
        selected_shown: selected,
        fixed: 0.0,
        gap: CHIP_GAP,
        plus: NEW_TAB_ROOM,
        min: COMPACT_CHIP,
        titled_min: TITLED_CHIP,
        selected_min: SELECTED_MIN_CHIP,
        max: MAX_CHIP,
    });
    let chip_width = |t: &StripTab| {
        if t.active {
            widths.selected
        } else {
            widths.titled
        }
    };
    let (hover, new_tab_hover) = with_chips(|c| (c.ui.hover.clone(), c.ui.new_tab_hover));
    let mut items = Vec::new();
    let mut group: Option<&str> = None;
    let mut i = 0;
    while i < tabs.len() {
        let tab = &tabs[i];
        let own = tab.group.as_ref();
        if own.map(|g| g.id.as_str()) != group {
            group = own.map(|g| g.id.as_str());
            items.extend(own.map(|g| group_header::<S>(theme, g)));
        }
        if let Some(split) = &tab.split {
            let panes: Vec<&StripTab> = tabs[i..]
                .iter()
                .take_while(|t| t.split.as_ref() == Some(split))
                .collect();
            i += panes.len();
            let width = panes.iter().map(|t| chip_width(t)).sum::<f32>()
                + CHIP_GAP * (panes.len() - 1) as f32;
            items.push(host_split::<S>(&panes, width));
            continue;
        }
        i += 1;
        if hidden(tab) {
            continue;
        }
        let facts = ChipFacts {
            width: chip_width(tab),
            hovered: hover.as_deref() == Some(tab.key.as_str()),
            active: tab.active,
            tab: CardTab {
                id: tab.key.clone(),
                title: tab.title.clone(),
                custom_title: None,
                url: tab.url.clone(),
                favicon: None,
                custom_icon: None,
                profile_id: "personal".into(),
                pinned: tab.pinned,
                pinned_url: None,
                sleeping: false,
                last_active_at: 0.0,
            },
            playing: false,
            mute: None,
            unread: None,
            struck: false,
            away: None,
            group: own.and_then(|g| g.color),
            site: None,
            close: CloseControl::close(),
            tuck: false,
            floating: false,
            animate_width: true,
            drag: None,
            crossed: false,
        };
        items.push(host_chip::<S>(theme, &facts));
    }
    row()
        .key("tab-strip")
        .w_full()
        .h(STRIP_HEIGHT)
        .pl(STRIP_LEFT)
        .gap(CHIP_GAP)
        .children(items)
        .child(new_tab_button::<S>(theme, new_tab_hover, |s: &mut S, _| {
            s.tab(TabAction::NewTab)
        }))
}

/// The header chip of a group in the host strip: its folder, open or closed, and its name or tab count
/// (`StripGroup.tsx:177-199`). A press folds or unfolds the group.
fn group_header<S: Host>(theme: &Theme, g: &StripGroup) -> El {
    let label = Group {
        id: g.id.clone(),
        name: g.name.clone(),
        color: g.color,
        icon: None,
        collapsed: g.collapsed,
        close: None,
        tab_count: g.tab_count,
    }
    .label();
    let id = g.id.clone();
    el().key(format!("strip-group-{}", g.id))
        .h(STRIP_HEIGHT)
        .no_window_drag()
        .role("button")
        .label(label.clone())
        .help(if g.collapsed {
            "Expand Group"
        } else {
            "Collapse Group"
        })
        .on_press(move |s: &mut S| s.strip(StripAction::ToggleGroup(id.clone())))
        .child(
            row()
                .mt(ITEM_TOP)
                .h(ITEM_HEIGHT)
                .items_center()
                .pl(GROUP_CHIP_PAD[0])
                .pr(GROUP_CHIP_PAD[1])
                .radius(tab_radius())
                .fill(sidebar_tokens(theme.dark, false).group_fill)
                .child(strip_group_icon(theme, None, g.color, !g.collapsed))
                .child(
                    el().ml(GROUP_TITLE_GAP).child(
                        Text::new(label)
                            .size(TypeSize::Small)
                            .weight(WeightName::Semibold)
                            .color(theme.text_tab)
                            .lines(1)
                            .build(),
                    ),
                ),
        )
}

/// The panes of one split view in the host strip, as the `GroupStore` that `split_chip` reads.
struct HostPanes<'a>(&'a [&'a StripTab]);

impl GroupStore for HostPanes<'_> {
    fn groups(&self) -> Vec<Group> {
        Vec::new()
    }
    fn members(&self, _: &str) -> Vec<StripMember> {
        Vec::new()
    }
    fn active_tab(&self) -> String {
        self.0
            .iter()
            .find(|t| t.active)
            .map(|t| t.key.clone())
            .unwrap_or_default()
    }
    fn split_tab_ids(&self, _: &str) -> Vec<String> {
        self.0.iter().map(|t| t.key.clone()).collect()
    }
    fn pane_widths(&self, _: &str) -> Vec<f32> {
        Vec::new()
    }
    fn width(&self, _: &str) -> f32 {
        0.0
    }
    fn left(&self, _: &str) -> f32 {
        0.0
    }
    fn cap(&self, _: &str) -> f32 {
        0.0
    }
    fn overflow(&self, _: &str) -> usize {
        0
    }
    fn tab(&self, id: &str) -> Option<GroupTab> {
        self.0.iter().find(|t| t.key == id).map(|t| GroupTab {
            id: t.key.clone(),
            title: t.title.clone(),
            url: t.url.clone(),
        })
    }
}

/// The `SplitChip` of the panes of one split view. A press shows the next pane; a secondary press opens the tab
/// menu of the shown pane, or of the first one.
// shortcut: a press cycles the panes, not the pane under the pointer (`pane_at`); upgrade with the member gesture.
fn host_split<S: Host>(panes: &[&StripTab], width: f32) -> El {
    let store = HostPanes(panes);
    let at = panes.iter().position(|t| t.active);
    let menu = panes[at.unwrap_or(0)].key.clone();
    let next = panes[at.map_or(0, |i| (i + 1) % panes.len())].key.clone();
    let chip = split_chip(&store, &menu, width)
        .key(format!("split-chip-{menu}"))
        .role("button")
        .label(
            panes
                .iter()
                .map(|t| t.title.as_str())
                .collect::<Vec<_>>()
                .join(" | "),
        )
        .on_press(move |s: &mut S| s.strip(StripAction::Select(next.clone())));
    crate::menus::popup::tab_area::<S>(chip, menu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Ui;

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
    fn card_overlays_open_as_overlays_and_leave_the_overlay_order() {
        for route in CARD_OVERLAYS {
            assert_eq!(route.target(), crate::route::Target::Overlay, "{route:?}");
            assert!(!OVERLAY_ORDER.contains(route), "{route:?}");
        }
    }
}
