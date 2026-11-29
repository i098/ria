// Ported from ardia apps/browser/src/state/commands/commandCatalog.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The command catalog: every browser command with its title, shortcuts, symbol, scope, variants and setting.
//!
//! Changes from Ardia:
//! - A command is the typed [`Cmd`]; its id string (`newTab`) is [`Cmd::name`]. A spec is built with `const fn`
//!   steps in place of object spreads (`window_off()` is `...windowOffInLittleArdia`).
//! - The platform features that hide commands are [`Features`] of the command source, not build constants.

use super::key_notation::{Shortcut, parse_shortcut, profile_switch_key};
use super::shortcuts::ShortcutSource;
use super::source::{Features, Snapshot};

/// `Scope` (`commandCatalog.ts:9`): a command that needs a window, or the page of its active tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Page,
    Window,
}

/// `InLittleArdia` (`commandCatalog.ts:10`): a Little Ardia window runs the command on its page, or not at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InLittleArdia {
    Page,
    Off,
}

/// `Variant` (`commandCatalog.ts:11`): the title, bar title, symbol and keys of one argument of a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variant {
    pub title: Option<&'static str>,
    pub bar_title: Option<&'static str>,
    pub symbol: Option<&'static str>,
    pub keys: &'static [&'static str],
}

/// `CommandSpec` (`commandCatalog.ts:14-22`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub title: Option<&'static str>,
    pub bar_title: Option<&'static str>,
    pub symbol: Option<&'static str>,
    pub keys: &'static [&'static str],
    pub scope: Option<Scope>,
    pub on_internal_pages: bool,
    pub app: bool,
    pub little_ardia: Option<InLittleArdia>,
    pub variants: &'static [(&'static str, Variant)],
    /// The boolean setting the command flips.
    pub toggles: Option<&'static str>,
    /// The choice setting the command's argument sets.
    pub chooses: Option<&'static str>,
}

const BASE: Spec = Spec {
    title: None,
    bar_title: None,
    symbol: None,
    keys: &[],
    scope: None,
    on_internal_pages: false,
    app: false,
    little_ardia: None,
    variants: &[],
    toggles: None,
    chooses: None,
};

const fn t(title: &'static str) -> Spec {
    Spec {
        title: Some(title),
        ..BASE
    }
}

const fn v(title: &'static str) -> Variant {
    Variant {
        title: Some(title),
        bar_title: None,
        symbol: None,
        keys: &[],
    }
}

const fn vk(title: &'static str, keys: &'static [&'static str]) -> Variant {
    Variant { keys, ..v(title) }
}

const fn vs(title: &'static str, bar_title: &'static str, symbol: &'static str) -> Variant {
    Variant {
        bar_title: Some(bar_title),
        symbol: Some(symbol),
        ..v(title)
    }
}

const NO_VARIANT: Variant = Variant {
    title: None,
    bar_title: None,
    symbol: None,
    keys: &[],
};

impl Spec {
    const fn bar(mut self, bar_title: &'static str) -> Spec {
        self.bar_title = Some(bar_title);
        self
    }
    const fn sym(mut self, symbol: &'static str) -> Spec {
        self.symbol = Some(symbol);
        self
    }
    const fn keys(mut self, keys: &'static [&'static str]) -> Spec {
        self.keys = keys;
        self
    }
    /// `inWindow`.
    const fn window(mut self) -> Spec {
        self.scope = Some(Scope::Window);
        self
    }
    /// `appWide`.
    const fn app(mut self) -> Spec {
        self.app = true;
        self
    }
    /// `littleArdia: "page"`.
    const fn little_page(mut self) -> Spec {
        self.little_ardia = Some(InLittleArdia::Page);
        self
    }
    /// `pageInLittleArdia`.
    const fn page(self) -> Spec {
        let mut spec = self.little_page();
        spec.scope = Some(Scope::Page);
        spec
    }
    /// `offInLittleArdia`.
    const fn off(mut self) -> Spec {
        self.little_ardia = Some(InLittleArdia::Off);
        self
    }
    /// `windowOffInLittleArdia`.
    const fn window_off(self) -> Spec {
        self.window().off()
    }
    const fn internal(mut self) -> Spec {
        self.on_internal_pages = true;
        self
    }
    const fn variants(mut self, variants: &'static [(&'static str, Variant)]) -> Spec {
        self.variants = variants;
        self
    }
    const fn toggles(mut self, setting: &'static str) -> Spec {
        self.toggles = Some(setting);
        self
    }
    const fn chooses(mut self, setting: &'static str) -> Spec {
        self.chooses = Some(setting);
        self
    }
}

macro_rules! catalog {
    ($($cmd:ident = $name:literal => $spec:expr,)*) => {
        /// `BrowserCommand`: a command id of the catalog, in its source order.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Cmd { $($cmd,)* }

        /// `COMMANDS` (`commandCatalog.ts:31-180`), indexed by `Cmd as usize`.
        const SPECS: &[Spec] = &[$($spec,)*];

        impl Cmd {
            /// Every command, in source order (`ALL_COMMANDS`).
            pub const ALL: &[Cmd] = &[$(Cmd::$cmd,)*];

            /// The id string, as a menu item and a shortcut override store it.
            pub fn name(self) -> &'static str {
                match self { $(Cmd::$cmd => $name,)* }
            }
        }
    };
}

const SELECT_TAB: &[(&str, Variant)] = &[
    ("1", vk("Select Tab 1", &["⌘1"])),
    ("2", vk("Select Tab 2", &["⌘2"])),
    ("3", vk("Select Tab 3", &["⌘3"])),
    ("4", vk("Select Tab 4", &["⌘4"])),
    ("5", vk("Select Tab 5", &["⌘5"])),
    ("6", vk("Select Tab 6", &["⌘6"])),
    ("7", vk("Select Tab 7", &["⌘7"])),
    ("8", vk("Select Tab 8", &["⌘8"])),
];

catalog! {
    NewTab = "newTab" => t("New Tab").sym("plus").keys(&["⌘T"]),
    NewWindow = "newWindow" => t("New Window").sym("macwindow").keys(&["⌘N"]),
    NewIncognitoWindow = "newIncognitoWindow" => t("New Incognito Window").sym("eyeglasses").keys(&["⇧⌘N"]),
    NewLittleArdia = "newLittleArdia" => t("New Little Ardia Window").keys(&["⌥⌘N"]),
    ToggleOpenLinksInLittleArdia = "toggleOpenLinksInLittleArdia" => t("Open Links from Other Apps in Main Window"),
    ReopenClosedTab = "reopenClosedTab" => t("Reopen Closed Tab").sym("arrow.uturn.backward").keys(&["⇧⌘T"]).little_page(),
    ReopenClosedWindow = "reopenClosedWindow" => t("Reopen Closed Window"),
    RestoreClosed = "restoreClosed" => BASE.little_page(),
    ClearRecentlyClosed = "clearRecentlyClosed" => t("Clear Recently Closed").sym("trash").app(),
    FocusCommandBar = "focusCommandBar" => t("Open Command Bar").keys(&["⌘L", "⌃F5"]).window(),
    CloseTab = "closeTab" => t("Close Tab").sym("xmark").keys(&["⌘W"]).window(),
    CloseAllTabs = "closeAllTabs" => t("Close All Tabs").sym("xmark.square").keys(&["⇧⌘K"]).window_off(),
    Print = "print" => t("Print…").sym("printer").keys(&["⌘P"]).page(),
    CopyUrl = "copyUrl" => t("Copy URL").sym("link").keys(&["⇧⌘C"]).page().internal(),
    CopyUrlAsMarkdown = "copyUrlAsMarkdown" => t("Copy URL as Markdown").sym("link").keys(&["⌥⇧⌘C"]).page().internal(),
    FindInPage = "findInPage" => t("Find…").bar("Find in Page").sym("text.magnifyingglass").keys(&["⌘F"]).page(),
    FindNext = "findNext" => t("Find Next").keys(&["⌘G"]).page(),
    FindPrevious = "findPrevious" => t("Find Previous").keys(&["⇧⌘G"]).page(),
    HideElement = "hideElement" => t("Hide Element…").bar("Hide an Element on This Page").sym("eye.slash").keys(&["⇧⌘H"]).page(),
    ShowHiddenElements = "showHiddenElements" => t("Hidden Elements on This Site…").bar("Show Hidden Elements on This Site").sym("eye").keys(&["⇧⌘U"]).page(),
    SetAppearance = "setAppearance" => BASE.chooses("appearance").variants(&[
        ("auto", vs("Automatic", "Use System Appearance", "circle.lefthalf.filled")),
        ("light", vs("Light", "Light Appearance", "sun.max")),
        ("dark", vs("Dark", "Dark Appearance", "moon")),
    ]),
    Reload = "reload" => t("Refresh").bar("Reload Page").sym("arrow.clockwise").keys(&["⌘R"]).page(),
    ForceReload = "forceReload" => t("Force Refresh the Page").bar("Force Reload Page").sym("arrow.clockwise").keys(&["⇧⌘R"]).page(),
    ToggleTabLayout = "toggleTabLayout" => t("Show Tabs in Sidebar").keys(&["⇧⌘S"]).window_off(),
    ToggleSidebarSide = "toggleSidebarSide" => t("Sidebar on Right").sym("sidebar.right").off(),
    ToggleSidebar = "toggleSidebar" => t("Auto-Hide Tabs").sym("sidebar.left").keys(&["⌘S", "⇧⌘L", "⇧⌘F"]).window_off(),
    OpenSplitPane = "openSplitPane" => t("Open Split Pane").keys(&["⌃⇧=", "⌃+"]).window_off(),
    UseSelectionForFind = "useSelectionForFind" => t("Use Selection for Find").keys(&["⌘E"]).page(),
    FindAndReplace = "findAndReplace" => t("Find and Replace…").keys(&["⌥⌘F"]).page(),
    JumpToSelection = "jumpToSelection" => t("Jump to Selection").keys(&["⌘J"]).page(),
    FocusNextPane = "focusNextPane" => t("Focus Next Split Pane").keys(&["⌃⇧]", "⌃}"]).off(),
    FocusPreviousPane = "focusPreviousPane" => t("Focus Previous Split Pane").keys(&["⌃⇧[", "⌃{"]).off(),
    ToggleFullUrl = "toggleFullUrl" => t("Show Full URL").sym("text.alignleft").toggles("showFullUrl"),
    ToggleJavaScriptFromAppleEvents = "toggleJavaScriptFromAppleEvents" => t("Allow JavaScript from Apple Events").toggles("allowJavaScriptFromAppleEvents"),
    ToggleAddressBar = "toggleAddressBar" => t("Show Address Bar in Sidebar").off(),
    ToggleMinimalism = "toggleMinimalism" => t("Minimalism Mode").bar("Toggle Minimalism Mode").sym("rectangle.leftthird.inset.filled").keys(&["⌃⌘M"]).toggles("minimalismMode").off(),
    Cast = "cast" => t("Cast…").little_page(),
    ZoomReset = "zoomReset" => t("Zoom to Actual Size").bar("Actual Size").sym("1.magnifyingglass").keys(&["⌘0"]).page(),
    ZoomIn = "zoomIn" => t("Zoom In").sym("plus.magnifyingglass").keys(&["⌘+", "⌘="]).page(),
    ZoomOut = "zoomOut" => t("Zoom Out").sym("minus.magnifyingglass").keys(&["⌘-"]).page(),
    DevTools = "devTools" => t("Developer Tools").sym("hammer").keys(&["⌥⌘I"]).page(),
    ToggleDevTools = "toggleDevTools" => t("Toggle Developer Tools").keys(&["F12"]).page(),
    JavaScriptConsole = "javaScriptConsole" => t("JavaScript Console").keys(&["⌥⌘J"]).page(),
    InspectElements = "inspectElements" => t("Inspect Elements").keys(&["⌥⌘C"]).page(),
    ViewSource = "viewSource" => t("View Source").keys(&["⌥⌘U"]).page(),
    Back = "back" => t("Go Back").keys(&["⌘[", "⌘←"]).window().little_page(),
    Forward = "forward" => t("Go Forward").keys(&["⌘]", "⌘→"]).window().little_page(),
    NextTab = "nextTab" => t("Next Tab").keys(&["⇧⌘]", "⌘}", "⌃⇥", "⌃⇟", "⌥⌘↓"]).window_off(),
    PreviousTab = "previousTab" => t("Previous Tab").keys(&["⇧⌘[", "⌘{", "⌃⇧⇥", "⌃⇞", "⌥⌘↑"]).window_off(),
    SelectTab = "selectTab" => BASE.window_off().variants(SELECT_TAB),
    SelectLastTab = "selectLastTab" => t("Select Last Tab").keys(&["⌘9"]).window_off(),
    TogglePin = "togglePin" => t("Move to Top Apps").sym("pin").window_off().variants(&[
        ("tile", v("Move Pinned Tab to Top Apps")),
        ("row", NO_VARIANT),
    ]),
    TogglePinnedRow = "togglePinnedRow" => t("Move to Pinned").keys(&["⌥⇧⌘D"]).window_off(),
    DuplicateTab = "duplicateTab" => t("Duplicate").bar("Duplicate Tab").sym("plus.square.on.square").window_off(),
    MoveTabToProfile = "moveTabToProfile" => BASE.window_off(),
    MoveTabToWindow = "moveTabToWindow" => BASE.window_off(),
    BookmarkPage = "bookmarkPage" => t("Add to Bookmarks…").sym("bookmark").keys(&["⌘D"]).page().internal(),
    AddBookmarkToFolder = "addBookmarkToFolder" => BASE.page().internal(),
    OpenBookmark = "openBookmark" => BASE.window().little_page(),
    AddFolderToSidebar = "addFolderToSidebar" => BASE,
    RestoreArcFolders = "restoreArcFolders" => BASE,
    ToggleMute = "toggleMute" => t("Mute Tab").sym("speaker.slash").page(),
    TogglePageEngine = "togglePageEngine" => t("Open Page in WebKit"),
    ToggleReader = "toggleReader" => t("Show Reader").bar("Toggle Reading Mode").sym("doc.plaintext").keys(&["⌥⌘R"]).page(),
    Downloads = "downloads" => t("Downloads").sym("arrow.down.circle").keys(&["⇧⌘J", "⌥⌘L"]).window().little_page(),
    MergeAllWindows = "mergeAllWindows" => t("Merge All Windows").sym("rectangle.stack").window_off(),
    SwitchProfile = "switchProfile" => BASE.window(),
    NextProfile = "nextProfile" => t("Next Profile").keys(&["⌥⌘→"]).window(),
    PreviousProfile = "previousProfile" => t("Previous Profile").keys(&["⌥⌘←"]).window(),
    NewProfile = "newProfile" => t("New Profile…").sym("person.crop.circle.badge.plus"),
    OpenSettings = "openSettings" => t("Settings…").sym("gearshape").keys(&["⌘,"]),
    ImportBrowserData = "importBrowserData" => t("Import from Another Browser…").bar("Import Browser Data").sym("square.and.arrow.down"),
    ShowHistory = "showHistory" => t("Show History…").bar("History").sym("clock").keys(&["⌘Y"]),
    ClearBrowsingData = "clearBrowsingData" => t("Clear Browsing Data…").sym("trash").keys(&["⇧⌘⌫"]),
    ManageBookmarks = "manageBookmarks" => t("Manage Bookmarks").bar("Bookmarks").sym("book").keys(&["⌥⌘B"]),
    ExportBookmarks = "exportBookmarks" => t("Export Bookmarks…").sym("square.and.arrow.up"),
    BookmarkAllTabs = "bookmarkAllTabs" => t("Bookmark All Tabs…").keys(&["⇧⌘D"]).off(),
    SetBookmarksBar = "setBookmarksBar" => BASE.chooses("bookmarksBar").variants(&[
        ("always", v("Always")),
        ("newTab", v("On New Tab Only")),
        ("never", v("Never")),
    ]),
    ToggleBookmarksBar = "toggleBookmarksBar" => t("Toggle Bookmarks Bar").sym("menubar.rectangle").keys(&["⇧⌘B"]),
    NewTabInGroup = "newTabInGroup" => t("New Tab in Group").keys(&["⌥⌘T", "⌃⌘C"]).window_off(),
    NewGroupWithTabs = "newGroupWithTabs" => t("New Group with Tab").sym("folder.badge.plus").keys(&["⌃⌘N", "⌃⌘P"]).window_off(),
    CleanUpTabs = "cleanUpTabs" => t("Clean Up Tabs").sym("sparkles").keys(&["⌥⌘K"]).window_off(),
    TidyPins = "tidyPins" => t("Tidy Pins").sym("sparkles"),
    SearchTabs = "searchTabs" => t("Search Tabs…").sym("magnifyingglass").keys(&["⇧⌘A"]).window_off(),
    RenameTab = "renameTab" => t("Rename…").bar("Rename Tab").sym("pencil").window_off(),
    ChangeTabIcon = "changeTabIcon" => t("Change Icon…").window_off(),
    ReturnToPinnedUrl = "returnToPinnedUrl" => t("Back to Pinned URL").keys(&["⌘↩"]).window_off(),
    TabSwitcher = "tabSwitcher" => BASE.window_off().variants(&[
        ("forward", v("Tab Switcher (forward)")),
        ("backward", v("Tab Switcher (backward)")),
    ]),
    Share = "share" => t("Share…").sym("square.and.arrow.up").keys(&["⌥⌘S"]).page(),
    ReportProblem = "reportProblem" => t("Report a Problem…").keys(&["⌥⇧⌘I"]).app(),
    KeyboardShortcuts = "keyboardShortcuts" => t("Keyboard Shortcuts").sym("keyboard"),
    CopyDiagnostics = "copyDiagnostics" => t("Copy Diagnostics").app(),
    CopyLastFreeze = "copyLastFreeze" => t("Copy Last Freeze").app(),
    ToolTour = "toolTour" => t("Tool Tour").app(),
    VideoTour = "videoTour" => t("Video Tour").app(),
    ReleaseNotes = "releaseNotes" => t("Release Notes").app(),
    ShowOnboarding = "showOnboarding" => t("Show Onboarding").app(),
    TaskManager = "taskManager" => t("Task Manager").app(),
    OpenExtension = "openExtension" => BASE.little_page(),
    AddExtension = "addExtension" => t("Add Extension…").little_page(),
    ManageExtensions = "manageExtensions" => t("Manage Extensions…"),
    PinExtensions = "pinExtensions" => t("Pin Extensions…"),
    Autofill = "autofill" => BASE.little_page().variants(&[
        ("contact", v("Contact…")),
        ("passwords", v("Passwords…")),
        ("creditCard", v("Credit Card…")),
    ]),
    OpenFile = "openFile" => t("Open File…").keys(&["⌘O"]),
    SavePage = "savePage" => t("Save Page As…").page(),
    EmailPageLocation = "emailPageLocation" => t("Email Page Location").keys(&["⇧⌘I"]).page(),
    PrintWithSystemDialog = "printWithSystemDialog" => t("Print Using System Dialog…").keys(&["⌥⌘P"]).page(),
    Stop = "stop" => t("Stop").keys(&["⌘."]).page(),
    CaretBrowsing = "caretBrowsing" => t("Caret Browsing").keys(&["F7"]).page(),
    MoveTabDown = "moveTabDown" => t("Move Tab Down").keys(&["⌃⇧⇟"]).window_off(),
    MoveTabUp = "moveTabUp" => t("Move Tab Up").keys(&["⌃⇧⇞"]).window_off(),
    CloseTabGroup = "closeTabGroup" => t("Close Group").keys(&["⌃⌘W"]).window_off(),
    OpenProfileMenu = "openProfileMenu" => t("Show Profiles Menu").keys(&["⇧⌘M"]).window(),
}

/// `STANDARD_ITEMS` (`commandCatalog.ts:188-225`): the AppKit actions of the menu and their default keys.
pub const STANDARD_ITEMS: &[(&str, &[&str])] = &[
    ("std:quit:", &["⌘Q"]),
    ("std:hide:", &["⌘H"]),
    ("std:hideOtherApplications:", &["⌥⌘H"]),
    ("std:unhideAllApplications:", &[]),
    ("std:closeWindow:", &["⇧⌘W"]),
    ("std:undo:", &["⌘Z"]),
    ("std:redo:", &["⇧⌘Z"]),
    ("std:cut:", &["⌘X"]),
    ("std:copy:", &["⌘C"]),
    ("std:paste:", &["⌘V"]),
    ("std:pasteAndMatchStyle:", &["⇧⌘V", "⌥⇧⌘V"]),
    ("std:delete:", &[]),
    ("std:selectAll:", &["⌘A"]),
    ("std:showGuessPanel:", &["⌘:"]),
    ("std:checkSpelling:", &["⌘;"]),
    ("std:toggleContinuousSpellChecking:", &[]),
    ("std:toggleGrammarChecking:", &[]),
    ("std:toggleAutomaticSpellingCorrection:", &[]),
    ("std:orderFrontSubstitutionsPanel:", &[]),
    ("std:toggleSmartInsertDelete:", &[]),
    ("std:toggleAutomaticQuoteSubstitution:", &[]),
    ("std:toggleAutomaticDashSubstitution:", &[]),
    ("std:toggleAutomaticLinkDetection:", &[]),
    ("std:toggleAutomaticDataDetection:", &[]),
    ("std:toggleAutomaticTextReplacement:", &[]),
    ("std:uppercaseWord:", &[]),
    ("std:lowercaseWord:", &[]),
    ("std:capitalizeWord:", &[]),
    ("std:startSpeaking:", &[]),
    ("std:stopSpeaking:", &[]),
    ("std:toggleFullScreen:", &["🌐F", "⌃⌘F"]),
    ("std:performMiniaturize:", &["⌘M"]),
    ("std:miniaturizeAll:", &["⌥⌘M"]),
    ("std:performZoom:", &[]),
    ("std:arrangeWindowsInFront:", &[]),
    ("std:toggleKeepOnTop:", &[]),
];

impl Cmd {
    pub fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }

    /// The command of an id string.
    pub fn parse(name: &str) -> Option<Cmd> {
        Cmd::ALL.iter().copied().find(|cmd| cmd.name() == name)
    }

    /// `isAppCommand`: the command runs without a window.
    pub fn is_app(self) -> bool {
        self.spec().app
    }

    /// `variantArg`: the argument when it names a variant of the command.
    pub fn variant_arg(self, arg: Option<&str>) -> Option<&'static str> {
        let arg = arg?;
        self.spec()
            .variants
            .iter()
            .find(|(name, _)| *name == arg)
            .map(|(name, _)| *name)
    }

    /// `variantOf`: the variant of `arg` when it has one, else the command's own title, bar title, symbol and keys.
    fn variant(self, arg: Option<&str>) -> Variant {
        let spec = self.spec();
        let own = Variant {
            title: spec.title,
            bar_title: spec.bar_title,
            symbol: spec.symbol,
            keys: spec.keys,
        };
        arg.and_then(|arg| spec.variants.iter().find(|(name, _)| *name == arg))
            .map_or(own, |(_, variant)| *variant)
    }

    /// `commandTitle`.
    pub fn title(self, arg: Option<&str>) -> Option<&'static str> {
        self.variant(arg).title
    }

    /// `commandBarTitle`: the bar title, else the title without its ellipsis.
    pub fn bar_title(self, arg: Option<&str>) -> String {
        let variant = self.variant(arg);
        variant.bar_title.map_or_else(
            || {
                let title = variant.title.unwrap_or("");
                title.strip_suffix('…').unwrap_or(title).to_owned()
            },
            str::to_owned,
        )
    }

    /// `commandSymbol`.
    pub fn symbol(self, arg: Option<&str>) -> Option<&'static str> {
        self.variant(arg).symbol.or(self.spec().symbol)
    }
}

fn commands_where(test: impl Fn(&Spec) -> bool) -> Vec<Cmd> {
    Cmd::ALL
        .iter()
        .copied()
        .filter(|cmd| test(cmd.spec()))
        .collect()
}

/// `PAGE_COMMANDS`.
pub fn page_commands() -> Vec<Cmd> {
    commands_where(|c| c.scope == Some(Scope::Page))
}

/// `PAGE_COMMANDS_OFF_INTERNAL_PAGES`.
pub fn page_commands_off_internal_pages() -> Vec<Cmd> {
    commands_where(|c| c.scope == Some(Scope::Page) && !c.on_internal_pages)
}

/// `WINDOW_COMMANDS`: every command with a scope.
pub fn window_commands() -> Vec<Cmd> {
    commands_where(|c| c.scope.is_some())
}

/// `LITTLE_ARDIA_DISABLED_COMMANDS`.
pub fn little_ardia_disabled_commands() -> Vec<Cmd> {
    commands_where(|c| c.little_ardia == Some(InLittleArdia::Off))
}

/// `LITTLE_ARDIA_PAGE_COMMANDS`.
pub fn is_little_ardia_page_command(cmd: Cmd) -> bool {
    cmd.spec().little_ardia == Some(InLittleArdia::Page)
}

/// `UNAVAILABLE_COMMANDS` (`commandCatalog.ts:236-241`): the commands this build cannot run.
pub fn unavailable_commands(features: &Features) -> Vec<Cmd> {
    let mut list = Vec::new();
    if !features.split_view {
        list.extend([
            Cmd::OpenSplitPane,
            Cmd::FocusNextPane,
            Cmd::FocusPreviousPane,
        ]);
    }
    if !features.exports_bookmarks_and_passwords {
        list.push(Cmd::ExportBookmarks);
    }
    if !features.web_kit {
        list.push(Cmd::TogglePageEngine);
    }
    if !features.content_blocker {
        list.extend([Cmd::HideElement, Cmd::ShowHiddenElements]);
    }
    list
}

/// A change to one setting: a flipped boolean or a chosen value (`settingChange`'s `Partial<Settings>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingChange {
    Flip { key: &'static str, to: bool },
    Choose { key: &'static str, to: &'static str },
}

/// `settingChange` (`commandCatalog.ts:252-257`).
pub fn setting_change(cmd: Cmd, arg: Option<&str>, src: &Snapshot) -> Option<SettingChange> {
    let spec = cmd.spec();
    if let Some(key) = spec.toggles {
        return Some(SettingChange::Flip {
            key,
            to: !src.flag(key),
        });
    }
    let to = cmd.variant_arg(arg)?;
    spec.chooses.map(|key| SettingChange::Choose { key, to })
}

/// `settingChecks` (`commandCatalog.ts:259-265`): the item ids that show a check for the settings.
pub fn setting_checks(src: &Snapshot) -> Vec<String> {
    Cmd::ALL
        .iter()
        .filter_map(|cmd| {
            let spec = cmd.spec();
            if let Some(key) = spec.toggles {
                return src.flag(key).then(|| cmd.name().to_owned());
            }
            spec.chooses
                .map(|key| format!("{}:{}", cmd.name(), src.choice(key)))
        })
        .collect()
}

/// `PROFILE_SHORTCUT_COUNT`: profiles 1 to 9 have a switch key.
const PROFILE_SHORTCUT_COUNT: usize = 9;
/// `OVERRIDABLE_PER_ITEM_COMMANDS`: commands whose rows get their own shortcut once the user sets one.
const OVERRIDABLE_PER_ITEM_COMMANDS: [Cmd; 1] = [Cmd::OpenExtension];

fn source(id: String, keys: &[&str]) -> ShortcutSource {
    ShortcutSource {
        id,
        keys: keys
            .iter()
            .map(|k| parse_shortcut(k))
            .collect::<Vec<Shortcut>>(),
        fixed: false,
    }
}

/// `staticShortcutSources` (`commandCatalog.ts:285-294`): every command, each variant and each standard item.
pub fn static_shortcut_sources() -> Vec<ShortcutSource> {
    let mut sources = Vec::new();
    for cmd in Cmd::ALL {
        let spec = cmd.spec();
        sources.push(source(cmd.name().to_owned(), spec.keys));
        for (arg, variant) in spec.variants {
            sources.push(source(format!("{}:{arg}", cmd.name()), variant.keys));
        }
    }
    for (id, keys) in STANDARD_ITEMS {
        sources.push(source((*id).to_owned(), keys));
    }
    sources
}

/// `shortcutSources` (`commandCatalog.ts:298-308`): the static sources, the profile switch and Little Ardia rows,
/// and the per-item rows the user overrode.
pub fn shortcut_sources(profile_ids: &[String], overridden_ids: &[String]) -> Vec<ShortcutSource> {
    let mut sources = static_shortcut_sources();
    for (i, id) in profile_ids.iter().enumerate() {
        let key = (i < PROFILE_SHORTCUT_COUNT).then(|| profile_switch_key(i + 1));
        sources.push(source(
            format!("switchProfile:{id}"),
            &key.as_deref().into_iter().collect::<Vec<_>>(),
        ));
        sources.push(source(format!("newLittleArdia:{id}"), &[]));
    }
    for id in overridden_ids {
        let per_item = OVERRIDABLE_PER_ITEM_COMMANDS
            .iter()
            .any(|cmd| id.starts_with(&format!("{}:", cmd.name())));
        if per_item {
            sources.push(source(id.clone(), &[]));
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_keeps_ardia_ids_titles_and_variants() {
        assert_eq!(Cmd::ALL.len(), 113);
        assert_eq!(Cmd::ALL.len(), SPECS.len());
        for cmd in Cmd::ALL {
            assert_eq!(Cmd::parse(cmd.name()), Some(*cmd));
        }
        assert_eq!(Cmd::FindInPage.title(None), Some("Find…"));
        assert_eq!(Cmd::FindInPage.bar_title(None), "Find in Page");
        assert_eq!(Cmd::OpenSettings.bar_title(None), "Settings");
        assert_eq!(Cmd::SelectTab.title(Some("3")), Some("Select Tab 3"));
        assert_eq!(Cmd::SetAppearance.symbol(Some("dark")), Some("moon"));
        // `row` is an empty variant, as in Ardia: the catalog has no title for it.
        assert_eq!(Cmd::TogglePin.title(Some("row")), None);
        assert_eq!(
            Cmd::TogglePin.title(Some("tile")),
            Some("Move Pinned Tab to Top Apps")
        );
        assert_eq!(Cmd::SelectTab.variant_arg(Some("9")), None);
        assert!(Cmd::ReportProblem.is_app() && !Cmd::NewTab.is_app());
        assert!(page_commands().contains(&Cmd::Print));
        assert!(!page_commands_off_internal_pages().contains(&Cmd::CopyUrl));
        assert!(little_ardia_disabled_commands().contains(&Cmd::CloseAllTabs));
    }

    #[test]
    fn shortcut_sources_add_profiles_and_per_item_overrides() {
        let profiles: Vec<String> = (0..10).map(|i| format!("p{i}")).collect();
        let sources = shortcut_sources(&profiles, &["openExtension:abc".into(), "newTab".into()]);
        let keys_of = |id: &str| sources.iter().find(|s| s.id == id).map(|s| s.keys.clone());
        assert_eq!(
            keys_of("switchProfile:p0"),
            Some(vec![parse_shortcut("⌃1")])
        );
        assert_eq!(
            keys_of("switchProfile:p9"),
            Some(vec![]),
            "the tenth profile has no key"
        );
        assert_eq!(keys_of("openExtension:abc"), Some(vec![]));
        assert_eq!(keys_of("selectTab:8"), Some(vec![parse_shortcut("⌘8")]));
        assert_eq!(keys_of("std:toggleFullScreen:").map(|k| k.len()), Some(2));
    }
}
