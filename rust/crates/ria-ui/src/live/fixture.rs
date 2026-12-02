// Ported from ardia apps/browser/src/state/live/meetings.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `live_fixture()`: the placeholder data of the live cards, and the meeting helpers that the cards call.
//!
//! The cards read calendar access, events, the clock, dismissals, the countdown lead, meeting groups, the alert and
//! its anchor, and the pull request and document records from here. The stores `state/live/calendar`,
//! `state/live/store`, `state/live/alerts`, `state/live/github` and `state/sidebar/sidebarUi` replace it.
//! Every action of a card changes only this placeholder state.
//!
//! Changes from Ardia:
//! - The helpers of `meetings.ts`, `summarizeChecks` (`github.ts:265-276`) and `calendarBlocked` (`calendar.ts:52`)
//!   live here until slice 2.37 ports `state/live`.
//! - Times format as `en-US` (`UI_LOCALE`), in the local offset that `date +%z` reports.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use ria_state::kernel::Number;
use ria_state::live::{
    CalendarSettings, CheckState, DocumentInfo, LiveItem, LiveItemSection, LiveSourceId,
    MeetingGroup, PullRequestCheck, PullRequestInfo, PullRequestInfoMergeable,
    PullRequestInfoReview,
};
pub use ria_state::sidebar::Anchor;
use rune::Color;

pub const MINUTE: f64 = 60_000.0;
pub const HOUR: f64 = 60.0 * MINUTE;
pub const DAY: f64 = 24.0 * HOUR;

/// `CalendarAuthorization` (`platform/calendar.ts`), with Ardia's `fixture` access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarAccess {
    NotDetermined,
    FullAccess,
    WriteOnly,
    Denied,
    Restricted,
    Fixture,
}

impl CalendarAccess {
    /// `calendarBlocked` (`calendar.ts:52`).
    pub fn blocked(self) -> bool {
        matches!(
            self,
            CalendarAccess::Denied | CalendarAccess::Restricted | CalendarAccess::WriteOnly
        )
    }

    /// `access === "fullAccess" || access === "fixture"` (`CalendarPreview.tsx:29`).
    pub fn connected(self) -> bool {
        matches!(self, CalendarAccess::FullAccess | CalendarAccess::Fixture)
    }
}

/// `CalendarParticipant`.
#[derive(Clone, Debug, PartialEq)]
pub struct Attendee {
    pub name: String,
    pub email: String,
    pub me: bool,
}

/// `SystemCalendarEvent`. Times are milliseconds since the epoch.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEvent {
    pub occurrence: String,
    pub calendar_id: String,
    pub title: String,
    pub start: f64,
    pub end: f64,
    pub all_day: bool,
    pub cancelled: bool,
    pub declined: bool,
    pub color: Color,
    pub url: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub attendees: Vec<Attendee>,
}

/// One calendar of the account: its id and title.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarInfo {
    pub id: String,
    pub title: String,
}

/// `useCalendar()` (`calendar.ts`): access, events and the fetch state.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarData {
    pub access: CalendarAccess,
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<CalendarEvent>,
    pub loading: bool,
    pub error: Option<String>,
    pub last_fetch: Option<f64>,
    pub requesting: bool,
    pub request_error: Option<String>,
}

/// Which hover card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hover {
    Calendar,
    /// The id `"live|<folder>|<item>"` of `LiveItemCard`.
    Item(String),
}

/// The window around the alert: its focus, sidebar and pinned calendar row (`MeetingAlert.tsx:29-40`).
#[derive(Clone, Debug, PartialEq)]
pub struct AlertWindow {
    pub focused: bool,
    pub width: f32,
    pub sidebar_shown: bool,
    pub sidebar_right: bool,
    pub sidebar_width: f32,
    /// The tab id of the pinned calendar in this window.
    pub calendar_tab: Option<String>,
    /// `measureRow` of the pinned calendar row.
    pub calendar_row: Option<Anchor>,
}

/// The placeholder state of the live cards.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveFixture {
    /// The clock offset added to the system time, for a scene that shows a later moment.
    pub skew: f64,
    pub calendar: CalendarData,
    pub settings: CalendarSettings,
    /// `dismissedNow`: occurrence to the end of the event.
    pub dismissed_now: BTreeMap<String, f64>,
    pub meeting_groups: Vec<MeetingGroup>,
    /// `useMeetingAlert((s) => s.event)`.
    pub alert: Option<CalendarEvent>,
    pub window: AlertWindow,
    /// `items[folderId]`.
    pub items: Vec<(String, LiveItem)>,
    pub hover: Option<Hover>,
    /// The cards whose failed checks show in full.
    pub show_all: BTreeSet<String>,
    /// The result of each action, newest last, as the stores would run it.
    pub log: Vec<String>,
}

type Save = Box<dyn Fn(&LiveFixture)>;

thread_local! {
    static FIXTURE: RefCell<Option<LiveFixture>> = const { RefCell::new(None) };
    static OFFSET: f64 = local_offset();
    static SAVE: RefCell<Option<Save>> = const { RefCell::new(None) };
}

/// The live placeholder state, built on first use.
pub fn live_fixture() -> LiveFixture {
    FIXTURE.with(|cell| cell.borrow_mut().get_or_insert_with(seed).clone())
}

/// Change the placeholder state, as a store action would, and give it to the saver of [`set_source`].
pub fn update(change: impl FnOnce(&mut LiveFixture)) {
    FIXTURE.with(|cell| {
        let mut fixture = cell.borrow_mut();
        let fixture = fixture.get_or_insert_with(seed);
        change(fixture);
        SAVE.with(|s| s.borrow().as_ref().map(|save| save(fixture)));
    });
}

/// Change the seed state with `load` (a store reads its file) and save the state with `save` after each change.
pub fn set_source(load: impl FnOnce(&mut LiveFixture), save: impl Fn(&LiveFixture) + 'static) {
    FIXTURE.with(|cell| load(cell.borrow_mut().get_or_insert_with(seed)));
    SAVE.with(|s| *s.borrow_mut() = Some(Box::new(save)));
}

/// Put back the seed state.
pub fn reset() {
    FIXTURE.with(|cell| *cell.borrow_mut() = Some(seed()));
}

/// `Date.now()` with the scene skew.
pub fn now() -> f64 {
    system_now() + live_fixture().skew
}

fn system_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

/// `useNow(interval)`: the clock read at `interval` milliseconds, so a view built twice in one step reads the same time.
pub fn now_every(interval: f64) -> f64 {
    let now = now();
    now - now.rem_euclid(interval)
}

/// The local offset from UTC in milliseconds, from `date +%z` (`+0100`).
// shortcut: the placeholder asks `date` once; the platform calendar slice gives the real zone.
fn local_offset() -> f64 {
    let out = std::process::Command::new("date").arg("+%z").output();
    let text = out
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    parse_offset(text.trim()).unwrap_or(0.0)
}

fn parse_offset(text: &str) -> Option<f64> {
    let (sign, digits) = match text.as_bytes().first()? {
        b'+' => (1.0, &text[1..]),
        b'-' => (-1.0, &text[1..]),
        _ => return None,
    };
    if digits.len() != 4 {
        return None;
    }
    let hours: f64 = digits[..2].parse().ok()?;
    let minutes: f64 = digits[2..].parse().ok()?;
    Some(sign * (hours * HOUR + minutes * MINUTE))
}

/// The local wall time of `ms`, in milliseconds.
fn local(ms: f64) -> f64 {
    ms + OFFSET.with(|o| *o)
}

/// The epoch time of local midnight before `ms` (`new Date(now).setHours(0, 0, 0, 0)`).
pub fn start_of_day(ms: f64) -> f64 {
    let wall = local(ms);
    ms - wall.rem_euclid(DAY)
}

/// `toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })`: `9:05 AM`.
pub fn clock_time(ms: f64) -> String {
    let minutes = (local(ms).rem_euclid(DAY) / MINUTE).floor() as u32;
    let (h, m) = (minutes / 60, minutes % 60);
    let half = if h < 12 { "AM" } else { "PM" };
    let h12 = match h % 12 {
        0 => 12,
        h => h,
    };
    format!("{h12}:{m:02} {half}")
}

/// `toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" })`: `Sun, Nov 29`.
pub fn short_date(ms: f64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = (local(ms) / DAY).floor() as i64;
    let (_, month, day) = civil(days);
    format!(
        "{}, {} {day}",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[month as usize - 1]
    )
}

/// The year, month and day of `days` after 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

// ---- meetings.ts -------------------------------------------------------------------------------------------------

/// `MeetingProvider` (`meetings.ts:5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeetingProvider {
    Meet,
    Zoom,
    Teams,
    Webex,
}

/// The lowercase host and the path of a URL; empty parts for text that is no URL.
fn host_path(url: &str) -> (String, String) {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return (String::new(), String::new());
    };
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    (host.to_ascii_lowercase(), path.to_string())
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `[a-z]{3,4}-[a-z]{3,4}-[a-z]{3,4}\b` at the start of `text`.
fn meet_code(text: &str) -> Option<&str> {
    let mut end = 0;
    for part in 0..3 {
        let len = text[end..]
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .count();
        if !(3..=4).contains(&len) {
            return None;
        }
        end += len;
        if part < 2 {
            text[end..].strip_prefix('-')?;
            end += 1;
        }
    }
    if text[end..].chars().next().is_some_and(is_word) {
        return None;
    }
    Some(&text[..end])
}

/// `meetingOf` (`meetings.ts:32-51`): the provider of a meeting link.
pub fn meeting_of(url: &str) -> Option<MeetingProvider> {
    let (h, p) = host_path(url);
    if h == "meet.google.com" {
        return meet_code(p.strip_prefix('/')?).map(|_| MeetingProvider::Meet);
    }
    let zoom =
        h == "zoom.us" || h.ends_with(".zoom.us") || h == "zoom.com" || h.ends_with(".zoom.com");
    if zoom {
        let id = ["/j/", "/s/", "/w/", "/wc/join/", "/wc/", "/my/"]
            .iter()
            .find_map(|prefix| p.strip_prefix(prefix))
            .is_some_and(|id| id.starts_with(|c: char| is_word(c) || c == '.' || c == '-'));
        return id.then_some(MeetingProvider::Zoom);
    }
    if h == "teams.microsoft.com" || h == "teams.cloud.microsoft" || h == "teams.live.com" {
        let join = p.starts_with("/l/meetup-join/")
            || p.starts_with("/meet/")
            || (p.starts_with("/v2/") && url.contains("meetup-join"));
        return join.then_some(MeetingProvider::Teams);
    }
    (h.ends_with(".webex.com") && webex_join(&p)).then_some(MeetingProvider::Webex)
}

/// Whether a Webex path joins a meeting: `^\/(meet|join|[\w-]+\/j\.php)`.
fn webex_join(path: &str) -> bool {
    let rest = path.strip_prefix('/').unwrap_or("");
    let php = rest.split_once('/').is_some_and(|(dir, file)| {
        !dir.is_empty() && dir.chars().all(|c| is_word(c) || c == '-') && file.starts_with("j.php")
    });
    rest.starts_with("meet") || rest.starts_with("join") || php
}

/// `links` (`meetings.ts:69-71`): the distinct URLs in `text`, without trailing punctuation.
fn links(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("http") {
        let tail = &rest[i..];
        if tail.starts_with("https://") || tail.starts_with("http://") {
            let end = tail
                .find(|c: char| c.is_whitespace() || "<>\"'`)]".contains(c))
                .unwrap_or(tail.len());
            let url = tail[..end].trim_end_matches(['.', ',', ';', ':']);
            if !found.iter().any(|f| f == url) {
                found.push(url.to_string());
            }
            rest = &tail[end..];
        } else {
            rest = &tail[4..];
        }
    }
    found
}

/// A join link and its provider (`joinLink`, `meetings.ts:74-82`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinLink {
    pub url: String,
    pub provider: MeetingProvider,
}

fn texts(event: &CalendarEvent) -> [&str; 3] {
    [
        event.url.as_deref().unwrap_or(""),
        event.location.as_deref().unwrap_or(""),
        event.notes.as_deref().unwrap_or(""),
    ]
}

/// `joinLink` (`meetings.ts:74-82`).
pub fn join_link(event: &CalendarEvent) -> Option<JoinLink> {
    texts(event)
        .iter()
        .flat_map(|t| links(t))
        .find_map(|url| meeting_of(&url).map(|provider| JoinLink { url, provider }))
}

/// The hosts that `relatedLinks` drops (`NOISE`, `meetings.ts:56-68`).
fn noise(host: &str) -> bool {
    let under = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    [
        "support.google.com",
        "accounts.google.com",
        "aka.ms",
        "go.microsoft.com",
        "microsoft.com",
        "zoom.us",
        "zoom.com",
        "apple.com",
    ]
    .iter()
    .any(|d| under(d))
        || host.starts_with("tel.")
        || host == "calendar.google.com"
        || host == "meet.google.com"
}

/// `relatedLinks` (`meetings.ts:84-91`).
pub fn related_links(event: &CalendarEvent) -> Vec<String> {
    let join = join_link(event).map(|j| j.url);
    links(&texts(event).join(" "))
        .into_iter()
        .filter(|u| {
            if Some(u) == join.as_ref() || meeting_of(u).is_some() {
                return false;
            }
            let (h, _) = host_path(u);
            !h.is_empty() && !noise(&h)
        })
        .collect()
}

/// `isMeeting` (`meetings.ts:93`).
pub fn is_meeting(e: &CalendarEvent) -> bool {
    !e.all_day && !e.cancelled && !e.declined
}

/// `isCalendarUrl` (`meetings.ts:22-30`).
pub fn is_calendar_url(url: &str) -> bool {
    let (h, p) = host_path(url);
    match h.as_str() {
        "calendar.google.com"
        | "calendar.notion.so"
        | "calendar.proton.me"
        | "app.fantastical.com" => true,
        "outlook.live.com"
        | "outlook.office.com"
        | "outlook.office365.com"
        | "outlook.cloud.microsoft" => p.starts_with("/calendar"),
        "teams.microsoft.com" | "teams.cloud.microsoft" | "teams.live.com" => {
            meeting_of(url).is_none()
        }
        "www.icloud.com" | "icloud.com" => p.starts_with("/calendar"),
        _ => false,
    }
}

/// `currentOrNext` (`meetings.ts:101-105`).
pub fn current_or_next<'a>(
    events: &'a [CalendarEvent],
    now: f64,
    dismissed: &BTreeMap<String, f64>,
) -> Option<&'a CalendarEvent> {
    let meetings = events
        .iter()
        .filter(|e| is_meeting(e) && e.end > now && !dismissed.contains_key(&e.occurrence));
    let current = meetings
        .clone()
        .filter(|e| e.start <= now)
        .max_by(|a, b| a.start.total_cmp(&b.start));
    current.or_else(|| meetings.min_by(|a, b| a.start.total_cmp(&b.start)))
}

/// `badgeText` (`meetings.ts:121-129`).
pub fn badge_text(
    events: &[CalendarEvent],
    now: f64,
    lead_minutes: f64,
    dismissed: &BTreeMap<String, f64>,
) -> Option<String> {
    let e = current_or_next(events, now, dismissed)?;
    if e.start <= now {
        return Some("Now".into());
    }
    let ms = e.start - now;
    if ms > lead_minutes * MINUTE {
        return None;
    }
    let min = (ms / MINUTE).ceil() as i64;
    Some(if min >= 60 {
        format!("{}h", min / 60)
    } else {
        format!("{min}m")
    })
}

/// `relativeTime` (`meetings.ts:144-150`).
pub fn relative_time(at: f64, now: f64) -> String {
    let min = js_round((at - now) / MINUTE) as i64;
    if min == 0 {
        return "Now".into();
    }
    let abs = min.abs();
    let text = if abs >= 60 {
        let rest = abs % 60;
        let tail = if rest > 0 {
            format!(" {rest} min")
        } else {
            String::new()
        };
        format!("{} hr{tail}", abs / 60)
    } else {
        format!("{abs} min")
    };
    if min > 0 {
        format!("in {text}")
    } else {
        format!("{text} ago")
    }
}

/// `Math.round`: halves go up.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// `ago` (`meetings.ts:152-160`).
pub fn ago(at: f64, now: f64) -> String {
    let min = ((now - at).max(0.0) / MINUTE).floor() as i64;
    if min < 1 {
        return "just now".into();
    }
    if min < 60 {
        return format!("{min} min ago");
    }
    let hr = min / 60;
    if hr < 24 {
        return format!("{hr} hr ago");
    }
    match hr / 24 {
        1 => "yesterday".into(),
        days => format!("{days} days ago"),
    }
}

/// `timeRemaining` (`meetings.ts:162-166`).
pub fn time_remaining(end: f64, now: f64) -> String {
    let min = ((end - now) / MINUTE).ceil() as i64;
    if min <= 0 {
        return "Ending now".into();
    }
    if min >= 60 {
        format!("{} hr {} min left", min / 60, min % 60)
    } else {
        format!("{min} min left")
    }
}

/// `WIGGLE_MARKS_MIN` (`meetings.ts:168`).
pub const WIGGLE_MARKS_MIN: [f64; 2] = [5.0, 2.0];

fn display_name(p: &Attendee) -> String {
    if !p.name.is_empty() {
        return p.name.clone();
    }
    match p.email.split('@').next() {
        Some(local) if !local.is_empty() => local.to_string(),
        _ => "Guest".into(),
    }
}

/// `attendeesLabel` (`meetings.ts:172-179`).
pub fn attendees_label(event: &CalendarEvent) -> String {
    let names: Vec<String> = event
        .attendees
        .iter()
        .filter(|p| !p.me)
        .map(display_name)
        .collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

/// `guestsLabel` (`meetings.ts:181-184`).
pub fn guests_label(event: &CalendarEvent) -> String {
    match event.attendees.len() {
        1 => "1 guest".into(),
        n => format!("{n} guests"),
    }
}

/// `timeRange` (`meetings.ts:186-189`).
pub fn time_range(event: &CalendarEvent) -> String {
    format!("{} – {}", clock_time(event.start), clock_time(event.end))
}

/// `joinTitle` (`meetings.ts:191-196`).
pub fn join_title(provider: Option<MeetingProvider>) -> &'static str {
    match provider {
        Some(MeetingProvider::Meet) => "Join with Google Meet",
        Some(MeetingProvider::Zoom) => "Join with Zoom",
        Some(MeetingProvider::Teams) => "Join Microsoft Teams Meeting",
        _ => "Join",
    }
}

// ---- github.ts ---------------------------------------------------------------------------------------------------

/// The tone of a check summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckTone {
    Success,
    Failure,
    Pending,
}

/// `CheckSummary` (`github.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckSummary {
    pub text: String,
    pub tone: CheckTone,
}

/// `summarizeChecks` (`github.ts:265-276`).
pub fn summarize_checks(checks: &[PullRequestCheck]) -> Option<CheckSummary> {
    if checks.is_empty() {
        return None;
    }
    let count = |states: &[CheckState]| checks.iter().filter(|c| states.contains(&c.state)).count();
    let failure = count(&[CheckState::Failure]);
    let pending = count(&[CheckState::Pending, CheckState::Queued]);
    let queued = count(&[CheckState::Queued]);
    let (text, tone) = if failure > 0 {
        let text = if failure == 1 {
            "1 check is failing".to_string()
        } else {
            format!("{failure} checks are failing")
        };
        (text, CheckTone::Failure)
    } else if queued > 0 && queued == pending && count(&[CheckState::Success]) == 0 {
        ("Checks are queued".into(), CheckTone::Pending)
    } else if pending > 0 {
        (
            "Some checks haven't completed yet".into(),
            CheckTone::Pending,
        )
    } else {
        ("All checks have passed".into(), CheckTone::Success)
    };
    Some(CheckSummary { text, tone })
}

// ---- actions -----------------------------------------------------------------------------------------------------

/// `dismiss(event)` (`alerts.ts`): close the alert of this occurrence.
pub fn dismiss(occurrence: &str) {
    update(|f| {
        if f.alert.as_ref().is_some_and(|e| e.occurrence == occurrence) {
            f.alert = None;
        }
        f.log.push(format!("dismiss {occurrence}"));
    });
}

/// `joinEvent(event, withRelated, windowId)` (`alerts.ts`): open the join link, and the related links first.
pub fn join_event(event: &CalendarEvent, with_related: bool) {
    let mut opened = if with_related {
        related_links(event)
    } else {
        Vec::new()
    };
    opened.extend(join_link(event).map(|j| j.url));
    let occurrence = event.occurrence.clone();
    update(|f| {
        f.alert = f.alert.take().filter(|e| e.occurrence != occurrence);
        f.hover = None;
        f.log.push(format!("open {}", opened.join(" ")));
    });
}

/// `activate(tabId)` (`tabs/actions.ts`).
pub fn activate(tab: &str) {
    update(|f| {
        f.hover = None;
        f.log.push(format!("activate {tab}"));
    });
}

/// `newTab(windowId, { url })` after `dismissHover()`.
pub fn open_url(url: &str) {
    update(|f| {
        f.hover = None;
        f.log.push(format!("open {url}"));
    });
}

/// `refreshCalendar()` (`calendar.ts`): the placeholder marks a fetch, and the next press ends it.
pub fn refresh_calendar() {
    let now = now();
    update(|f| {
        let c = &mut f.calendar;
        if c.loading {
            c.loading = false;
            c.last_fetch = Some(now);
        } else {
            c.loading = true;
        }
    });
}

/// `connectCalendar()` (`calendar.ts`): the placeholder asks, then grants on the next press.
pub fn connect_calendar() {
    update(|f| {
        let c = &mut f.calendar;
        if c.requesting {
            c.requesting = false;
            c.access = CalendarAccess::Fixture;
        } else {
            c.requesting = true;
        }
    });
}

/// `openCalendarPrivacy()` (`calendar.ts`).
pub fn open_calendar_privacy() {
    update(|f| {
        f.log
            .push("open System Settings › Privacy & Security › Calendars".into())
    });
}

/// `dismissHover()` (`sidebar/hover.ts`).
pub fn dismiss_hover() {
    update(|f| f.hover = None);
}

/// `setShowAll(true)` of one pull request card.
pub fn show_all_failures(id: &str) {
    update(|f| {
        f.show_all.insert(id.to_string());
    });
}

/// The item of a `"live|<folder>|<item>"` id (`LiveItemCard.tsx:37-39`).
pub fn item_of(fixture: &LiveFixture, id: &str) -> Option<(String, LiveItem)> {
    let mut parts = id.split('|').skip(1);
    let folder = parts.next().unwrap_or("");
    let item = parts.next().unwrap_or("");
    fixture
        .items
        .iter()
        .find(|(f, i)| f == folder && i.id == item)
        .cloned()
}

// ---- seed --------------------------------------------------------------------------------------------------------

fn color(value: &str) -> Color {
    rune::color::hex(value).expect("static colour")
}

fn person(name: &str, email: &str) -> Attendee {
    Attendee {
        name: name.into(),
        email: email.into(),
        me: false,
    }
}

/// Today's events of the seed, placed around `now`.
pub fn seed_events(now: f64) -> Vec<CalendarEvent> {
    let day = start_of_day(now);
    let minute = |at: f64| (at / MINUTE).floor() * MINUTE;
    let event = |id: &str, title: &str, start: f64, minutes: f64, tint: &str| CalendarEvent {
        occurrence: format!("{id}@{}", start as i64),
        calendar_id: "work".into(),
        title: title.into(),
        start,
        end: start + minutes * MINUTE,
        all_day: false,
        cancelled: false,
        declined: false,
        color: color(tint),
        url: None,
        location: None,
        notes: None,
        attendees: Vec::new(),
    };
    let me = Attendee {
        name: "You".into(),
        email: "you@example.com".into(),
        me: true,
    };
    let mut standup = event(
        "standup",
        "Daily stand-up",
        minute(now + 4.0 * MINUTE),
        15.0,
        "#4F8EF7",
    );
    standup.url = Some("https://meet.google.com/abc-defg-hij".into());
    standup.notes = Some(
        "Agenda: https://docs.example.com/standup and the board https://linear.app/ria/board."
            .into(),
    );
    standup.attendees = vec![
        me.clone(),
        person("Ana Ruiz", "ana@example.com"),
        person("Ben Okafor", "ben@example.com"),
        person("", "chen.li@example.com"),
        person("Dana Fox", "dana@example.com"),
        person("Eli Park", "eli@example.com"),
    ];
    let mut review = event(
        "review",
        "Design review",
        minute(now + 95.0 * MINUTE),
        45.0,
        "#E5484D",
    );
    review.location = Some("https://zoom.us/j/123456789".into());
    review.attendees = vec![me.clone(), person("Ana Ruiz", "ana@example.com")];
    let mut focus = event("focus", "", minute(now + 3.0 * HOUR), 60.0, "#30A46C");
    focus.attendees = vec![me];
    let mut done = event(
        "early",
        "Breakfast sync",
        minute(now - 2.0 * HOUR),
        30.0,
        "#8E4EC6",
    );
    done.end = done.end.min(now - MINUTE);
    let mut cancelled = event(
        "cancelled",
        "Cancelled one-on-one",
        minute(now + HOUR),
        30.0,
        "#F76B15",
    );
    cancelled.cancelled = true;
    let mut declined = event(
        "declined",
        "Declined all-hands",
        minute(now + 2.0 * HOUR),
        60.0,
        "#F76B15",
    );
    declined.declined = true;
    let mut holiday = event("holiday", "Team offsite week", day, 24.0 * 60.0, "#12A594");
    holiday.all_day = true;
    let mut tomorrow = event(
        "tomorrow",
        "Planning",
        day + DAY + 10.0 * HOUR,
        60.0,
        "#4F8EF7",
    );
    tomorrow.calendar_id = "home".into();
    vec![
        standup, review, focus, done, cancelled, declined, holiday, tomorrow,
    ]
}

fn check(name: &str, state: CheckState, url: Option<&str>) -> PullRequestCheck {
    PullRequestCheck {
        name: name.into(),
        state,
        url: url.map(Into::into),
    }
}

fn seed_items(now: f64) -> Vec<(String, LiveItem)> {
    let pr = LiveItem {
        id: "pr-332".into(),
        source: LiveSourceId::Github,
        url: "https://github.com/i098/ria/pull/332".into(),
        title: "feat(ui): build calendar and live item cards in Rune".into(),
        subtitle: "i098/ria".into(),
        icon: None,
        updated_at: Number(now - 25.0 * MINUTE),
        section: Some(LiveItemSection::Review),
        pr: Some(PullRequestInfo {
            number: Number(332.0),
            repo: "i098/ria".into(),
            author: "mantra".into(),
            author_avatar: None,
            draft: true,
            head_ref: "fm/ria-ui-245".into(),
            base_ref: "main".into(),
            review: Some(PullRequestInfoReview::ChangesRequested),
            mergeable: PullRequestInfoMergeable::Conflicting,
            checks: vec![
                check("fmt", CheckState::Success, None),
                check("clippy", CheckState::Success, None),
                check("test (macos)", CheckState::Pending, None),
                check(
                    "test (linux)",
                    CheckState::Failure,
                    Some("https://github.com/i098/ria/actions/runs/1"),
                ),
                check(
                    "sentrux gate",
                    CheckState::Failure,
                    Some("https://github.com/i098/ria/actions/runs/2"),
                ),
                check("headers", CheckState::Failure, None),
                check(
                    "cargo deny",
                    CheckState::Failure,
                    Some("https://github.com/i098/ria/actions/runs/3"),
                ),
                check("bundle", CheckState::Queued, None),
            ],
            comments: Number(4.0),
            unresolved_threads: Number(2.0),
            additions: Number(1284.0),
            deletions: Number(36.0),
            changed_files: Number(8.0),
            stack: None,
        }),
        doc: None,
    };
    let doc = LiveItem {
        id: "doc-roadmap".into(),
        source: LiveSourceId::Notion,
        url: "https://www.notion.so/ria/Roadmap".into(),
        title: "Ria roadmap: UI first".into(),
        subtitle: "Engineering".into(),
        icon: Some("doc.text".into()),
        updated_at: Number(now - 3.0 * HOUR),
        section: None,
        pr: None,
        doc: Some(DocumentInfo {
            kind: "Page".into(),
            edited_by: Some("Ana Ruiz".into()),
            place: Some("Engineering › Plans".into()),
        }),
    };
    vec![("prs".into(), pr), ("docs".into(), doc)]
}

fn seed() -> LiveFixture {
    let now = system_now();
    let events = seed_events(now);
    let alert = events.first().cloned();
    LiveFixture {
        skew: 0.0,
        calendar: CalendarData {
            access: CalendarAccess::Fixture,
            calendars: vec![
                CalendarInfo {
                    id: "work".into(),
                    title: "Work".into(),
                },
                CalendarInfo {
                    id: "home".into(),
                    title: "Home".into(),
                },
            ],
            events,
            loading: false,
            error: None,
            last_fetch: Some(now),
            requesting: false,
            request_error: None,
        },
        settings: CalendarSettings {
            alert_lead: "1".into(),
            show_preview: true,
            show_time_to_next: true,
            countdown_lead: Number(60.0),
            ..CalendarSettings::default()
        },
        dismissed_now: BTreeMap::new(),
        meeting_groups: vec![MeetingGroup {
            group_id: "group-1".into(),
            call_tab_id: "tab-call".into(),
            occurrence: None,
            title: "Daily stand-up".into(),
            start: Some(Number(now - 10.0 * MINUTE)),
            end: Some(Number(now + 6.0 * MINUTE + 30_000.0)),
            ended_at: None,
        }],
        alert,
        window: AlertWindow {
            focused: true,
            width: 1200.0,
            sidebar_shown: true,
            sidebar_right: false,
            sidebar_width: 240.0,
            calendar_tab: Some("tab-calendar".into()),
            calendar_row: Some(Anchor {
                x: Number(12.0),
                y: Number(96.0),
                width: Number(216.0),
                height: Number(36.0),
            }),
        },
        items: seed_items(now),
        hover: None,
        show_all: BTreeSet::new(),
        log: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: f64, minutes: f64) -> CalendarEvent {
        let mut e = seed_events(0.0)[0].clone();
        e.occurrence = format!("e{start}");
        e.start = start;
        e.end = start + minutes * MINUTE;
        e
    }

    #[test]
    fn the_badge_counts_down_inside_the_lead_and_says_now_once_started() {
        let none = BTreeMap::new();
        let events = [at(30.0 * MINUTE, 30.0)];
        assert_eq!(
            badge_text(&events, 0.0, 60.0, &none).as_deref(),
            Some("30m")
        );
        assert_eq!(
            badge_text(&events, 0.0, 15.0, &none),
            None,
            "outside the lead"
        );
        assert_eq!(
            badge_text(&events, 31.0 * MINUTE, 60.0, &none).as_deref(),
            Some("Now")
        );
        let far = [at(90.0 * MINUTE, 30.0)];
        assert_eq!(badge_text(&far, 0.0, 120.0, &none).as_deref(), Some("1h"));
        let dismissed = BTreeMap::from([(events[0].occurrence.clone(), events[0].end)]);
        assert_eq!(badge_text(&events, 31.0 * MINUTE, 60.0, &dismissed), None);
    }

    #[test]
    fn relative_and_remaining_times_read_as_ardia_writes_them() {
        assert_eq!(relative_time(0.0, 0.0), "Now");
        assert_eq!(relative_time(5.0 * MINUTE, 0.0), "in 5 min");
        assert_eq!(relative_time(0.0, 75.0 * MINUTE), "1 hr 15 min ago");
        assert_eq!(relative_time(120.0 * MINUTE, 0.0), "in 2 hr");
        assert_eq!(time_remaining(90.0 * MINUTE, 0.0), "1 hr 30 min left");
        assert_eq!(time_remaining(MINUTE + 1.0, 0.0), "2 min left");
        assert_eq!(time_remaining(0.0, 1.0), "Ending now");
    }

    #[test]
    fn join_and_related_links_split_the_invitation() {
        let mut e = at(0.0, 30.0);
        e.url = None;
        e.location = Some("Room 4, https://zoom.us/j/987654321.".into());
        e.notes = Some(
            "Docs https://docs.example.com/a, help https://support.google.com/x and https://meet.google.com/abc-defg-hij"
                .into(),
        );
        let join = join_link(&e).unwrap();
        assert_eq!(join.provider, MeetingProvider::Zoom);
        assert_eq!(join.url, "https://zoom.us/j/987654321");
        assert_eq!(related_links(&e), ["https://docs.example.com/a"]);
        assert_eq!(meeting_of("https://meet.google.com/abcd-efg"), None);
        assert_eq!(
            meeting_of("https://teams.microsoft.com/l/meetup-join/19%3a"),
            Some(MeetingProvider::Teams)
        );
        assert!(is_calendar_url(
            "https://calendar.google.com/calendar/u/0/r"
        ));
        assert!(!is_calendar_url(
            "https://teams.microsoft.com/l/meetup-join/1"
        ));
    }

    #[test]
    fn checks_summarize_by_the_worst_state() {
        let c = |s| check("c", s, None);
        assert_eq!(summarize_checks(&[]), None);
        let tone = |checks: &[PullRequestCheck]| summarize_checks(checks).map(|s| (s.tone, s.text));
        assert_eq!(
            tone(&[
                c(CheckState::Success),
                c(CheckState::Failure),
                c(CheckState::Failure)
            ]),
            Some((CheckTone::Failure, "2 checks are failing".into()))
        );
        assert_eq!(
            tone(&[c(CheckState::Queued), c(CheckState::Neutral)]),
            Some((CheckTone::Pending, "Checks are queued".into()))
        );
        assert_eq!(
            tone(&[c(CheckState::Queued), c(CheckState::Success)]),
            Some((
                CheckTone::Pending,
                "Some checks haven't completed yet".into()
            ))
        );
        assert_eq!(
            tone(&[c(CheckState::Neutral)]).unwrap().0,
            CheckTone::Success
        );
    }

    #[test]
    fn attendee_labels_name_the_others() {
        let mut e = at(0.0, 30.0);
        e.attendees = vec![
            Attendee {
                name: "You".into(),
                email: "me@x".into(),
                me: true,
            },
            person("Ana", "a@x"),
            person("", "bo@x"),
            person("Cy", "c@x"),
        ];
        assert_eq!(attendees_label(&e), "Ana, bo and 1 more");
        assert_eq!(guests_label(&e), "4 guests");
    }

    #[test]
    fn dates_and_times_format_in_en_us() {
        // 2026-11-29 is a Sunday.
        let noonish = 1_795_957_500_000.0;
        let wall = local(noonish);
        let shift = noonish - wall;
        assert_eq!(short_date(1_795_910_400_000.0 + shift), "Sun, Nov 29");
        assert_eq!(clock_time(1_795_910_400_000.0 + shift), "12:00 AM");
        assert_eq!(
            clock_time(1_795_910_400_000.0 + shift + 13.0 * HOUR + 5.0 * MINUTE),
            "1:05 PM"
        );
        assert_eq!(parse_offset("-0530"), Some(-(5.0 * HOUR + 30.0 * MINUTE)));
    }
}
