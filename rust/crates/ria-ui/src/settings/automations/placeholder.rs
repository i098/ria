// Ported from ardia apps/browser/src/components/settings/panes/Automations.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the Automations pane reads from stores that Ria does not have yet. Each item names the Ardia store that
//! replaces it. The stores live in memory, one per thread.
//!
//! - [`CalendarSource`] and [`placeholder_calendar`]: `useCalendar`, `connectCalendar`, `openCalendarPrivacy` and
//!   `setCalendarHidden` of state/live/calendar, and `live().calendar` with `updateCalendarSettings` of
//!   state/live/store.
//! - [`LiveFoldersSource`] and [`placeholder_live_folders`]: the folders, `statusText`, `manualRefresh` and
//!   `deleteLiveFolder` of state/live/engine, `updateFolder` and the accounts of state/live/store, `disconnect` of
//!   state/live/sources and `isMocked` of state/live/net.
//! - [`LinkRoutingSource`] and [`placeholder_link_routing`]: `useAirTrafficConfig`, `useLinkHooks` and the store
//!   actions of state/airTraffic, and `previewLink` of state/airTraffic/preview. The rules are the rule sheet's
//!   store ([`placeholder_rule_store`]), so a rule the sheet saves shows here.
//! - [`placeholder_app_links`] and [`remove_app_link`]: `appLinks` of state/settings/paneData and
//!   `removeExternalAppAllowance` of state/site/siteSettings.
//! - [`auto_group_meeting_tabs`]: the `autoGroupMeetingTabs` setting of state/browser.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ria_state::air_traffic::{AirTrafficRule, AirTrafficRuleOpen, LinkCondition, SourceApp};
use ria_state::kernel::Number;
use ria_state::live::{CalendarSettings, CalendarSettingsAlertCondition};
use ria_state::shared::link_source::{LinkSource, source_matches};
use ria_state::shared::match_pattern::{glob_matches, matches_url, parse_match_pattern};
use ria_state::shared::url_parts::{format_url, url_parts};

use crate::settings::air_traffic::placeholder::{
    PlaceholderRuleStore, RuleStore, placeholder_routable_profiles, placeholder_route_groups,
    placeholder_rule_store,
};
use crate::settings::connect_account::placeholder::LiveSourceId;
use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};

/// The scene tokens of `RIA_AUTOMATIONS_STATE`, comma-separated: `dark`, `not-connected`, `blocked`, `requesting`,
/// `request-error`, `no-calendars`, `no-folders`, `no-rules`, `mocked`, `apps-loading`, `no-apps` and
/// `test-link` (a link that a rule catches).
pub fn scene() -> Vec<String> {
    std::env::var("RIA_AUTOMATIONS_STATE")
        .unwrap_or_default()
        .split(',')
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect()
}

/// `CalendarAuthorization` (state/live/calendar): what macOS lets Ardia do with calendars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarAccess {
    NotDetermined,
    Denied,
    Restricted,
    WriteOnly,
    FullAccess,
    /// A development build reads `calendar-fixture.json`.
    Fixture,
}

impl CalendarAccess {
    /// `calendarBlocked` (calendar.ts:52).
    pub fn blocked(self) -> bool {
        matches!(
            self,
            CalendarAccess::Denied | CalendarAccess::Restricted | CalendarAccess::WriteOnly
        )
    }
    pub fn connected(self) -> bool {
        matches!(self, CalendarAccess::FullAccess | CalendarAccess::Fixture)
    }
}

/// `SystemCalendar` (state/live/calendar).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemCalendar {
    pub id: String,
    pub title: String,
    pub account: String,
    /// `#RRGGBB`.
    pub color: String,
    pub owned: bool,
}

/// What the Calendar section shows.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarState {
    pub access: CalendarAccess,
    pub calendars: Vec<SystemCalendar>,
    pub requesting: bool,
    pub request_error: Option<String>,
    pub settings: CalendarSettings,
}

/// The calendar store and its actions.
pub trait CalendarSource {
    fn state(&self) -> &CalendarState;
    /// `connectCalendar`: ask macOS for calendar access.
    fn connect(&mut self);
    /// `openCalendarPrivacy`: open System Settings › Privacy & Security › Calendars.
    fn open_privacy(&self);
    /// `setCalendarHidden`.
    fn set_hidden(&mut self, id: &str, hidden: bool);
    /// `updateCalendarSettings`.
    fn update_settings(&mut self, change: &dyn Fn(&mut CalendarSettings));
}

pub struct PlaceholderCalendar {
    pub state: CalendarState,
}

impl CalendarSource for PlaceholderCalendar {
    fn state(&self) -> &CalendarState {
        &self.state
    }

    /// The placeholder system grants access at once, unless the scene keeps the request running.
    fn connect(&mut self) {
        if self.state.requesting {
            return;
        }
        self.state.request_error = None;
        self.state.access = CalendarAccess::FullAccess;
    }

    fn open_privacy(&self) {
        eprintln!("ria-ui: open System Settings › Privacy & Security › Calendars (placeholder)");
    }

    fn set_hidden(&mut self, id: &str, hidden: bool) {
        let ids = &mut self.state.settings.hidden_calendar_ids;
        ids.retain(|known| known != id);
        if hidden {
            ids.push(id.to_owned());
        }
    }

    fn update_settings(&mut self, change: &dyn Fn(&mut CalendarSettings)) {
        change(&mut self.state.settings);
    }
}

fn calendar(id: &str, title: &str, account: &str, color: &str, owned: bool) -> SystemCalendar {
    SystemCalendar {
        id: id.to_owned(),
        title: title.to_owned(),
        account: account.to_owned(),
        color: color.to_owned(),
        owned,
    }
}

/// A connected calendar with two owned calendars and one other, and the default settings (store.ts:58-66).
fn connected_calendar() -> PlaceholderCalendar {
    PlaceholderCalendar {
        state: CalendarState {
            access: CalendarAccess::FullAccess,
            calendars: vec![
                calendar("cal-work", "Work", "iCloud", "#1BADF8", true),
                calendar("cal-home", "Home", "iCloud", "#63DA38", true),
                calendar("cal-holidays", "Holidays", "Subscribed", "#CC73E1", false),
            ],
            requesting: false,
            request_error: None,
            settings: CalendarSettings {
                alert_lead: "1".to_owned(),
                alert_condition: CalendarSettingsAlertCondition::Always,
                show_preview: true,
                show_time_to_next: true,
                countdown_lead: Number(60.0),
                hidden_calendar_ids: Vec::new(),
                prompted: false,
            },
        },
    }
}

thread_local! {
    static CALENDAR: Rc<RefCell<PlaceholderCalendar>> = Rc::new(RefCell::new(connected_calendar()));
    static LIVE: Rc<RefCell<PlaceholderLiveFolders>> = Rc::new(RefCell::new(placeholder_live_store()));
    static ROUTING: Rc<RefCell<PlaceholderLinkRouting>> = Rc::new(RefCell::new(PlaceholderLinkRouting::new()));
    static APP_LINKS: RefCell<HashMap<String, Option<Vec<AppLink>>>> = RefCell::new(HashMap::new());
}

/// The window's calendar: connected, with two owned calendars and one other.
pub fn placeholder_calendar() -> Rc<RefCell<PlaceholderCalendar>> {
    CALENDAR.with(Rc::clone)
}

/// `autoGroupMeetingTabs` of the settings.
pub fn auto_group_meeting_tabs() -> bool {
    placeholder_settings().auto_group_meeting_tabs
}

/// `updateSettings({ autoGroupMeetingTabs })`.
pub fn set_auto_group_meeting_tabs(on: bool) {
    update_placeholder_settings(|s| s.auto_group_meeting_tabs = on);
}

/// A connected account (`LiveAccount`, state/live/types).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub login: String,
    pub name: Option<String>,
}

/// A live folder as the pane lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveFolderRow {
    pub id: String,
    pub name: String,
    pub profile_id: String,
    pub sources: Vec<LiveSourceId>,
    /// `statusText(folder.id)` (engine.ts:198-206).
    pub status: String,
    /// `kind === "pullRequests"`.
    pub pull_requests: bool,
    pub group_stacks: bool,
    pub show_completed: bool,
}

/// The live folder store and its actions.
pub trait LiveFoldersSource {
    fn folders(&self) -> &[LiveFolderRow];
    fn account(&self, id: LiveSourceId) -> Option<&Account>;
    /// `isMocked`: a development build serves the sources from `liveMock`.
    fn mocked(&self) -> bool;
    /// `manualRefresh`.
    fn refresh(&mut self, id: &str);
    /// `deleteLiveFolder`.
    fn delete(&mut self, id: &str);
    /// `updateFolder(id, { groupStacks })`.
    fn set_group_stacks(&mut self, id: &str, on: bool);
    /// `updateFolder(id, { showCompleted })`.
    fn set_show_completed(&mut self, id: &str, on: bool);
    /// `disconnect` (sources.ts).
    fn disconnect(&mut self, id: LiveSourceId);
}

pub struct PlaceholderLiveFolders {
    pub folders: Vec<LiveFolderRow>,
    pub accounts: Vec<(LiveSourceId, Account)>,
    pub mocked: bool,
}

impl PlaceholderLiveFolders {
    fn folder_mut(&mut self, id: &str) -> Option<&mut LiveFolderRow> {
        self.folders.iter_mut().find(|f| f.id == id)
    }
}

impl LiveFoldersSource for PlaceholderLiveFolders {
    fn folders(&self) -> &[LiveFolderRow] {
        &self.folders
    }
    fn account(&self, id: LiveSourceId) -> Option<&Account> {
        self.accounts
            .iter()
            .find(|(source, _)| *source == id)
            .map(|(_, a)| a)
    }
    fn mocked(&self) -> bool {
        self.mocked
    }
    fn refresh(&mut self, id: &str) {
        if let Some(folder) = self.folder_mut(id) {
            folder.status = "Updated just now".to_owned();
        }
    }
    fn delete(&mut self, id: &str) {
        self.folders.retain(|f| f.id != id);
    }
    fn set_group_stacks(&mut self, id: &str, on: bool) {
        if let Some(folder) = self.folder_mut(id) {
            folder.group_stacks = on;
        }
    }
    fn set_show_completed(&mut self, id: &str, on: bool) {
        if let Some(folder) = self.folder_mut(id) {
            folder.show_completed = on;
        }
    }
    fn disconnect(&mut self, id: LiveSourceId) {
        self.accounts.retain(|(source, _)| *source != id);
    }
}

/// One pull request folder of Work, and a connected GitHub account.
fn placeholder_live_store() -> PlaceholderLiveFolders {
    PlaceholderLiveFolders {
        folders: vec![LiveFolderRow {
            id: "live-1".to_owned(),
            name: "Review requests".to_owned(),
            profile_id: "p-1".to_owned(),
            sources: vec![LiveSourceId::Github],
            status: "Updated 3 min ago".to_owned(),
            pull_requests: true,
            group_stacks: true,
            show_completed: false,
        }],
        accounts: vec![(
            LiveSourceId::Github,
            Account {
                login: "mantra".to_owned(),
                name: Some("Mantra Patel".to_owned()),
            },
        )],
        mocked: false,
    }
}

/// The window's live folders.
pub fn placeholder_live_folders() -> Rc<RefCell<PlaceholderLiveFolders>> {
    LIVE.with(Rc::clone)
}

/// `LinkHookState` (state/airTraffic/hooks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkHookState {
    Active,
    Approved,
    Waiting,
    Off,
}

/// What a hook does with a link it catches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookAction {
    /// Opens it in `profile_id` (`None`: the profile used last).
    Route {
        profile_id: Option<String>,
        open: AirTrafficRuleOpen,
    },
    /// Asks a program, whose first word is here.
    Program(String),
    /// Drops the link.
    Cancel,
}

/// `LinkHookRow` (state/airTraffic/hooks): a link rule of hooks.json.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkHook {
    pub name: String,
    pub from: Vec<String>,
    pub patterns: Vec<String>,
    /// How hooks.json words its answer.
    pub answer: String,
    pub state: LinkHookState,
    pub action: HookAction,
}

/// `AirTrafficTarget` of the fallback; the open choice keeps the rule sheet's type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fallback {
    pub profile_id: Option<String>,
    pub open: AirTrafficRuleOpen,
    pub group_key: Option<String>,
}

/// Who catches a test link (`LinkTrace` and `OpeningTrace`, state/automation/decisions).
#[derive(Clone, Debug, PartialEq)]
pub enum Caught {
    Rule { index: usize, rule: AirTrafficRule },
    Hook(String),
    Program { hook: String, program: String },
    Cancel(String),
    Fallback,
    Usual,
}

/// `LinkPreview` with `ok: true` (state/airTraffic/preview).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkPreview {
    pub url: String,
    pub caught: Caught,
    pub dropped: bool,
    pub profile_name: String,
    pub group_name: Option<String>,
    pub used_last: bool,
    pub open: AirTrafficRuleOpen,
}

/// The link routing store and its actions.
pub trait LinkRoutingSource {
    fn rules(&self) -> Vec<AirTrafficRule>;
    /// `updateAirTrafficRule(id, { enabled })`.
    fn set_enabled(&mut self, id: &str, enabled: bool);
    /// `moveAirTrafficRule`: `by` is -1 (up) or 1 (down).
    fn move_rule(&mut self, id: &str, by: isize);
    /// `removeAirTrafficRule`.
    fn remove(&mut self, id: &str);
    fn hooks(&self) -> &[LinkHook];
    fn fallback(&self) -> Option<&Fallback>;
    /// `setAirTrafficFallback`.
    fn set_fallback(&mut self, fallback: Option<Fallback>);
    /// `useRouteGroupName`: the name of an open tab group, `None` when it is closed.
    fn group_name(&self, profile_id: Option<&str>, key: Option<&str>) -> Option<String>;
    /// `previewLink`: `None` when `text` is no link.
    fn preview_link(&self, text: &str, app: Option<&SourceApp>) -> Option<LinkPreview>;
}

pub struct PlaceholderLinkRouting {
    rules: Rc<RefCell<PlaceholderRuleStore>>,
    pub hooks: Vec<LinkHook>,
    pub fallback: Option<Fallback>,
}

/// The profile that a link without a target opens in (`lastActiveProfile`).
const LAST_ACTIVE: &str = "p-1";

impl PlaceholderLinkRouting {
    /// The rule sheet's rule, a second rule to a profile that is gone, and one hook.
    fn new() -> PlaceholderLinkRouting {
        let rules = placeholder_rule_store();
        rules.borrow_mut().rules.push(AirTrafficRule {
            profile_id: Some("p-gone".to_owned()),
            open: AirTrafficRuleOpen::Window,
            group_key: None,
            id: "rule-gone".to_owned(),
            enabled: false,
            from: None,
            when: LinkCondition::Contains {
                text: "figma.com/file".to_owned(),
            },
        });
        PlaceholderLinkRouting {
            rules,
            hooks: vec![LinkHook {
                name: "Meetings".to_owned(),
                from: vec!["Calendar".to_owned()],
                patterns: vec!["*zoom.us/j/*".to_owned()],
                answer: "Little Ardia".to_owned(),
                state: LinkHookState::Active,
                action: HookAction::Route {
                    profile_id: None,
                    open: AirTrafficRuleOpen::LittleArdia,
                },
            }],
            fallback: None,
        }
    }

    fn profile_name(id: &str) -> Option<&'static str> {
        placeholder_routable_profiles()
            .into_iter()
            .find(|p| p.id == id)
            .map(|p| p.name)
    }

    /// The landing of a link that opens in `profile_id` (preview.ts:32-35).
    fn lands(
        &self,
        url: String,
        caught: Caught,
        profile_id: Option<&str>,
        group_key: Option<&str>,
        open: AirTrafficRuleOpen,
    ) -> LinkPreview {
        let id = profile_id.unwrap_or(LAST_ACTIVE);
        LinkPreview {
            url,
            caught,
            dropped: false,
            profile_name: Self::profile_name(id).unwrap_or_default().to_owned(),
            group_name: group_key.and_then(|key| self.group_name(Some(id), Some(key))),
            used_last: profile_id.is_none(),
            open,
        }
    }
}

impl LinkRoutingSource for PlaceholderLinkRouting {
    fn rules(&self) -> Vec<AirTrafficRule> {
        self.rules.borrow().rules()
    }

    fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(rule) = self
            .rules
            .borrow_mut()
            .rules
            .iter_mut()
            .find(|r| r.id == id)
        {
            rule.enabled = enabled;
        }
    }

    fn move_rule(&mut self, id: &str, by: isize) {
        let mut store = self.rules.borrow_mut();
        let rules = &mut store.rules;
        let Some(from) = rules.iter().position(|r| r.id == id) else {
            return;
        };
        let to = from.saturating_add_signed(by);
        if to < rules.len() {
            rules.swap(from, to);
        }
    }

    fn remove(&mut self, id: &str) {
        self.rules.borrow_mut().remove(id);
    }

    fn hooks(&self) -> &[LinkHook] {
        &self.hooks
    }

    fn fallback(&self) -> Option<&Fallback> {
        self.fallback.as_ref()
    }

    fn set_fallback(&mut self, fallback: Option<Fallback>) {
        self.fallback = fallback;
    }

    fn group_name(&self, profile_id: Option<&str>, key: Option<&str>) -> Option<String> {
        let key = key?;
        placeholder_route_groups(profile_id?)
            .into_iter()
            .find(|g| g.key == key)
            .map(|g| g.name.to_owned())
    }

    /// Rules first, then hooks.json, then the fallback (rules.ts:143-152); a rule or fallback to a gone profile
    /// is skipped.
    fn preview_link(&self, text: &str, app: Option<&SourceApp>) -> Option<LinkPreview> {
        let url = preview_url(text)?;
        let source = app.map(|a| LinkSource {
            bundle_id: a.bundle_id.clone(),
            app_name: Some(a.name.clone()),
        });
        let usable = |id: &Option<String>| {
            id.as_deref()
                .is_none_or(|id| Self::profile_name(id).is_some())
        };
        let rules = self.rules();
        let caught = rules.iter().enumerate().find(|(_, r)| {
            r.enabled
                && r.from.as_ref().is_none_or(|from| {
                    let name = from.bundle_id.clone().unwrap_or_else(|| from.name.clone());
                    source_matches(std::slice::from_ref(&name), source.as_ref())
                })
                && link_matches(&r.when, &url)
                && usable(&r.profile_id)
        });
        if let Some((index, rule)) = caught {
            return Some(self.lands(
                url.clone(),
                Caught::Rule {
                    index,
                    rule: rule.clone(),
                },
                rule.profile_id.as_deref(),
                rule.group_key.as_deref(),
                rule.open,
            ));
        }
        let hook = self.hooks.iter().find(|h| {
            matches!(h.state, LinkHookState::Active | LinkHookState::Approved)
                && source_matches(&h.from, source.as_ref())
                && (h.patterns.is_empty() || h.patterns.iter().any(|p| pattern_matches(p, &url)))
        });
        if let Some(hook) = hook {
            let name = hook.name.clone();
            return Some(match &hook.action {
                HookAction::Route { profile_id, open } => self.lands(
                    url.clone(),
                    Caught::Hook(name),
                    profile_id.as_deref(),
                    None,
                    *open,
                ),
                HookAction::Program(program) => {
                    let caught = Caught::Program {
                        hook: name,
                        program: program.clone(),
                    };
                    self.lands(url.clone(), caught, None, None, AirTrafficRuleOpen::Tab)
                }
                HookAction::Cancel => LinkPreview {
                    dropped: true,
                    ..self.lands(
                        url.clone(),
                        Caught::Cancel(name),
                        None,
                        None,
                        AirTrafficRuleOpen::Tab,
                    )
                },
            });
        }
        if let Some(fallback) = self.fallback.as_ref().filter(|f| usable(&f.profile_id)) {
            return Some(self.lands(
                url,
                Caught::Fallback,
                fallback.profile_id.as_deref(),
                fallback.group_key.as_deref(),
                fallback.open,
            ));
        }
        let open = if placeholder_settings().open_links_in_little_ardia {
            AirTrafficRuleOpen::LittleArdia
        } else {
            AirTrafficRuleOpen::Tab
        };
        Some(self.lands(url, Caught::Usual, None, None, open))
    }
}

/// The window's link routing: the rule sheet's rules plus one to a gone profile, and one hook.
pub fn placeholder_link_routing() -> Rc<RefCell<PlaceholderLinkRouting>> {
    ROUTING.with(Rc::clone)
}

/// `previewUrl` (preview.ts:14-19): the typed text as a URL, with `https://` when it has no scheme.
pub fn preview_url(typed: &str) -> Option<String> {
    let text = typed.trim();
    if text.is_empty() {
        return None;
    }
    let scheme = text.split_once("://").is_some_and(|(s, _)| {
        s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    });
    let href = if scheme {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    url_parts(&href)
        .filter(|p| !p.host.is_empty())
        .map(|p| format_url(&p))
}

/// `linkMatches` (rules.ts:112-118).
// shortcut: "contains" and "equals" compare lowercase text, not Ardia's decoded `linkText` and `exactAddress`; port those with state/airTraffic.
fn link_matches(when: &LinkCondition, url: &str) -> bool {
    let lower = url.to_lowercase();
    match when {
        LinkCondition::Any => true,
        LinkCondition::Contains { text } => lower.contains(&text.trim().to_lowercase()),
        LinkCondition::Equals { text } => {
            preview_url(text).is_some_and(|exact| exact.to_lowercase() == lower)
        }
        LinkCondition::Site { host } => parse_match_pattern(&format!("*://*.{host}/*"))
            .is_ok_and(|spec| matches_url(&spec, url)),
        LinkCondition::Pattern { pattern } => pattern_matches(pattern, url),
    }
}

/// A pattern condition: a wildcard over host and path (rules.ts:91-99), or a match pattern.
fn pattern_matches(pattern: &str, url: &str) -> bool {
    if pattern == "<all_urls>" || pattern.contains("://") {
        return parse_match_pattern(pattern).is_ok_and(|spec| matches_url(&spec, url));
    }
    let Some(parts) = url_parts(url).filter(|p| !p.host.is_empty()) else {
        return false;
    };
    let lower = pattern.to_lowercase();
    let glob = if lower.contains('*') {
        lower
    } else {
        format!("*{lower}*")
    };
    let rest = if glob.contains('/') {
        format!("{}{}", parts.path, parts.query).to_lowercase()
    } else {
        String::new()
    };
    glob_matches(&glob, &format!("{}{rest}", parts.host))
}

/// An external app a site may open (`ExternalAppAllowance`, state/site/siteSettings).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppLink {
    pub origin: String,
    pub scheme: String,
    /// The app's name; `None` when it is no longer installed.
    pub app: Option<String>,
}

fn initial_app_links(profile: &str) -> Option<Vec<AppLink>> {
    let scene = scene();
    if scene.iter().any(|t| t == "apps-loading") {
        return None;
    }
    if scene.iter().any(|t| t == "no-apps") || profile != "p-1" {
        return Some(Vec::new());
    }
    Some(vec![
        AppLink {
            origin: "https://app.zoom.us".to_owned(),
            scheme: "zoommtg".to_owned(),
            app: Some("zoom.us".to_owned()),
        },
        AppLink {
            origin: "https://www.figma.com".to_owned(),
            scheme: "figma".to_owned(),
            app: None,
        },
    ])
}

/// `appLinks(profile)`: the allowances of the profile, `None` while they load. Work has two.
pub fn placeholder_app_links(profile: &str) -> Option<Vec<AppLink>> {
    APP_LINKS.with(|links| {
        links
            .borrow_mut()
            .entry(profile.to_owned())
            .or_insert_with(|| initial_app_links(profile))
            .clone()
    })
}

/// `removeExternalAppAllowance(profile, origin, scheme)`.
pub fn remove_app_link(profile: &str, origin: &str, scheme: &str) {
    APP_LINKS.with(|links| {
        if let Some(Some(list)) = links.borrow_mut().get_mut(profile) {
            list.retain(|a| a.origin != origin || a.scheme != scheme);
        }
    });
}

/// Set the stores to the scene of `RIA_AUTOMATIONS_STATE`.
pub fn apply_scene(scene: &[String]) {
    let has = |token: &str| scene.iter().any(|t| t == token);
    {
        let calendar = placeholder_calendar();
        let state = &mut calendar.borrow_mut().state;
        if has("not-connected") || has("requesting") || has("request-error") {
            state.access = CalendarAccess::NotDetermined;
            state.calendars.clear();
        }
        if has("blocked") {
            state.access = CalendarAccess::Denied;
            state.calendars.clear();
        }
        state.requesting = has("requesting");
        if has("request-error") {
            state.request_error = Some("macOS didn't answer the calendar request.".to_owned());
        }
        if has("no-calendars") {
            state.calendars.clear();
        }
    }
    {
        let live = placeholder_live_folders();
        let mut live = live.borrow_mut();
        if has("no-folders") {
            live.folders.clear();
        }
        live.mocked = has("mocked");
    }
    if has("no-rules") {
        let routing = placeholder_link_routing();
        let routing = routing.borrow();
        routing.rules.borrow_mut().rules.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(host: &str) -> LinkCondition {
        LinkCondition::Site {
            host: host.to_owned(),
        }
    }

    #[test]
    fn a_typed_link_gets_https_and_text_is_no_link() {
        assert_eq!(
            preview_url(" github.com/ardia ").as_deref(),
            Some("https://github.com/ardia")
        );
        assert_eq!(preview_url("   "), None);
        assert_eq!(preview_url("not a link"), None);
    }

    #[test]
    fn conditions_match_their_links() {
        let url = "https://docs.github.com/en/get-started";
        assert!(link_matches(&site("github.com"), url));
        assert!(!link_matches(&site("gitlab.com"), url));
        assert!(link_matches(
            &LinkCondition::Contains {
                text: "Get-Started".to_owned()
            },
            url
        ));
        assert!(pattern_matches("*github*", url));
        assert!(pattern_matches("*.github.com/en/*", url));
        assert!(!pattern_matches("*zoom.us/j/*", url));
    }

    #[test]
    fn the_first_matching_rule_catches_a_link_then_the_usual_routing() {
        let routing = placeholder_link_routing();
        let routing = routing.borrow();
        let slack = SourceApp {
            bundle_id: Some("com.tinyspeck.slackmacgap".to_owned()),
            name: "Slack".to_owned(),
        };
        let caught = routing
            .preview_link("github.com/ardia", Some(&slack))
            .unwrap();
        assert!(matches!(caught.caught, Caught::Rule { index: 0, .. }));
        assert_eq!(caught.profile_name, "Work");
        assert_eq!(caught.group_name.as_deref(), Some("Standup"));
        // From another app the Slack rule skips it.
        let usual = routing.preview_link("github.com/ardia", None).unwrap();
        assert_eq!(usual.caught, Caught::Usual);
        assert!(usual.used_last);
        // The hook catches a Zoom link from Calendar.
        let calendar = SourceApp {
            bundle_id: None,
            name: "Calendar".to_owned(),
        };
        let hook = routing
            .preview_link("https://zoom.us/j/1", Some(&calendar))
            .unwrap();
        assert_eq!(hook.caught, Caught::Hook("Meetings".to_owned()));
    }

    #[test]
    fn moving_a_rule_stops_at_the_ends() {
        let routing = placeholder_link_routing();
        let mut routing = routing.borrow_mut();
        let ids =
            |r: &PlaceholderLinkRouting| r.rules().into_iter().map(|r| r.id).collect::<Vec<_>>();
        let first = ids(&routing)[0].clone();
        routing.move_rule(&first, -1);
        assert_eq!(ids(&routing)[0], first);
        routing.move_rule(&first, 1);
        assert_eq!(ids(&routing)[1], first);
        routing.move_rule(&first, 1);
        assert_eq!(ids(&routing)[1], first);
    }
}
