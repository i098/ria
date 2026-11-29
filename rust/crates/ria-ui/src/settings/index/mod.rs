// Ported from ardia apps/browser/src/components/settings/settingsIndex.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings index: the panes, and every setting row with its pane, section and show rule.
//!
//! The Settings sidebar, the row titles of every pane and the Settings search read it. The user
//! does not open it.
//!
//! Changes from Ardia: `SettingId` is a closed enum, where Ardia uses the `<pane>.<rowKey>` string
//! of an object key.

mod advanced_rows;
mod appearance_rows;
mod automation_rows;
mod general_rows;
pub mod placeholder;
mod plugin_rows;
mod profile_rows;
mod shortcut_rows;
mod tab_rows;
pub mod types;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use advanced_rows::advanced_rows;
use appearance_rows::appearance_rows;
use automation_rows::automation_rows;
use general_rows::general_rows;
use placeholder::{OfficialPlugin, Platform, placeholder_official_catalogue, placeholder_platform};
use plugin_rows::{SETTING_ALIASES, plugin_rows};
use profile_rows::profile_rows;
use ria_state::settings::Settings;
use ria_state::shared::platform_chrome::ADVANCED_PANE_SYMBOL;
use rune::{Cx, El, el};
use shortcut_rows::shortcut_rows;
use tab_rows::tab_rows;
use types::{SettingRow, SettingSection, SettingsEnv, Shown};

use crate::host::Host;

/// The Settings window screen that `shell.rs` shows for `Route::Settings`. It draws nothing until the
/// window issue replaces it; this issue owns the index data, not the screen (scaffold stub of #217).
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    el()
}

/// Declares [`SettingId`] from `Variant = "<pane>.<rowKey>"` rows.
macro_rules! setting_ids {
    ($($variant:ident = $id:literal),* $(,)?) => {
        /// A row of the Settings index: `<pane>.<rowKey>` (`SettingId`, settingsIndex.ts:34).
        ///
        /// The list is closed, so a pane cannot name a setting that has no row.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum SettingId {
            $($variant,)*
        }

        impl SettingId {
            /// Every id, in the order of [`SETTINGS`].
            pub const ALL: &'static [SettingId] = &[$(SettingId::$variant,)*];

            /// `<pane>.<rowKey>`.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(SettingId::$variant => $id,)*
                }
            }
        }

        impl fmt::Display for SettingId {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

setting_ids! {
    GeneralDefaultBrowser = "general.defaultBrowser",
    GeneralOpenAtLogin = "general.openAtLogin",
    GeneralWindowsAndTabs = "general.windowsAndTabs",
    GeneralAskBefore = "general.askBefore",
    GeneralEngineMode = "general.engineMode",
    GeneralDownloadsFolder = "general.downloadsFolder",
    GeneralSeparateDownloadFolders = "general.separateDownloadFolders",
    GeneralAskWhereToSave = "general.askWhereToSave",
    GeneralBlockAds = "general.blockAds",
    GeneralBlockTrackers = "general.blockTrackers",
    GeneralBlockCookieBanners = "general.blockCookieBanners",
    GeneralFilterLists = "general.filterLists",
    GeneralSync = "general.sync",
    GeneralSyncFolder = "general.syncFolder",
    GeneralWhatSyncs = "general.whatSyncs",
    GeneralSyncDevices = "general.syncDevices",
    GeneralAutoUpdate = "general.autoUpdate",
    GeneralUpdateChannel = "general.updateChannel",
    GeneralVersion = "general.version",
    GeneralShareDiagnostics = "general.shareDiagnostics",
    GeneralCrashDetails = "general.crashDetails",
    GeneralImportBrowser = "general.importBrowser",
    GeneralRedoSetup = "general.redoSetup",
    ProfilesProfiles = "profiles.profiles",
    ProfilesDefaultProfile = "profiles.defaultProfile",
    ProfilesShowProfileDots = "profiles.showProfileDots",
    ProfilesShareTopApps = "profiles.shareTopApps",
    ProfilesSpacesFollowAppearance = "profiles.spacesFollowAppearance",
    ProfilesThemeColor = "profiles.themeColor",
    ProfilesSyncThisProfile = "profiles.syncThisProfile",
    ProfilesProfileDownloadsFolder = "profiles.profileDownloadsFolder",
    ProfilesPreloadPages = "profiles.preloadPages",
    ProfilesSiteSettings = "profiles.siteSettings",
    ProfilesSearchEngine = "profiles.searchEngine",
    ProfilesOtherEngines = "profiles.otherEngines",
    ProfilesSuggestWhileTyping = "profiles.suggestWhileTyping",
    ProfilesShowSelectionSearch = "profiles.showSelectionSearch",
    ProfilesPasswordManager = "profiles.passwordManager",
    ProfilesOfferToSavePasswords = "profiles.offerToSavePasswords",
    ProfilesPasswords = "profiles.passwords",
    ProfilesAddresses = "profiles.addresses",
    ProfilesSavedAddresses = "profiles.savedAddresses",
    ProfilesCards = "profiles.cards",
    ProfilesSavedCards = "profiles.savedCards",
    ProfilesExtensions = "profiles.extensions",
    ProfilesWebStore = "profiles.webStore",
    ProfilesExportBookmarks = "profiles.exportBookmarks",
    ProfilesClearBrowsingData = "profiles.clearBrowsingData",
    TabsLayout = "tabs.layout",
    TabsSidebarSide = "tabs.sidebarSide",
    TabsAutoHideTabs = "tabs.autoHideTabs",
    TabsHideToolbarWhileScrolling = "tabs.hideToolbarWhileScrolling",
    TabsButtons = "tabs.buttons",
    TabsBadges = "tabs.badges",
    TabsSleepingTabs = "tabs.sleepingTabs",
    TabsKeepTopAppsRunning = "tabs.keepTopAppsRunning",
    TabsClosedTopAppTiles = "tabs.closedTopAppTiles",
    TabsBalancedTopApps = "tabs.balancedTopApps",
    TabsTopAppFolders = "tabs.topAppFolders",
    TabsTabReorderHaptics = "tabs.tabReorderHaptics",
    TabsSwipeBetweenTabs = "tabs.swipeBetweenTabs",
    TabsShowTabHoverMenu = "tabs.showTabHoverMenu",
    TabsShowFullUrlInTabHoverMenu = "tabs.showFullUrlInTabHoverMenu",
    TabsAutoPictureInPicture = "tabs.autoPictureInPicture",
    TabsPlayingNowAcrossProfiles = "tabs.playingNowAcrossProfiles",
    TabsVideoUpscaling = "tabs.videoUpscaling",
    TabsNewTabOpens = "tabs.newTabOpens",
    TabsNewTabUrl = "tabs.newTabUrl",
    TabsNewTabPosition = "tabs.newTabPosition",
    TabsAppLinksFirst = "tabs.appLinksFirst",
    TabsShareTabsAcrossWindows = "tabs.shareTabsAcrossWindows",
    TabsOpenLinksInLittleArdia = "tabs.openLinksInLittleArdia",
    TabsLittleArdiaOpensNewTabLinks = "tabs.littleArdiaOpensNewTabLinks",
    TabsLittleArdiaShortcutFromAnyApp = "tabs.littleArdiaShortcutFromAnyApp",
    TabsPeekLinksToOtherSites = "tabs.peekLinksToOtherSites",
    TabsNewTabLinksOpenIn = "tabs.newTabLinksOpenIn",
    TabsPopupsOpenAsTabs = "tabs.popupsOpenAsTabs",
    TabsPeekButtons = "tabs.peekButtons",
    TabsCleanUp = "tabs.cleanUp",
    TabsSuggestCleanUp = "tabs.suggestCleanUp",
    TabsTidyTabs = "tabs.tidyTabs",
    AppearanceTheme = "appearance.theme",
    AppearanceInterfaceStyle = "appearance.interfaceStyle",
    AppearanceGlassTint = "appearance.glassTint",
    AppearanceElementOutlines = "appearance.elementOutlines",
    AppearanceExtendWebsiteColor = "appearance.extendWebsiteColor",
    AppearanceSelectedTabGlow = "appearance.selectedTabGlow",
    AppearanceSelectedTopApp = "appearance.selectedTopApp",
    AppearanceAppIcon = "appearance.appIcon",
    AppearanceWindowButtons = "appearance.windowButtons",
    AppearanceInterfaceScale = "appearance.interfaceScale",
    AppearanceSidebarTextSize = "appearance.sidebarTextSize",
    AppearanceSidebarTextContrast = "appearance.sidebarTextContrast",
    AppearanceCtrlTab = "appearance.ctrlTab",
    AppearanceAddressBar = "appearance.addressBar",
    AppearanceCompactToolbar = "appearance.compactToolbar",
    AppearanceCommandBarPlacement = "appearance.commandBarPlacement",
    AppearanceCommandBarOnClick = "appearance.commandBarOnClick",
    AppearanceAddressBarButtons = "appearance.addressBarButtons",
    AppearanceMinimalismMode = "appearance.minimalismMode",
    AppearanceBookmarksBar = "appearance.bookmarksBar",
    AppearancePageFrame = "appearance.pageFrame",
    AppearanceFullScreenFrame = "appearance.fullScreenFrame",
    AppearanceTabCornerRadius = "appearance.tabCornerRadius",
    AutomationsCalendarAccess = "automations.calendarAccess",
    AutomationsMeetingAlert = "automations.meetingAlert",
    AutomationsMeetingAlertCondition = "automations.meetingAlertCondition",
    AutomationsCalendarPreview = "automations.calendarPreview",
    AutomationsCountdown = "automations.countdown",
    AutomationsGroupMeetingTabs = "automations.groupMeetingTabs",
    AutomationsLiveFolders = "automations.liveFolders",
    AutomationsGithub = "automations.github",
    AutomationsBitbucket = "automations.bitbucket",
    AutomationsNotion = "automations.notion",
    AutomationsConfluence = "automations.confluence",
    AutomationsGdrive = "automations.gdrive",
    AutomationsLinkRules = "automations.linkRules",
    AutomationsTestLink = "automations.testLink",
    AutomationsLinkFallback = "automations.linkFallback",
    AutomationsLinkFallbackGroup = "automations.linkFallbackGroup",
    AutomationsAppLinks = "automations.appLinks",
    PluginsOfficial = "plugins.official",
    PluginsCli = "plugins.cli",
    PluginsAi = "plugins.ai",
    PluginsPlugins = "plugins.plugins",
    ShortcutsMenuCommands = "shortcuts.menuCommands",
    ShortcutsExtensionShortcuts = "shortcuts.extensionShortcuts",
    ShortcutsUndoReopensClosedTab = "shortcuts.undoReopensClosedTab",
    ShortcutsPeekModifier = "shortcuts.peekModifier",
    ShortcutsSplitLinkModifier = "shortcuts.splitLinkModifier",
    ShortcutsCmdClickCreatesTabGroup = "shortcuts.cmdClickCreatesTabGroup",
    ShortcutsOptShiftClickOpensInGroup = "shortcuts.optShiftClickOpensInGroup",
    AdvancedShowFullUrl = "advanced.showFullUrl",
    AdvancedChromeSettings = "advanced.chromeSettings",
    AdvancedMemorySaver = "advanced.memorySaver",
    AdvancedKeepActiveSites = "advanced.keepActiveSites",
    AdvancedBatterySaver = "advanced.batterySaver",
    AdvancedPageEngine = "advanced.pageEngine",
    AdvancedWebsiteEngines = "advanced.websiteEngines",
    AdvancedOfferWebKitForProtectedVideo = "advanced.offerWebKitForProtectedVideo",
    AdvancedEngineSwitchKeepsPage = "advanced.engineSwitchKeepsPage",
    AdvancedEngineSwitchAsksAboutUnsavedWork = "advanced.engineSwitchAsksAboutUnsavedWork",
    AdvancedEngineSwitchCarriesSiteData = "advanced.engineSwitchCarriesSiteData",
    AdvancedWebKitFraudWarnings = "advanced.webKitFraudWarnings",
    AdvancedEnginesDiffer = "advanced.enginesDiffer",
    AdvancedProgramControl = "advanced.programControl",
    AdvancedPrograms = "advanced.programs",
    AdvancedArdiaCommand = "advanced.ardiaCommand",
    AdvancedCompactCliPill = "advanced.compactCliPill",
    AdvancedAutomationRules = "advanced.automationRules",
}

/// The panes of the Settings window, in sidebar order (`SETTINGS_PANES`,
/// state/settings/settingsWindows.ts:12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingsPane {
    General,
    Profiles,
    Tabs,
    Appearance,
    Automations,
    Plugins,
    Shortcuts,
    Advanced,
}

/// A key of `paneTints` other than `ink` (`PaneTint`, settingsIndex.ts:16). The settings-form
/// tokens own the colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaneTint {
    Gray,
    Blue,
    Orange,
    Indigo,
    Purple,
    Teal,
    Pink,
}

impl PaneTint {
    /// The key of `paneTints` (components/settings/tokens.ts:89-98).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Blue => "blue",
            Self::Orange => "orange",
            Self::Indigo => "indigo",
            Self::Purple => "purple",
            Self::Teal => "teal",
            Self::Pink => "pink",
        }
    }
}

/// The title, SF symbol and tint of one pane (`PANE_LOOKS`, settingsIndex.ts:18-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneLook {
    pub id: SettingsPane,
    pub title: &'static str,
    pub icon: &'static str,
    pub tint: PaneTint,
}

/// Every pane in sidebar order (`PANES`, settingsIndex.ts:29).
pub static PANES: [PaneLook; 8] = [
    PaneLook {
        id: SettingsPane::General,
        title: "General",
        icon: "gearshape.fill",
        tint: PaneTint::Gray,
    },
    PaneLook {
        id: SettingsPane::Profiles,
        title: "Profiles",
        icon: "person.2.fill",
        tint: PaneTint::Blue,
    },
    PaneLook {
        id: SettingsPane::Tabs,
        title: "Tabs",
        icon: "square.on.square.fill",
        tint: PaneTint::Orange,
    },
    PaneLook {
        id: SettingsPane::Appearance,
        title: "Appearance",
        icon: "circle.lefthalf.filled",
        tint: PaneTint::Indigo,
    },
    PaneLook {
        id: SettingsPane::Automations,
        title: "Automations",
        icon: "wand.and.rays",
        tint: PaneTint::Purple,
    },
    PaneLook {
        id: SettingsPane::Plugins,
        title: "Plugins",
        icon: "puzzlepiece.fill",
        tint: PaneTint::Teal,
    },
    PaneLook {
        id: SettingsPane::Shortcuts,
        title: "Shortcuts",
        icon: "keyboard.fill",
        tint: PaneTint::Pink,
    },
    PaneLook {
        id: SettingsPane::Advanced,
        title: "Advanced",
        icon: ADVANCED_PANE_SYMBOL,
        tint: PaneTint::Gray,
    },
];

/// `paneTitle` (settingsIndex.ts:39).
pub fn pane_title(pane: SettingsPane) -> &'static str {
    PANES[pane as usize].title
}

/// One row of the index with its id, pane, pane title and section (`SettingEntry`,
/// settingsIndex.ts:37).
#[derive(Clone)]
pub struct SettingEntry {
    pub id: SettingId,
    pub pane: SettingsPane,
    pub pane_title: &'static str,
    pub section: &'static str,
    pub title: String,
    pub description: Option<String>,
    pub explained: bool,
    pub keywords: Vec<String>,
    pub needs: Option<String>,
    pub shown: Option<Shown>,
}

impl fmt::Debug for SettingEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingEntry")
            .field("id", &self.id)
            .field("pane", &self.pane)
            .field("section", &self.section)
            .field("title", &self.title)
            .field("description", &self.description)
            .field("explained", &self.explained)
            .field("keywords", &self.keywords)
            .field("needs", &self.needs)
            .field("shown", &self.shown.is_some())
            .finish()
    }
}

impl SettingEntry {
    fn new(look: &PaneLook, section: &'static str, row: SettingRow) -> Self {
        Self {
            id: row.id,
            pane: look.id,
            pane_title: look.title,
            section,
            title: row.title,
            description: row.description,
            explained: row.explained,
            keywords: row.keywords,
            needs: row.needs,
            shown: row.shown,
        }
    }

    /// False when the row's `shown` rule hides it in these settings and env. A row without a rule
    /// is always shown.
    pub fn is_shown(&self, settings: &Settings, env: &SettingsEnv) -> bool {
        self.shown.as_ref().is_none_or(|shown| shown(settings, env))
    }

    /// This entry with other keywords.
    fn with_keywords(&self, keywords: Vec<String>) -> Self {
        Self {
            id: self.id,
            pane: self.pane,
            pane_title: self.pane_title,
            section: self.section,
            title: self.title.clone(),
            description: self.description.clone(),
            explained: self.explained,
            keywords,
            needs: self.needs.clone(),
            shown: self.shown.clone(),
        }
    }
}

/// The sections of each pane, in the order of `PANES`.
fn tables(platform: &Platform, catalogue: &[OfficialPlugin]) -> [Vec<SettingSection>; 8] {
    [
        general_rows(platform),
        profile_rows(platform),
        tab_rows(platform),
        appearance_rows(platform),
        automation_rows(platform),
        plugin_rows(catalogue),
        shortcut_rows(platform),
        advanced_rows(platform),
    ]
}

/// `SETTINGS` (settingsIndex.ts:41-51) for one platform and plugin catalogue: pane order, then
/// section order, then row order.
fn build(platform: &Platform, catalogue: &[OfficialPlugin]) -> Vec<Arc<SettingEntry>> {
    let mut entries = Vec::new();
    for (look, sections) in PANES.iter().zip(tables(platform, catalogue)) {
        for section in sections {
            for row in section.rows {
                entries.push(Arc::new(SettingEntry::new(look, section.section, row)));
            }
        }
    }
    entries
}

/// Every entry in pane order, then section order, then row order (`SETTINGS`,
/// settingsIndex.ts:41-51).
///
/// Built with the placeholder platform and the placeholder plugin catalogue until the stores
/// replace them.
pub static SETTINGS: LazyLock<Vec<Arc<SettingEntry>>> =
    LazyLock::new(|| build(&placeholder_platform(), placeholder_official_catalogue()));

/// Each id string, by id.
static BY_KEY: LazyLock<HashMap<&'static str, SettingId>> =
    LazyLock::new(|| SettingId::ALL.iter().map(|id| (id.as_str(), *id)).collect());

/// Each entry of [`SETTINGS`], by id.
static BY_ID: LazyLock<HashMap<SettingId, &'static SettingEntry>> =
    LazyLock::new(|| by_id(&SETTINGS));

fn by_id(entries: &[Arc<SettingEntry>]) -> HashMap<SettingId, &SettingEntry> {
    entries
        .iter()
        .map(|entry| (entry.id, entry.as_ref()))
        .collect()
}

/// `resolveSettingId` (settingsIndex.ts:55): the id that an alias or an id string names, or `None`
/// when no row has it.
pub fn resolve_setting_id(id: &str) -> Option<SettingId> {
    SETTING_ALIASES
        .get(id)
        .copied()
        .or_else(|| BY_KEY.get(id).copied())
}

/// `findSetting` (settingsIndex.ts:57): the entry that an id or an alias names, or `None` when no
/// row has it.
pub fn find_setting(id: &str) -> Option<&'static SettingEntry> {
    BY_ID.get(&resolve_setting_id(id)?).copied()
}

/// `setting` (settingsIndex.ts:59-63): the entry of a setting id.
///
/// # Panics
///
/// Panics with `no setting <id>` when the index has no row for the id.
pub fn setting(id: SettingId) -> &'static SettingEntry {
    checked(BY_ID.get(&id).copied(), id)
}

fn checked(entry: Option<&SettingEntry>, id: SettingId) -> &SettingEntry {
    entry.unwrap_or_else(|| panic!("no setting {id}"))
}

/// `unshownSettings` (settingsIndex.ts:78-81): the ids whose `shown` rule is false in these
/// settings and env.
pub fn unshown_settings(settings: &Settings, env: &SettingsEnv) -> BTreeSet<SettingId> {
    unshown_in(&SETTINGS, settings, env).into_iter().collect()
}

fn unshown_in(
    entries: &[Arc<SettingEntry>],
    settings: &Settings,
    env: &SettingsEnv,
) -> Vec<SettingId> {
    entries
        .iter()
        .filter(|entry| !entry.is_shown(settings, env))
        .map(|entry| entry.id)
        .collect()
}

/// `sectionEntries` (settingsIndex.ts:83): the entries of one section of a pane, in row order.
pub fn section_entries(
    pane: SettingsPane,
    section: &str,
) -> impl Iterator<Item = &'static SettingEntry> {
    SETTINGS
        .iter()
        .filter(move |entry| entry.pane == pane && entry.section == section)
        .map(Arc::as_ref)
}

/// A search matcher (searchMatch.ts). The Settings window supplies it, so that this module does not
/// read the window.
pub trait Matcher: 'static {
    /// The prepared form of one entry.
    type Prepared: Send + Sync + 'static;

    /// `prepare` for one entry.
    fn prepare(entry: &Arc<SettingEntry>) -> Self::Prepared;
}

/// Extra keywords per setting id.
pub type Keywords = BTreeMap<SettingId, Vec<String>>;

/// The prepared search index over [`SETTINGS`] (`SETTINGS_INDEX`, settingsIndex.ts:65), with the
/// last keyword merge kept by its key. Declare it as a static next to the matcher:
/// `SettingsIndex::new()` is a `const fn`.
pub struct SettingsIndex<M: Matcher> {
    base: LazyLock<Items<M>, fn() -> Items<M>>,
    merged: Mutex<Option<(Keywords, Items<M>)>>,
}

/// The prepared items of a whole index.
type Items<M> = Arc<[Arc<<M as Matcher>::Prepared>]>;

impl<M: Matcher> Default for SettingsIndex<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: Matcher> SettingsIndex<M> {
    pub const fn new() -> Self {
        Self {
            base: LazyLock::new(|| {
                SETTINGS
                    .iter()
                    .map(|entry| Arc::new(M::prepare(entry)))
                    .collect()
            }),
            merged: Mutex::new(None),
        }
    }

    /// The index over [`SETTINGS`], one prepared item per entry.
    pub fn get(&self) -> &[Arc<M::Prepared>] {
        &self.base
    }

    /// `settingsIndexWith` (settingsIndex.ts:69-76): the index with the extra keywords of each
    /// listed id added to its entry. Only those entries are prepared again; the other items stay
    /// shared with the base index.
    pub fn with_keywords(&self, keywords: &Keywords) -> Items<M> {
        let mut merged = self.merged.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((cached, index)) = merged.as_ref()
            && cached == keywords
        {
            return Arc::clone(index);
        }
        let index: Items<M> = self
            .base
            .iter()
            .zip(SETTINGS.iter())
            .map(|(item, entry)| match keywords.get(&entry.id) {
                None => Arc::clone(item),
                Some(extra) => Arc::new(M::prepare(&Arc::new(
                    entry.with_keywords(union(&entry.keywords, extra)),
                ))),
            })
            .collect();
        *merged = Some((keywords.clone(), Arc::clone(&index)));
        index
    }
}

/// The keywords of a row with more keywords after them, each keyword once (`[...new Set(...)]`,
/// settingsIndex.ts:73).
fn union(keywords: &[String], extra: &[String]) -> Vec<String> {
    let mut all = Vec::with_capacity(keywords.len() + extra.len());
    for keyword in keywords.iter().chain(extra) {
        if !all.contains(keyword) {
            all.push(keyword.clone());
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use ria_state::kernel::Number;
    use ria_state::settings::{
        Settings, SettingsAddressBar, SettingsEngineMode, SettingsInterfaceStyle,
        SettingsNewTabOpens,
    };
    use ria_state::shared::platform_features::PlatformFeatures;
    use ria_state::shared::platform_terms::{PLATFORM_TERMS, PlatformTerms};

    use super::placeholder::placeholder_env;
    use super::plugin_rows::official_plugin_anchor;
    use super::*;

    /// The ids that the index for this platform hides.
    fn hidden_for(
        platform: Platform,
        settings: &Settings,
        env: &SettingsEnv,
    ) -> BTreeSet<SettingId> {
        unshown_in(
            &build(&platform, placeholder_official_catalogue()),
            settings,
            env,
        )
        .into_iter()
        .collect()
    }

    /// The placeholder platform with other platform features.
    fn platform_with(change: impl FnOnce(&mut PlatformFeatures)) -> Platform {
        let mut platform = placeholder_platform();
        change(&mut platform.features);
        platform
    }

    fn ids(ids: &[SettingId]) -> BTreeSet<SettingId> {
        ids.iter().copied().collect()
    }

    /// The ids that the second set hides and the first set shows.
    fn newly_hidden(
        shown: &BTreeSet<SettingId>,
        hidden: &BTreeSet<SettingId>,
    ) -> BTreeSet<SettingId> {
        hidden.difference(shown).copied().collect()
    }

    #[test]
    fn every_setting_id_names_one_row_in_pane_order() {
        let listed: Vec<SettingId> = SETTINGS.iter().map(|entry| entry.id).collect();
        // `SettingId::ALL` holds each variant once, so equal length and order mean one row for each
        // id.
        assert_eq!(listed, SettingId::ALL);
        assert_eq!(
            BY_KEY.len(),
            SettingId::ALL.len(),
            "two ids have the same string"
        );
        for (look, group) in PANES.iter().zip(SETTINGS.chunk_by(|a, b| a.pane == b.pane)) {
            for entry in group {
                assert_eq!(entry.pane, look.id);
                assert_eq!(entry.pane_title, look.title);
                assert_eq!(
                    find_setting(entry.id.as_str()).map(|found| found.id),
                    Some(entry.id)
                );
            }
        }
    }

    #[test]
    fn every_pane_has_sections_and_every_section_has_rows() {
        let tables = tables(&placeholder_platform(), placeholder_official_catalogue());
        for (look, sections) in PANES.iter().zip(tables) {
            assert!(!sections.is_empty(), "{} has no section", look.title);
            let mut titles = BTreeSet::new();
            for section in sections {
                assert!(
                    !section.rows.is_empty(),
                    "{} > {} has no row",
                    look.title,
                    section.section
                );
                assert!(
                    titles.insert(section.section),
                    "{} > {} is listed twice",
                    look.title,
                    section.section
                );
            }
        }
    }

    #[test]
    fn panes_follow_the_pane_order() {
        for (index, look) in PANES.iter().enumerate() {
            assert_eq!(look.id as usize, index);
        }
        assert_eq!(pane_title(SettingsPane::Advanced), "Advanced");
    }

    #[test]
    fn aliases_resolve_to_rows() {
        assert_eq!(
            SETTING_ALIASES.get("plugins.commandLine"),
            Some(&SettingId::PluginsCli)
        );
        assert_eq!(official_plugin_anchor("cli"), "plugins.cli");
        assert_eq!(setting(SettingId::PluginsCli).title, "Command Line");
        for (alias, id) in SETTING_ALIASES.iter() {
            assert_eq!(resolve_setting_id(alias), Some(*id));
            assert_eq!(find_setting(alias).map(|entry| entry.id), Some(*id));
        }
    }

    #[test]
    fn unknown_ids_resolve_to_nothing() {
        for id in [
            "general.nope",
            "general",
            "plugins.commandline",
            "General.defaultBrowser",
            "",
        ] {
            assert_eq!(resolve_setting_id(id), None, "{id}");
            assert!(find_setting(id).is_none(), "{id}");
        }
    }

    #[test]
    #[should_panic(expected = "no setting plugins.cli")]
    fn setting_panics_when_the_index_has_no_row_for_the_id() {
        // A catalogue without the Command Line plugin leaves `plugins.cli` without a row.
        let entries = build(&placeholder_platform(), &[]);
        checked(
            by_id(&entries).get(&SettingId::PluginsCli).copied(),
            SettingId::PluginsCli,
        );
    }

    #[test]
    fn unshown_hides_the_downloads_folder_and_the_sync_rows() {
        let platform = placeholder_platform();
        let settings = Settings::default();
        let sync_off = placeholder_env();
        let sync_on = SettingsEnv {
            sync_on: true,
            ..placeholder_env()
        };
        let sync_rows = [
            SettingId::GeneralSyncFolder,
            SettingId::GeneralWhatSyncs,
            SettingId::GeneralSyncDevices,
            SettingId::ProfilesSyncThisProfile,
        ];

        // Sync off: the three sync rows and the per-profile sync row are hidden, each with its
        // needs text.
        let hidden = unshown_settings(&settings, &sync_off);
        assert_eq!(
            newly_hidden(&hidden_for(platform, &settings, &sync_on), &hidden),
            ids(&sync_rows)
        );
        for id in &sync_rows {
            assert_eq!(
                setting(*id).needs.as_deref(),
                Some("Turn on Sync to use this")
            );
        }

        // Separate download folders on: the general downloads folder is hidden, with its needs
        // text.
        let separate = Settings {
            separate_download_folders: true,
            ..settings.clone()
        };
        let shown = hidden_for(platform, &settings, &sync_on);
        let hidden = hidden_for(platform, &separate, &sync_on);
        assert!(
            !unshown_settings(&settings, &sync_on).contains(&SettingId::GeneralDownloadsFolder)
        );
        assert!(unshown_settings(&separate, &sync_on).contains(&SettingId::GeneralDownloadsFolder));
        assert_eq!(
            newly_hidden(&shown, &hidden),
            ids(&[SettingId::GeneralDownloadsFolder])
        );
        assert_eq!(
            newly_hidden(&hidden, &shown),
            ids(&[SettingId::ProfilesProfileDownloadsFolder])
        );
        assert_eq!(
            setting(SettingId::GeneralDownloadsFolder).needs.as_deref(),
            Some("Turn off Separate folder for each profile to set one folder here")
        );
    }

    #[test]
    fn show_rules_follow_platform_settings_and_env() {
        let settings = Settings::default();
        let env = placeholder_env();
        let platform = placeholder_platform();
        let base = hidden_for(platform, &settings, &env);
        let without =
            |change: fn(&mut PlatformFeatures)| hidden_for(platform_with(change), &settings, &env);
        let with_settings = |changed: Settings| hidden_for(platform, &changed, &env);
        let with_env = |changed: SettingsEnv| hidden_for(platform, &settings, &changed);

        // engineMode only when the platform has WebKit (generalRows.ts:45).
        assert!(!base.contains(&SettingId::GeneralEngineMode));
        assert!(without(|f| f.web_kit = false).contains(&SettingId::GeneralEngineMode));

        // The blocker rows only when the platform offers the content blocker
        // (generalRows.ts:75-92).
        let blockers = [
            SettingId::GeneralBlockAds,
            SettingId::GeneralBlockTrackers,
            SettingId::GeneralBlockCookieBanners,
            SettingId::GeneralFilterLists,
        ];
        assert_eq!(
            newly_hidden(&base, &without(|f| f.content_blocker = false)),
            ids(&blockers)
        );

        // exportBookmarks only when the platform exports bookmarks and passwords
        // (profileRows.ts:172).
        assert_eq!(
            newly_hidden(
                &base,
                &without(|f| f.exports_bookmarks_and_passwords = false)
            ),
            ids(&[SettingId::ProfilesExportBookmarks])
        );

        // Three engine rows need Engine set to Automatic. Two need WebKit in use: each engine but
        // Chromium.
        let engine = |mode| {
            with_settings(Settings {
                engine_mode: mode,
                ..settings.clone()
            })
        };
        let automatic_rows = [
            SettingId::AdvancedPageEngine,
            SettingId::AdvancedWebsiteEngines,
            SettingId::AdvancedOfferWebKitForProtectedVideo,
        ];
        let in_use_rows = [
            SettingId::AdvancedWebKitFraudWarnings,
            SettingId::AdvancedEnginesDiffer,
        ];
        let all_engine_rows: Vec<SettingId> =
            automatic_rows.iter().chain(&in_use_rows).copied().collect();
        assert_eq!(
            newly_hidden(
                &engine(SettingsEngineMode::Automatic),
                &engine(SettingsEngineMode::Chromium)
            ),
            ids(&all_engine_rows)
        );
        assert_eq!(
            newly_hidden(
                &engine(SettingsEngineMode::Automatic),
                &engine(SettingsEngineMode::Webkit)
            ),
            ids(&automatic_rows)
        );

        // The calendar rows need calendar access; the access row needs the platform calendar
        // (automationRows.ts).
        let calendar_rows = [
            SettingId::AutomationsMeetingAlert,
            SettingId::AutomationsMeetingAlertCondition,
            SettingId::AutomationsCalendarPreview,
            SettingId::AutomationsCountdown,
            SettingId::AutomationsGroupMeetingTabs,
        ];
        let granted = SettingsEnv {
            calendar_access: true,
            ..env.clone()
        };
        assert_eq!(
            newly_hidden(&hidden_for(platform, &settings, &granted), &base),
            ids(&calendar_rows)
        );
        assert_eq!(
            newly_hidden(&base, &without(|f| f.calendar = false)),
            ids(&[SettingId::AutomationsCalendarAccess])
        );

        // The plugin rows only when the env offers the plugin (pluginRows.ts:28-32).
        let offering = |names: &[&str]| {
            with_env(SettingsEnv {
                official_plugins: names.iter().map(|name| name.to_string()).collect(),
                ..env.clone()
            })
        };
        assert_eq!(
            newly_hidden(&base, &offering(&[])),
            ids(&[
                SettingId::PluginsOfficial,
                SettingId::PluginsCli,
                SettingId::PluginsAi
            ])
        );
        assert_eq!(
            newly_hidden(&base, &offering(&["cli"])),
            ids(&[SettingId::PluginsAi])
        );
        assert_eq!(
            newly_hidden(&base, &offering(&["ai"])),
            ids(&[SettingId::PluginsCli])
        );

        // windowButtons only when more than one window-button style exists; the Mac has one
        // (appearanceRows.ts).
        assert!(base.contains(&SettingId::AppearanceWindowButtons));
        let choosable = Platform {
            window_buttons_choosable: true,
            ..platform
        };
        assert!(
            !hidden_for(choosable, &settings, &env).contains(&SettingId::AppearanceWindowButtons)
        );

        // The sidebar rows only with tabs in the sidebar (tabRows.ts, appearanceRows.ts).
        let top = SettingsEnv {
            top: true,
            ..env.clone()
        };
        let sidebar_rows = [
            SettingId::AppearanceAddressBar,
            SettingId::AppearanceSidebarTextContrast,
            SettingId::AppearanceSidebarTextSize,
            SettingId::TabsBalancedTopApps,
            SettingId::TabsSidebarSide,
            SettingId::TabsTidyTabs,
        ];
        assert_eq!(
            newly_hidden(&base, &with_env(top.clone())),
            ids(&sidebar_rows)
        );
        // compactToolbar needs the address bar in the toolbar, unless the tabs are on top.
        let sidebar_address = Settings {
            address_bar: SettingsAddressBar::Sidebar,
            ..settings.clone()
        };
        assert!(
            with_settings(sidebar_address.clone()).contains(&SettingId::AppearanceCompactToolbar)
        );
        assert!(
            !hidden_for(platform, &sidebar_address, &top)
                .contains(&SettingId::AppearanceCompactToolbar)
        );

        // The style row needs liquid glass; the glass tint also needs the Glass style
        // (appearanceRows.ts).
        let no_glass = SettingsEnv {
            glass: false,
            ..env.clone()
        };
        assert_eq!(
            newly_hidden(&base, &with_env(no_glass)),
            ids(&[
                SettingId::AppearanceInterfaceStyle,
                SettingId::AppearanceGlassTint
            ])
        );
        let classic = Settings {
            interface_style: SettingsInterfaceStyle::Classic,
            ..settings.clone()
        };
        assert_eq!(
            newly_hidden(&base, &with_settings(classic)),
            ids(&[SettingId::AppearanceGlassTint])
        );

        // newTabUrl shows only when a new tab opens the New Tab page; minimalism mode opens the
        // command bar (tabRows.ts).
        let command_bar = Settings {
            new_tab_opens: SettingsNewTabOpens::CommandBar,
            ..settings.clone()
        };
        let minimal = Settings {
            minimalism_mode: true,
            ..settings.clone()
        };
        for changed in [command_bar, minimal] {
            assert!(with_settings(changed).contains(&SettingId::TabsNewTabUrl));
        }
        assert_eq!(
            setting(SettingId::TabsNewTabUrl).needs.as_deref(),
            Some("Set New tab opens to New Tab page")
        );
    }

    #[test]
    fn platform_text_comes_from_the_platform_terms_and_features() {
        let platform = Platform {
            features: PlatformFeatures {
                menu_bar: false,
                hidden_browser_sources: &["safari"],
                ..placeholder_platform().features
            },
            terms: PlatformTerms {
                synced_computer: "PC",
                cloud_drive: "OneDrive",
                device_unlock: "Windows Hello",
                switch_tabs_key: "Ctrl+Tab",
                ..PLATFORM_TERMS
            },
            ..placeholder_platform()
        };
        let built = build(&platform, placeholder_official_catalogue());
        let entries = by_id(&built);
        let entry = |id| entries[&id];
        assert_eq!(
            entry(SettingId::GeneralWindowsAndTabs)
                .description
                .as_deref(),
            Some("What you see the next time you open it. ⇧⌘T reopens closed windows too.")
        );
        assert_eq!(
            entry(SettingId::GeneralSync).description.as_deref(),
            Some("Keep your profiles, tabs and settings the same on every PC.")
        );
        assert!(
            entry(SettingId::GeneralSync)
                .keywords
                .contains(&"onedrive".to_owned())
        );
        assert_eq!(
            entry(SettingId::GeneralImportBrowser)
                .description
                .as_deref(),
            Some("From Chrome, Arc, Edge, Firefox and more.")
        );
        assert_eq!(
            entry(SettingId::ProfilesCards).description.as_deref(),
            Some("Showing or filling a card asks for Windows Hello.")
        );
        assert_eq!(
            entry(SettingId::AppearanceCtrlTab).title,
            "What Ctrl+Tab does"
        );
    }

    #[test]
    fn every_show_rule_hides_its_row() {
        let settings = Settings::default();
        let env = placeholder_env();
        let platform = placeholder_platform();
        let mut hidden_somewhere = hidden_for(platform, &settings, &env);

        let features_off: [fn(&mut PlatformFeatures); 17] = [
            |f| f.web_kit = false,
            |f| f.content_blocker = false,
            |f| f.exports_bookmarks_and_passwords = false,
            |f| f.app_icon = false,
            |f| f.preload_pages = false,
            |f| f.system_password_managers = false,
            |f| f.plugins = false,
            |f| f.password_autofill_switch = false,
            |f| f.haptics = false,
            |f| f.trackpad_gestures = false,
            |f| f.video_upscaling = false,
            |f| f.keeps_new_tab_links_in_little_ardia = false,
            |f| f.little_ardia_shortcut_from_any_app = false,
            |f| f.interface_size = false,
            |f| f.ardia_command = false,
            |f| f.calendar = false,
            |f| f.split_view = false,
        ];
        for change in features_off {
            hidden_somewhere.extend(hidden_for(platform_with(change), &settings, &env));
        }
        let fixed_scale = Platform {
            interface_scale_adjustable: false,
            ..platform
        };
        hidden_somewhere.extend(hidden_for(fixed_scale, &settings, &env));

        let settings_changes = [
            Settings {
                separate_download_folders: true,
                ..settings.clone()
            },
            Settings {
                engine_mode: SettingsEngineMode::Chromium,
                ..settings.clone()
            },
            Settings {
                memory_saver: false,
                ..settings.clone()
            },
            Settings {
                interface_style: SettingsInterfaceStyle::Classic,
                ..settings.clone()
            },
            Settings {
                element_outlines: false,
                ..settings.clone()
            },
            Settings {
                address_bar: SettingsAddressBar::Sidebar,
                ..settings.clone()
            },
            Settings {
                borderless_mode: true,
                ..settings.clone()
            },
            Settings {
                clean_up_inactive_tabs_after_minutes: Some(Number(30.0)),
                ..settings.clone()
            },
            Settings {
                new_tab_opens: SettingsNewTabOpens::CommandBar,
                ..settings.clone()
            },
        ];
        for changed in &settings_changes {
            hidden_somewhere.extend(hidden_for(platform, changed, &env));
        }

        let env_changes = [
            SettingsEnv {
                top: true,
                ..env.clone()
            },
            SettingsEnv {
                glass: false,
                ..env.clone()
            },
            SettingsEnv {
                sync_on: true,
                ..env.clone()
            },
            SettingsEnv {
                calendar_access: true,
                ..env.clone()
            },
            SettingsEnv {
                official_plugins: Vec::new(),
                ..env.clone()
            },
            SettingsEnv {
                official_plugins: vec!["cli".to_owned()],
                ..env.clone()
            },
            SettingsEnv {
                official_plugins: vec!["ai".to_owned()],
                ..env.clone()
            },
        ];
        for changed in &env_changes {
            hidden_somewhere.extend(hidden_for(platform, &settings, changed));
        }

        for entry in SETTINGS.iter().filter(|entry| entry.shown.is_some()) {
            assert!(
                hidden_somewhere.contains(&entry.id),
                "{} is shown in every tested state",
                entry.id
            );
        }
    }

    #[test]
    fn section_entries_lists_the_rows_of_one_section_in_order() {
        let switching: Vec<SettingId> =
            section_entries(SettingsPane::Advanced, "Switching engines")
                .map(|entry| entry.id)
                .collect();
        assert_eq!(
            switching,
            [
                SettingId::AdvancedEngineSwitchKeepsPage,
                SettingId::AdvancedEngineSwitchAsksAboutUnsavedWork,
                SettingId::AdvancedEngineSwitchCarriesSiteData,
            ]
        );
        assert_eq!(
            section_entries(SettingsPane::General, "Switching engines").count(),
            0
        );
        assert_eq!(
            section_entries(SettingsPane::Advanced, "Browsing").count(),
            2
        );
    }

    /// A matcher that keeps only the keywords of each entry.
    struct KeywordMatcher;

    impl Matcher for KeywordMatcher {
        type Prepared = Vec<String>;

        fn prepare(entry: &Arc<SettingEntry>) -> Self::Prepared {
            entry.keywords.clone()
        }
    }

    #[test]
    fn settings_index_merges_keywords_and_keeps_the_last_merge_by_key() {
        static INDEX: SettingsIndex<KeywordMatcher> = SettingsIndex::new();
        let id = SettingId::GeneralEngineMode;
        let at = SETTINGS.iter().position(|entry| entry.id == id).unwrap();
        let keywords = BTreeMap::from([(id, vec!["engine mode".to_owned(), "motor".to_owned()])]);
        let merged = INDEX.with_keywords(&keywords);

        // The row's own keyword "engine mode" is not in the index twice, and "motor" follows the
        // row's keywords.
        assert_eq!(merged[at].len(), INDEX.get()[at].len() + 1);
        assert_eq!(merged[at][..INDEX.get()[at].len()], INDEX.get()[at][..]);
        assert_eq!(merged[at].last().map(String::as_str), Some("motor"));
        assert!(!INDEX.get()[at].contains(&"motor".to_owned()));
        // An entry without extra keywords keeps its prepared item.
        assert!(Arc::ptr_eq(&merged[at + 1], &INDEX.get()[at + 1]));

        // The same keywords give the kept merge; other keywords build a new one.
        assert!(Arc::ptr_eq(&merged, &INDEX.with_keywords(&keywords)));
        let other = BTreeMap::from([(id, vec!["motor".to_owned()])]);
        assert!(!Arc::ptr_eq(&merged, &INDEX.with_keywords(&other)));
    }
}
