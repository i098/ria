// Ria original, no Ardia source.

//! The sibling helpers that the `tabs` folder calls and that their own slices have not ported yet.
//!
//! Each function names its Ardia source. A sibling slice replaces the body of its function and deletes it from here;
//! until then a sequence that reaches one stops at its `todo!` and is listed in `rust/replay/tabs/PENDING.md`.
//! This file holds no logic of its own.

#![allow(unused_variables)]

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::browser::{BrowserState, BrowserWindow, ClosedTab, Navigation, Tab, TabGroup};
use crate::kernel::Effects;
use crate::settings::Settings;

// shortcut: stub for groups::leaveGroups (Ardia groups/groups.ts), replace with the real call when slice 2.23 merges
pub fn leave_groups(
    groups: &HashMap<String, TabGroup>,
    gone: &HashSet<String>,
) -> HashMap<String, TabGroup> {
    todo!("slice 2.23: leaveGroups")
}

// shortcut: stub for groups::withShownTab (Ardia groups/shownTabs.ts), replace with the real call when slice 2.23 merges
pub fn with_shown_tab(groups: &HashMap<String, TabGroup>, id: &str) -> HashMap<String, TabGroup> {
    todo!("slice 2.23: withShownTab")
}

// shortcut: stub for groups::orderSections (Ardia groups/groups.ts:54), replace with the real call when slice 2.23 merges
pub fn order_sections(
    ids: Vec<String>,
    tabs: &HashMap<String, Tab>,
    groups: &HashMap<String, TabGroup>,
) -> Vec<String> {
    todo!("slice 2.23: orderSections")
}

// shortcut: stub for groups::syncGroupOrder (Ardia groups/groups.ts), replace with the real call when slice 2.23 merges
pub fn sync_group_order(
    groups: &HashMap<String, TabGroup>,
    window: &BrowserWindow,
) -> HashMap<String, TabGroup> {
    todo!("slice 2.23: syncGroupOrder")
}

// shortcut: stub for pins::groupOf (Ardia pins/tabGrouping.ts), replace with the real call when slice 2.13 merges
pub fn group_of(s: &BrowserState, id: &str) -> Option<TabGroup> {
    todo!("slice 2.13: groupOf")
}

// shortcut: stub for pins::pinnedChildGroup (Ardia pins/tabGrouping.ts), replace with the real call when slice 2.13 merges
pub fn pinned_child_group(s: &BrowserState, opener_id: &str, profile_id: &str) -> Option<TabGroup> {
    todo!("slice 2.13: pinnedChildGroup")
}

// shortcut: stub for pins::groupWithOpener (Ardia pins/tabGrouping.ts), replace with the real call when slice 2.13 merges
pub fn group_with_opener(
    s: BrowserState,
    id: &str,
    opener_id: &str,
    background: bool,
) -> BrowserState {
    todo!("slice 2.13: groupWithOpener")
}

// shortcut: stub for pins::onUrlChange (Ardia pins/organize.ts), replace with the real call when slice 2.13 merges
/// `{ ...tab, ...onUrlChange(s, tab, url) }`: the tab with the fields that a new URL changes.
pub fn on_url_change(s: &BrowserState, tab: &Tab, url: &str) -> Tab {
    todo!("slice 2.13: onUrlChange")
}

// shortcut: stub for pins::pruneSelection (Ardia pins/organize.ts), replace with the real call when slice 2.13 merges
pub fn prune_selection(
    selection: &HashMap<String, Vec<String>>,
    gone: &HashSet<String>,
) -> HashMap<String, Vec<String>> {
    todo!("slice 2.13: pruneSelection")
}

// shortcut: stub for pins::isClosedPin (Ardia pins/tabCleanup.ts), replace with the real call when slice 2.13 merges
pub fn is_closed_pin(s: &BrowserState, id: &str) -> bool {
    todo!("slice 2.13: isClosedPin")
}

// shortcut: stub for pins::holderOf (Ardia pins/pinShare.ts), replace with the real call when slice 2.13 merges
pub fn holder_of(s: &BrowserState, id: &str) -> Option<Tab> {
    todo!("slice 2.13: holderOf")
}

// shortcut: stub for pins::withSharedFamily (Ardia pins/pinShare.ts), replace with the real call when slice 2.13 merges
pub fn with_shared_family(s: &BrowserState, ids: Vec<String>) -> Vec<String> {
    todo!("slice 2.13: withSharedFamily")
}

// shortcut: stub for pins::swapPinPage (Ardia pins/pinShare.ts), replace with the real call when slice 2.13 merges
/// `{ state, holderId }`, or `None` when no holder shares the page.
pub fn swap_pin_page(s: &BrowserState, id: &str) -> Option<(BrowserState, String)> {
    todo!("slice 2.13: swapPinPage")
}

// shortcut: stub for pins::handOffPinPage (Ardia pins/pinHandoff.ts), replace with the real call when slice 2.13 merges
/// Runs the hand-off of the page of pin `id`; `then` is the `handOffPin` that Ardia calls when it ends.
pub fn hand_off_pin_page(s: &mut BrowserState, id: &str, then: fn(&mut BrowserState, &str)) {
    todo!("slice 2.13: handOffPinPage")
}

// shortcut: stub for pins::pinTabs (Ardia pins/pins.ts), replace with the real call when slice 2.13 merges
pub fn pin_tabs(s: &mut BrowserState, ids: &[String], pinned: bool) {
    todo!("slice 2.13: pinTabs")
}

// shortcut: stub for pins::closedTabEntry (Ardia pins/closedTabs.ts), replace with the real call when slice 2.13 merges
/// `no_group` is the `null` group argument of `unloadPinnedTabs`.
pub fn closed_tab_entry(
    s: &BrowserState,
    t: &Tab,
    window_id: &str,
    index: usize,
    now: f64,
    no_group: bool,
) -> ClosedTab {
    todo!("slice 2.13: closedTabEntry")
}

/// `MAX_CLOSED_TABS` (`pins/closedTabs.ts:10`).
pub const MAX_CLOSED_TABS: usize = 50;

// shortcut: stub for pins::pinHome (Ardia pins/pinHomes.ts), replace with the real call when slice 2.13 merges
pub fn pin_home(pinned_url: Option<&str>, url: &str, pinned: bool) -> Option<String> {
    todo!("slice 2.13: pinHome")
}

// shortcut: stub for peek::isPeekTab (Ardia peek/peek.ts), replace with the real call when slice 2.19 merges
pub fn is_peek_tab(s: &BrowserState, id: &str) -> bool {
    todo!("slice 2.19: isPeekTab")
}

// shortcut: stub for peek::peekSourceOf (Ardia peek/peek.ts), replace with the real call when slice 2.19 merges
pub fn peek_source_of(s: &BrowserState, id: &str) -> Option<String> {
    todo!("slice 2.19: peekSourceOf")
}

// shortcut: stub for peek::withoutPeek (Ardia peek/peek.ts), replace with the real call when slice 2.19 merges
pub fn without_peek(s: BrowserState, source: &str) -> BrowserState {
    todo!("slice 2.19: withoutPeek")
}

// shortcut: stub for omnibox::isEmptyCardTab (Ardia omnibox/newTabBarPolicy.ts), replace with the real call when slice 2.20 merges
pub fn is_empty_card_tab(s: &BrowserState, tab: &Tab) -> bool {
    todo!("slice 2.20: isEmptyCardTab")
}

// shortcut: stub for omnibox::leavesEmptyWindow (Ardia omnibox/newTabBarPolicy.ts), replace with the real call when slice 2.20 merges
pub fn leaves_empty_window(s: &BrowserState, id: &str) -> bool {
    todo!("slice 2.20: leavesEmptyWindow")
}

// shortcut: stub for settings::resolveTyped (Ardia settings/settings.ts), replace with the real call when slice 2.7 merges
pub fn resolve_typed(settings: &Settings, input: &str) -> String {
    todo!("slice 2.7: resolveTyped")
}

// shortcut: stub for settings::customNewTabUrl (Ardia settings/settings.ts:256), replace with the real call when slice 2.7 merges
pub fn custom_new_tab_url(settings: &Settings) -> Option<String> {
    todo!("slice 2.7: customNewTabUrl")
}

// shortcut: stub for settings::openSettings (Ardia settings/settingsWindows.ts), replace with the real call when slice 2.7 merges
pub fn open_settings(s: &mut BrowserState, fx: &mut Effects, pane: Option<&str>) {
    todo!("slice 2.7: openSettings")
}

/// `AppUrlAction` (`pages/appUrls.ts`).
pub enum AppUrlAction {
    NewTab,
    Settings(Option<String>),
}

// shortcut: stub for pages::appUrlAction (Ardia pages/appUrls.ts:25), replace with the real call when slice 2.27 merges
pub fn app_url_action(url: &str) -> Option<AppUrlAction> {
    todo!("slice 2.27: appUrlAction")
}

/// The fields of a history entry that `backToPin` reads.
pub struct HistoryHit {
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
}

// shortcut: stub for history::historyOf (Ardia history/history.ts), replace with the real call when slice 2.17 merges
pub fn history_of(s: &BrowserState, profile_id: &str) -> Vec<HistoryHit> {
    todo!("slice 2.17: historyOf")
}

// shortcut: stub for telemetry::noteTopAppsKeptRunning (Ardia telemetry/tabSleepCounts.ts), replace with the real call when slice 2.40 merges
pub fn note_top_apps_kept_running(n: u32) {
    todo!("slice 2.40: noteTopAppsKeptRunning")
}

// shortcut: stub for engines::engineForUrl (Ardia engines/engines.ts), replace with the real call when slice 2.22 merges
pub fn engine_for_url(s: &BrowserState, url: &str) -> Option<Value> {
    todo!("slice 2.22: engineForUrl")
}

// shortcut: stub for engines::tabEngine (Ardia engines/engines.ts), replace with the real call when slice 2.22 merges
pub fn tab_engine(s: &BrowserState, id: &str) -> Option<Value> {
    todo!("slice 2.22: tabEngine")
}

// shortcut: stub for engines::typedNavigationEngine (Ardia engines/engines.ts), replace with the real call when slice 2.22 merges
pub fn typed_navigation_engine(s: &BrowserState, tab: &Tab, url: &str) -> Option<Value> {
    todo!("slice 2.22: typedNavigationEngine")
}

// shortcut: stub for windows::mainWindowFor (Ardia windows/small.ts), replace with the real call when slice 2.9 merges
pub fn main_window_for(s: &BrowserState, profile_id: &str) -> Option<String> {
    todo!("slice 2.9: mainWindowFor")
}

/// The options of `createWindow` that `newTab` passes.
pub struct NewWindow {
    pub profile_id: String,
    pub url: Option<String>,
    pub adopt_id: Option<String>,
    pub background: bool,
}

// shortcut: stub for windows::createWindow (Ardia windows/windows.ts), replace with the real call when slice 2.9 merges
pub fn create_window(s: &mut BrowserState, options: NewWindow) -> String {
    todo!("slice 2.9: createWindow")
}

// shortcut: stub for windows::closeWindow (Ardia windows/windows.ts), replace with the real call when slice 2.9 merges
pub fn close_window(s: &mut BrowserState, fx: &mut Effects, window_id: &str) {
    todo!("slice 2.9: closeWindow")
}

// shortcut: stub for windows::closePanel (Ardia windows/ui.ts), replace with the real call when slice 2.9 merges
pub fn close_panel(s: &mut BrowserState, window_id: &str) {
    todo!("slice 2.9: closePanel")
}

// shortcut: stub for drag::stepDrop + dropTabs (Ardia drag/drops.ts), replace with the real call when slice 2.24 merges
/// `dropTabs([id], stepDrop(s, id, delta))`.
pub fn step_and_drop(s: &mut BrowserState, id: &str, delta: i64) {
    todo!("slice 2.24: dropTabs(stepDrop)")
}

// shortcut: stub for platform::startNavigation (Ardia tabs/earlyNavigate.ts with platform/webviews.ts), replace with the real call when the engine slice adds a load call
pub fn start_navigation(tab_id: &str, navigation: &Navigation) {
    todo!("engine slice: startNavigation")
}

// shortcut: stub for tabs::stageLive + drainLive (Ardia tabs/tabLive.ts), replace with the real call when tabs sub-PR 2 merges
pub fn stage_live(tab_id: &str, patch: &super::UpdateLivePatch) {
    todo!("tabs sub-PR 2: stageLive")
}

// shortcut: stub for tabs::setLive (Ardia tabs/tabLive.ts), replace with the real call when tabs sub-PR 2 merges
pub fn set_live(tab_id: &str, patch: &super::UpdateLivePatch) {
    todo!("tabs sub-PR 2: setLive")
}
