// Ria original, no Ardia source.

//! `Route`: one variant per screen of milestone 1, its kebab name and the parse of `RIA_OPEN`.
//!
//! A screen issue that adds a route adds its variant to [`Route`], one line to [`ROUTES`] (or to [`ARGUMENTS`]
//! when the route takes an argument) and one arm to the screen table of `crate::shell`.

use crate::provider;

/// A screen of Ria. `Route::home` is the tab's page: the browser window always shows it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Route {
    /// The tab's page. The browser window always shows it; no module draws it and `RIA_OPEN` never opens it.
    Home,
    AppMenu,
    BookmarkDialog,
    BookmarkFolderMenus,
    BookmarksBar,
    BookmarksPage,
    ClearDataDialog,
    CommandBar,
    ContextMenus,
    CreateProfile,
    DevTools,
    DownloadsPage,
    DownloadsPopover,
    ExtensionSurfaces,
    Find,
    HistoryPage,
    IconPicker,
    Import,
    KitGallery,
    LittleArdia,
    MediaPlayers,
    MeetingAlert,
    NewTab,
    Onboarding,
    OnboardingHome,
    OnboardingIntro,
    OnboardingLayout,
    OnboardingLook,
    OnboardingOutro,
    OnboardingPins,
    OnboardingPlugins,
    OnboardingPreviewGallery,
    OnboardingPrivacy,
    OnboardingSetupCode,
    OnboardingSetupCodeOutro,
    OnboardingSource,
    OnboardingTabs,
    Peek,
    PluginChrome,
    PluginConsent,
    PluginPage,
    PluginQuickPick,
    PluginSidePanel,
    PluginSurfaceActions,
    PluginSurfaceGallery,
    ProfileIconPicker,
    ReportSheet,
    SearchTabs,
    Settings,
    SettingsAddresses,
    SettingsAdvanced,
    SettingsAirTraffic,
    SettingsAppearance,
    SettingsAutomations,
    SettingsCards,
    SettingsConnectAccount,
    SettingsCrashDetails,
    SettingsFilterLists,
    SettingsFormGallery,
    SettingsGeneral,
    SettingsOtherEngines,
    SettingsPasswords,
    SettingsPlugins,
    SettingsProfiles,
    SettingsShortcuts,
    SettingsSites,
    SettingsTabs,
    SettingsThemeGallery,
    SharePicker,
    Sidebar,
    SidebarAddressBar,
    SidebarHoverCard,
    SidebarIconPicker,
    SidebarLiveFolders,
    SidebarPinned,
    SidebarTabList,
    SidebarTabRows,
    SiteControls,
    SitePageOverlays,
    SitePrompts,
    SplitView,
    TabSwitcher,
    ToolTour,
    ToolbarExtensions,
    PageOverlays,
    SwipeOverlays,
    TabPane,
    TabStripChips,
    TabStripGroups,
    TabStripPinned,
    Toolbar,
    ToolbarField,
    TopTabStrip,
    WindowCard,
    WindowControls,
    WindowDock,
    /// `settings-extension=<id>`: the id of the installed extension. Without the argument, the route opens the first placeholder row.
    SettingsExtension {
        id: String,
    },
    /// `settings-plugin=<name>`: the plugin name. Without the argument, the route opens the first placeholder row.
    SettingsPlugin {
        name: String,
    },
    /// `settings-site=<origin>`: the site origin. Without the argument, the route opens the first placeholder row.
    SettingsSite {
        origin: String,
    },
}

/// Where a route opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The browser window shows it in the card area, in place of the tab's page.
    Page,
    /// It mounts into the overlay layer above the page (`App.tsx:103-135`).
    Overlay,
    /// It opens a window of its own (`state/settings/settingsWindows.ts:1-9`).
    Window,
    /// A part of the browser window itself (strip, toolbar, card, controls): it draws in every window and has no
    /// screen of its own. `RIA_OPEN` shows its module in the card area for development. `Home` is the tab's page.
    Chrome,
}

/// Every route without an argument: its kebab name, where it opens, and the route. One line per route.
const ROUTES: &[(&str, Target, Route)] = &[
    ("home", Target::Chrome, Route::Home),
    ("app-menu", Target::Overlay, Route::AppMenu),
    ("bookmark-dialog", Target::Overlay, Route::BookmarkDialog),
    (
        "bookmark-folder-menus",
        Target::Overlay,
        Route::BookmarkFolderMenus,
    ),
    ("bookmarks-bar", Target::Overlay, Route::BookmarksBar),
    ("bookmarks-page", Target::Page, Route::BookmarksPage),
    ("clear-data-dialog", Target::Overlay, Route::ClearDataDialog),
    ("command-bar", Target::Overlay, Route::CommandBar),
    ("context-menus", Target::Overlay, Route::ContextMenus),
    ("create-profile", Target::Overlay, Route::CreateProfile),
    ("dev-tools", Target::Page, Route::DevTools),
    ("downloads-page", Target::Page, Route::DownloadsPage),
    (
        "downloads-popover",
        Target::Overlay,
        Route::DownloadsPopover,
    ),
    (
        "extension-surfaces",
        Target::Overlay,
        Route::ExtensionSurfaces,
    ),
    ("find", Target::Overlay, Route::Find),
    ("history-page", Target::Page, Route::HistoryPage),
    ("icon-picker", Target::Overlay, Route::IconPicker),
    ("import", Target::Window, Route::Import),
    ("kit-gallery", Target::Overlay, Route::KitGallery),
    ("little-ardia", Target::Window, Route::LittleArdia),
    ("media-players", Target::Overlay, Route::MediaPlayers),
    ("meeting-alert", Target::Overlay, Route::MeetingAlert),
    ("new-tab", Target::Page, Route::NewTab),
    ("onboarding", Target::Overlay, Route::Onboarding),
    ("onboarding-home", Target::Overlay, Route::OnboardingHome),
    ("onboarding-intro", Target::Overlay, Route::OnboardingIntro),
    (
        "onboarding-layout",
        Target::Overlay,
        Route::OnboardingLayout,
    ),
    ("onboarding-look", Target::Overlay, Route::OnboardingLook),
    ("onboarding-outro", Target::Overlay, Route::OnboardingOutro),
    ("onboarding-pins", Target::Overlay, Route::OnboardingPins),
    (
        "onboarding-plugins",
        Target::Overlay,
        Route::OnboardingPlugins,
    ),
    (
        "onboarding-preview-gallery",
        Target::Overlay,
        Route::OnboardingPreviewGallery,
    ),
    (
        "onboarding-privacy",
        Target::Overlay,
        Route::OnboardingPrivacy,
    ),
    (
        "onboarding-setup-code",
        Target::Overlay,
        Route::OnboardingSetupCode,
    ),
    (
        "onboarding-setup-code-outro",
        Target::Overlay,
        Route::OnboardingSetupCodeOutro,
    ),
    (
        "onboarding-source",
        Target::Overlay,
        Route::OnboardingSource,
    ),
    ("onboarding-tabs", Target::Overlay, Route::OnboardingTabs),
    ("peek", Target::Overlay, Route::Peek),
    ("plugin-chrome", Target::Overlay, Route::PluginChrome),
    ("plugin-consent", Target::Overlay, Route::PluginConsent),
    ("plugin-page", Target::Overlay, Route::PluginPage),
    ("plugin-quick-pick", Target::Overlay, Route::PluginQuickPick),
    ("plugin-side-panel", Target::Overlay, Route::PluginSidePanel),
    (
        "plugin-surface-actions",
        Target::Overlay,
        Route::PluginSurfaceActions,
    ),
    (
        "plugin-surface-gallery",
        Target::Overlay,
        Route::PluginSurfaceGallery,
    ),
    (
        "profile-icon-picker",
        Target::Overlay,
        Route::ProfileIconPicker,
    ),
    ("report-sheet", Target::Overlay, Route::ReportSheet),
    ("search-tabs", Target::Overlay, Route::SearchTabs),
    ("settings", Target::Window, Route::Settings),
    (
        "settings-addresses",
        Target::Overlay,
        Route::SettingsAddresses,
    ),
    (
        "settings-advanced",
        Target::Overlay,
        Route::SettingsAdvanced,
    ),
    (
        "settings-air-traffic",
        Target::Overlay,
        Route::SettingsAirTraffic,
    ),
    (
        "settings-appearance",
        Target::Overlay,
        Route::SettingsAppearance,
    ),
    (
        "settings-automations",
        Target::Overlay,
        Route::SettingsAutomations,
    ),
    ("settings-cards", Target::Overlay, Route::SettingsCards),
    (
        "settings-connect-account",
        Target::Overlay,
        Route::SettingsConnectAccount,
    ),
    (
        "settings-crash-details",
        Target::Overlay,
        Route::SettingsCrashDetails,
    ),
    (
        "settings-filter-lists",
        Target::Overlay,
        Route::SettingsFilterLists,
    ),
    (
        "settings-form-gallery",
        Target::Overlay,
        Route::SettingsFormGallery,
    ),
    ("settings-general", Target::Overlay, Route::SettingsGeneral),
    (
        "settings-other-engines",
        Target::Overlay,
        Route::SettingsOtherEngines,
    ),
    (
        "settings-passwords",
        Target::Overlay,
        Route::SettingsPasswords,
    ),
    ("settings-plugins", Target::Overlay, Route::SettingsPlugins),
    (
        "settings-profiles",
        Target::Overlay,
        Route::SettingsProfiles,
    ),
    (
        "settings-shortcuts",
        Target::Overlay,
        Route::SettingsShortcuts,
    ),
    ("settings-sites", Target::Overlay, Route::SettingsSites),
    ("settings-tabs", Target::Overlay, Route::SettingsTabs),
    (
        "settings-theme-gallery",
        Target::Overlay,
        Route::SettingsThemeGallery,
    ),
    ("share-picker", Target::Overlay, Route::SharePicker),
    ("sidebar", Target::Overlay, Route::Sidebar),
    (
        "sidebar-address-bar",
        Target::Overlay,
        Route::SidebarAddressBar,
    ),
    (
        "sidebar-hover-card",
        Target::Overlay,
        Route::SidebarHoverCard,
    ),
    (
        "sidebar-icon-picker",
        Target::Overlay,
        Route::SidebarIconPicker,
    ),
    (
        "sidebar-live-folders",
        Target::Overlay,
        Route::SidebarLiveFolders,
    ),
    ("sidebar-pinned", Target::Overlay, Route::SidebarPinned),
    ("sidebar-tab-list", Target::Overlay, Route::SidebarTabList),
    ("sidebar-tab-rows", Target::Overlay, Route::SidebarTabRows),
    ("site-controls", Target::Overlay, Route::SiteControls),
    (
        "site-page-overlays",
        Target::Overlay,
        Route::SitePageOverlays,
    ),
    ("site-prompts", Target::Overlay, Route::SitePrompts),
    ("split-view", Target::Overlay, Route::SplitView),
    ("tab-switcher", Target::Overlay, Route::TabSwitcher),
    ("tool-tour", Target::Overlay, Route::ToolTour),
    (
        "toolbar-extensions",
        Target::Overlay,
        Route::ToolbarExtensions,
    ),
    ("page-overlays", Target::Overlay, Route::PageOverlays),
    ("swipe-overlays", Target::Overlay, Route::SwipeOverlays),
    ("tab-pane", Target::Chrome, Route::TabPane),
    ("tab-strip-chips", Target::Chrome, Route::TabStripChips),
    ("tab-strip-groups", Target::Chrome, Route::TabStripGroups),
    ("tab-strip-pinned", Target::Chrome, Route::TabStripPinned),
    ("toolbar", Target::Chrome, Route::Toolbar),
    ("toolbar-field", Target::Chrome, Route::ToolbarField),
    ("top-tab-strip", Target::Chrome, Route::TopTabStrip),
    ("window-card", Target::Chrome, Route::WindowCard),
    ("window-controls", Target::Chrome, Route::WindowControls),
    ("window-dock", Target::Chrome, Route::WindowDock),
];

/// A route with an argument: its kebab name, its constructor, and its provider family.
type Argument = (&'static str, fn(String) -> Route, &'static str);

/// The routes that take an argument after `=`: the kebab name, the constructor, and the provider family whose first
/// placeholder row the route opens when the argument is absent.
const ARGUMENTS: [Argument; 3] = [
    (
        "settings-extension",
        |id| Route::SettingsExtension { id },
        provider::EXTENSIONS,
    ),
    (
        "settings-plugin",
        |name| Route::SettingsPlugin { name },
        provider::PLUGINS,
    ),
    (
        "settings-site",
        |origin| Route::SettingsSite { origin },
        provider::SITES,
    ),
];

impl Route {
    /// The browser window's first route: the tab's page.
    pub const fn home() -> Route {
        Route::Home
    }

    /// Every route of the milestone: the routes with an argument last, at their first placeholder row.
    pub fn all() -> Vec<Route> {
        let mut all: Vec<Route> = ROUTES.iter().map(|(_, _, route)| route.clone()).collect();
        all.extend(
            ARGUMENTS
                .iter()
                .map(|(_, make, family)| make(provider::first(family))),
        );
        all
    }

    /// The kebab name: `settings-air-traffic` from `SettingsAirTraffic`, with the argument after `=`.
    pub fn name(&self) -> String {
        match self {
            Route::SettingsExtension { id } => format!("settings-extension={id}"),
            Route::SettingsPlugin { name } => format!("settings-plugin={name}"),
            Route::SettingsSite { origin } => format!("settings-site={origin}"),
            _ => kebab(&format!("{self:?}")),
        }
    }

    /// Where the route opens.
    pub fn target(&self) -> Target {
        match self {
            // The screens of a settings row show in the page area of the window that holds them.
            Route::SettingsExtension { .. }
            | Route::SettingsPlugin { .. }
            | Route::SettingsSite { .. } => Target::Page,
            _ => ROUTES
                .iter()
                .find(|(_, _, route)| route == self)
                .map_or(Target::Overlay, |(_, target, _)| *target),
        }
    }

    /// Whether the route opens a window of its own.
    pub fn is_window(&self) -> bool {
        self.target() == Target::Window
    }

    /// Parse the value of `RIA_OPEN`. A route without its argument opens the first placeholder row. An unknown
    /// name, or an argument on a route that takes none, is the home route.
    pub fn parse(open: &str) -> Route {
        let open = open.trim();
        let (name, argument) = open
            .split_once('=')
            .map_or((open, None), |(name, value)| (name, Some(value.trim())));
        if let Some((_, make, family)) = ARGUMENTS.iter().find(|(kebab, _, _)| *kebab == name) {
            return match argument {
                Some(value) if !value.is_empty() => make(value.to_owned()),
                _ => make(provider::first(family)),
            };
        }
        if argument.is_some() {
            return Route::home();
        }
        name_route(name).unwrap_or_else(Route::home)
    }
}

/// The route of a kebab name, or `None` for an unknown name.
fn name_route(name: &str) -> Option<Route> {
    ROUTES
        .iter()
        .find(|(known, _, _)| *known == name)
        .map(|(_, _, route)| route.clone())
}

/// `SettingsAirTraffic` to `settings-air-traffic`.
fn kebab(variant: &str) -> String {
    let mut out = String::with_capacity(variant.len() + 8);
    for (i, c) in variant.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('-');
        }
        out.extend(c.to_lowercase());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_route_has_a_kebab_name_that_parses_back() {
        let names: BTreeSet<String> = Route::all().iter().map(Route::name).collect();
        assert_eq!(names.len(), 99, "two routes share a name");
        for route in Route::all() {
            let name = route.name();
            let kebab_part = name.split('=').next().unwrap_or_default();
            assert!(!kebab_part.contains(char::is_uppercase), "{name}");
            assert_eq!(Route::parse(&name), route, "{name}");
            assert!(route.target() != Target::Window || route.is_window());
        }
    }

    #[test]
    fn arguments_parse_after_equals() {
        let first = Route::parse("settings-site");
        assert!(matches!(&first, Route::SettingsSite { origin } if !origin.is_empty()));
        assert_eq!(
            Route::parse("settings-site=example.com"),
            Route::SettingsSite {
                origin: "example.com".into()
            }
        );
        assert_eq!(
            Route::parse(" settings-extension=abc "),
            Route::SettingsExtension { id: "abc".into() }
        );
        assert_eq!(
            Route::parse("settings-plugin=notes"),
            Route::SettingsPlugin {
                name: "notes".into()
            }
        );
        // An empty argument is no argument.
        assert_eq!(Route::parse("settings-site="), first);
    }

    #[test]
    fn unknown_and_absent_are_home() {
        assert_eq!(Route::parse("no-such-screen"), Route::home());
        assert_eq!(Route::parse(""), Route::home());
        assert_eq!(
            Route::parse("find=x"),
            Route::home(),
            "an argument on a route that takes none"
        );
        assert_eq!(Route::parse("  find "), Route::Find);
    }

    #[test]
    fn targets_follow_ardia() {
        assert_eq!(Route::home(), Route::Home);
        assert_eq!(Route::Home.target(), Target::Chrome);
        assert_ne!(Route::parse("tab-pane"), Route::home());
        assert_eq!(Route::HistoryPage.target(), Target::Page);
        assert_eq!(Route::Find.target(), Target::Overlay);
        assert_eq!(Route::CommandBar.target(), Target::Overlay);
        assert_eq!(Route::Import.target(), Target::Window);
        assert!(Route::Settings.is_window());
        assert!(Route::LittleArdia.is_window());
        assert_eq!(Route::Settings.target(), Target::Window);
    }

    #[test]
    fn scaffold_dev_routes_exist() {
        for name in [
            "kit-gallery",
            "icon-picker",
            "settings-form-gallery",
            "settings-theme-gallery",
            "app-menu",
        ] {
            assert_ne!(Route::parse(name), Route::home(), "{name}");
        }
    }
}
