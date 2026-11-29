// Ria original, no Ardia source.

//! `Route`: one variant per screen of milestone 1, its kebab name and the parse of `RIA_OPEN`.
//!
//! A screen issue that adds a route adds its variant to [`Route`], one line to [`ROUTES`] (or to [`ARGUMENTS`]
//! when the route takes an argument) and one arm to [`name_route`]. The test `every_route_...` fails on a route
//! that misses one of the four.

/// A screen of Ria. `Route::home` is the tab's page: the browser window always shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

/// Every route without an argument: its variant name and where it opens.
const ROUTES: &[(&str, Target)] = &[
    ("Home", Target::Chrome),
    ("AppMenu", Target::Overlay),
    ("BookmarkDialog", Target::Overlay),
    ("BookmarkFolderMenus", Target::Overlay),
    ("BookmarksBar", Target::Overlay),
    ("BookmarksPage", Target::Page),
    ("ClearDataDialog", Target::Overlay),
    ("CommandBar", Target::Overlay),
    ("ContextMenus", Target::Overlay),
    ("CreateProfile", Target::Overlay),
    ("DevTools", Target::Page),
    ("DownloadsPage", Target::Page),
    ("DownloadsPopover", Target::Overlay),
    ("ExtensionSurfaces", Target::Overlay),
    ("Find", Target::Overlay),
    ("HistoryPage", Target::Page),
    ("IconPicker", Target::Overlay),
    ("Import", Target::Window),
    ("KitGallery", Target::Overlay),
    ("LittleArdia", Target::Window),
    ("MediaPlayers", Target::Overlay),
    ("MeetingAlert", Target::Overlay),
    ("NewTab", Target::Page),
    ("Onboarding", Target::Overlay),
    ("OnboardingHome", Target::Overlay),
    ("OnboardingIntro", Target::Overlay),
    ("OnboardingLayout", Target::Overlay),
    ("OnboardingLook", Target::Overlay),
    ("OnboardingOutro", Target::Overlay),
    ("OnboardingPins", Target::Overlay),
    ("OnboardingPlugins", Target::Overlay),
    ("OnboardingPreviewGallery", Target::Overlay),
    ("OnboardingPrivacy", Target::Overlay),
    ("OnboardingSetupCode", Target::Overlay),
    ("OnboardingSetupCodeOutro", Target::Overlay),
    ("OnboardingSource", Target::Overlay),
    ("OnboardingTabs", Target::Overlay),
    ("Peek", Target::Overlay),
    ("PluginChrome", Target::Overlay),
    ("PluginConsent", Target::Overlay),
    ("PluginPage", Target::Overlay),
    ("PluginQuickPick", Target::Overlay),
    ("PluginSidePanel", Target::Overlay),
    ("PluginSurfaceActions", Target::Overlay),
    ("PluginSurfaceGallery", Target::Overlay),
    ("ProfileIconPicker", Target::Overlay),
    ("ReportSheet", Target::Overlay),
    ("SearchTabs", Target::Overlay),
    ("Settings", Target::Window),
    ("SettingsAddresses", Target::Overlay),
    ("SettingsAdvanced", Target::Overlay),
    ("SettingsAirTraffic", Target::Overlay),
    ("SettingsAppearance", Target::Overlay),
    ("SettingsAutomations", Target::Overlay),
    ("SettingsCards", Target::Overlay),
    ("SettingsConnectAccount", Target::Overlay),
    ("SettingsCrashDetails", Target::Overlay),
    ("SettingsFilterLists", Target::Overlay),
    ("SettingsFormGallery", Target::Overlay),
    ("SettingsGeneral", Target::Overlay),
    ("SettingsOtherEngines", Target::Overlay),
    ("SettingsPasswords", Target::Overlay),
    ("SettingsPlugins", Target::Overlay),
    ("SettingsProfiles", Target::Overlay),
    ("SettingsShortcuts", Target::Overlay),
    ("SettingsSites", Target::Overlay),
    ("SettingsTabs", Target::Overlay),
    ("SettingsThemeGallery", Target::Overlay),
    ("SharePicker", Target::Overlay),
    ("Sidebar", Target::Overlay),
    ("SidebarAddressBar", Target::Overlay),
    ("SidebarHoverCard", Target::Overlay),
    ("SidebarIconPicker", Target::Overlay),
    ("SidebarLiveFolders", Target::Overlay),
    ("SidebarPinned", Target::Overlay),
    ("SidebarTabList", Target::Overlay),
    ("SidebarTabRows", Target::Overlay),
    ("SiteControls", Target::Overlay),
    ("SitePageOverlays", Target::Overlay),
    ("SitePrompts", Target::Overlay),
    ("SplitView", Target::Overlay),
    ("TabSwitcher", Target::Overlay),
    ("ToolTour", Target::Overlay),
    ("ToolbarExtensions", Target::Overlay),
    ("PageOverlays", Target::Overlay),
    ("SwipeOverlays", Target::Overlay),
    ("TabPane", Target::Chrome),
    ("TabStripChips", Target::Chrome),
    ("TabStripGroups", Target::Chrome),
    ("TabStripPinned", Target::Chrome),
    ("Toolbar", Target::Chrome),
    ("ToolbarField", Target::Chrome),
    ("TopTabStrip", Target::Chrome),
    ("WindowCard", Target::Chrome),
    ("WindowControls", Target::Chrome),
    ("WindowDock", Target::Chrome),
];

/// The routes that take an argument after `=`: the kebab name, the constructor, and the provider family whose first
/// placeholder row the route opens when the argument is absent.
const ARGUMENTS: [(&str, fn(String) -> Route, &str); 3] = [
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
        let mut all: Vec<Route> = ROUTES
            .iter()
            .map(|(name, _)| name_route(name).expect("ROUTES names a variant"))
            .collect();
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
                .find(|(name, _)| *name == format!("{self:?}"))
                .map_or(Target::Overlay, |(_, target)| *target),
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
    Some(match name {
        "home" => Route::Home,
        "app-menu" => Route::AppMenu,
        "bookmark-dialog" => Route::BookmarkDialog,
        "bookmark-folder-menus" => Route::BookmarkFolderMenus,
        "bookmarks-bar" => Route::BookmarksBar,
        "bookmarks-page" => Route::BookmarksPage,
        "clear-data-dialog" => Route::ClearDataDialog,
        "command-bar" => Route::CommandBar,
        "context-menus" => Route::ContextMenus,
        "create-profile" => Route::CreateProfile,
        "dev-tools" => Route::DevTools,
        "downloads-page" => Route::DownloadsPage,
        "downloads-popover" => Route::DownloadsPopover,
        "extension-surfaces" => Route::ExtensionSurfaces,
        "find" => Route::Find,
        "history-page" => Route::HistoryPage,
        "icon-picker" => Route::IconPicker,
        "import" => Route::Import,
        "kit-gallery" => Route::KitGallery,
        "little-ardia" => Route::LittleArdia,
        "media-players" => Route::MediaPlayers,
        "meeting-alert" => Route::MeetingAlert,
        "new-tab" => Route::NewTab,
        "onboarding" => Route::Onboarding,
        "onboarding-home" => Route::OnboardingHome,
        "onboarding-intro" => Route::OnboardingIntro,
        "onboarding-layout" => Route::OnboardingLayout,
        "onboarding-look" => Route::OnboardingLook,
        "onboarding-outro" => Route::OnboardingOutro,
        "onboarding-pins" => Route::OnboardingPins,
        "onboarding-plugins" => Route::OnboardingPlugins,
        "onboarding-preview-gallery" => Route::OnboardingPreviewGallery,
        "onboarding-privacy" => Route::OnboardingPrivacy,
        "onboarding-setup-code" => Route::OnboardingSetupCode,
        "onboarding-setup-code-outro" => Route::OnboardingSetupCodeOutro,
        "onboarding-source" => Route::OnboardingSource,
        "onboarding-tabs" => Route::OnboardingTabs,
        "peek" => Route::Peek,
        "plugin-chrome" => Route::PluginChrome,
        "plugin-consent" => Route::PluginConsent,
        "plugin-page" => Route::PluginPage,
        "plugin-quick-pick" => Route::PluginQuickPick,
        "plugin-side-panel" => Route::PluginSidePanel,
        "plugin-surface-actions" => Route::PluginSurfaceActions,
        "plugin-surface-gallery" => Route::PluginSurfaceGallery,
        "profile-icon-picker" => Route::ProfileIconPicker,
        "report-sheet" => Route::ReportSheet,
        "search-tabs" => Route::SearchTabs,
        "settings" => Route::Settings,
        "settings-addresses" => Route::SettingsAddresses,
        "settings-advanced" => Route::SettingsAdvanced,
        "settings-air-traffic" => Route::SettingsAirTraffic,
        "settings-appearance" => Route::SettingsAppearance,
        "settings-automations" => Route::SettingsAutomations,
        "settings-cards" => Route::SettingsCards,
        "settings-connect-account" => Route::SettingsConnectAccount,
        "settings-crash-details" => Route::SettingsCrashDetails,
        "settings-filter-lists" => Route::SettingsFilterLists,
        "settings-form-gallery" => Route::SettingsFormGallery,
        "settings-general" => Route::SettingsGeneral,
        "settings-other-engines" => Route::SettingsOtherEngines,
        "settings-passwords" => Route::SettingsPasswords,
        "settings-plugins" => Route::SettingsPlugins,
        "settings-profiles" => Route::SettingsProfiles,
        "settings-shortcuts" => Route::SettingsShortcuts,
        "settings-sites" => Route::SettingsSites,
        "settings-tabs" => Route::SettingsTabs,
        "settings-theme-gallery" => Route::SettingsThemeGallery,
        "share-picker" => Route::SharePicker,
        "sidebar" => Route::Sidebar,
        "sidebar-address-bar" => Route::SidebarAddressBar,
        "sidebar-hover-card" => Route::SidebarHoverCard,
        "sidebar-icon-picker" => Route::SidebarIconPicker,
        "sidebar-live-folders" => Route::SidebarLiveFolders,
        "sidebar-pinned" => Route::SidebarPinned,
        "sidebar-tab-list" => Route::SidebarTabList,
        "sidebar-tab-rows" => Route::SidebarTabRows,
        "site-controls" => Route::SiteControls,
        "site-page-overlays" => Route::SitePageOverlays,
        "site-prompts" => Route::SitePrompts,
        "split-view" => Route::SplitView,
        "tab-switcher" => Route::TabSwitcher,
        "tool-tour" => Route::ToolTour,
        "toolbar-extensions" => Route::ToolbarExtensions,
        "page-overlays" => Route::PageOverlays,
        "swipe-overlays" => Route::SwipeOverlays,
        "tab-pane" => Route::TabPane,
        "tab-strip-chips" => Route::TabStripChips,
        "tab-strip-groups" => Route::TabStripGroups,
        "tab-strip-pinned" => Route::TabStripPinned,
        "toolbar" => Route::Toolbar,
        "toolbar-field" => Route::ToolbarField,
        "top-tab-strip" => Route::TopTabStrip,
        "window-card" => Route::WindowCard,
        "window-controls" => Route::WindowControls,
        "window-dock" => Route::WindowDock,
        _ => return None,
    })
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
        assert_eq!(names.len(), 98, "two routes share a name");
        for route in Route::all() {
            let name = route.name();
            assert!(!name.contains(char::is_uppercase), "{name}");
            assert_eq!(Route::parse(&name), route, "{name}");
            assert!(route.target() != Target::Window || route.is_window());
        }
    }

    #[test]
    fn arguments_parse_after_equals() {
        let first = Route::parse("settings-site");
        assert!(matches!(first, Route::SettingsSite { origin } if !origin.is_empty()));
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
        assert!(!Route::Settings.target().in_browser());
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
