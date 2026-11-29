// Ported from ardia apps/browser/src/components/onboarding/PinnedTabsStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PinnedTabsStep`: the grid of apps to pin, suggested from history, beside a small window that shows them as
//! pinned tiles.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). [`pin_catalog`] is
//!   `PINNABLE_SITES` of `state/onboarding/sites.ts`, [`pin_suggestions`] stands for `useWindowHistory` of
//!   `state/history` and `pinnedHosts` of `state/onboarding/sites`, and [`set_picked_pins`] stands for `pinSites` and
//!   `confirmAnswer`: it records the selection and the picked-answer line, and opens no tab.
//! - `extras.pins` lives in this module per onboarding session, as the onboarding store is not ported yet.
//! - `suggested` is not a ref: the suggestion is computed again while the user has not chosen, which gives the same
//!   selection.
//! - The subtitle names Ria.
//! - `RIA_ONBOARDING_PINS` picks a sample selection: `empty`, `one` or `many`; unset, the step suggests from history.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ria_core::omnibox::omnibox::host_of;
use ria_state::shared::window_chrome::traffic_lights_drawn;
use rune::{Cx, El, col, el, row};

use crate::host::Host;
use crate::onboarding::frame::choice_card::ChoiceCard;
use crate::onboarding::frame::glass_backing::site_ring;
use crate::onboarding::frame::parts::{SelectTile, TileRole, close, colors};
use crate::onboarding::frame::site_logo::site_logo;
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::tokens::TRAFFIC_LIGHTS;
use crate::onboarding::frame::with_flow;
use crate::onboarding::preview_kit::tokens::hx;
use crate::ui::controls::button_kinds::HAIRLINE_X2;
use crate::ui::primitives::dot;
use crate::ui::theme::{RadiusName, capsule, ink, radius, space, use_theme};

/// `PinnableSite` (sites.ts:6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinnableSite {
    pub id: &'static str,
    pub title: &'static str,
    pub url: &'static str,
}

const fn site(id: &'static str, title: &'static str, url: &'static str) -> PinnableSite {
    PinnableSite { id, title, url }
}

/// `PINNABLE_SITES` (sites.ts:8-21); [`site_logo`] draws each icon from its URL.
static PINNABLE_SITES: [PinnableSite; 12] = [
    site("gmail", "Gmail", "https://mail.google.com/"),
    site("calendar", "Calendar", "https://calendar.google.com/"),
    site("slack", "Slack", "https://app.slack.com/"),
    site("notion", "Notion", "https://www.notion.so/"),
    site("figma", "Figma", "https://www.figma.com/"),
    site("github", "GitHub", "https://github.com/"),
    site("linear", "Linear", "https://linear.app/"),
    site("docs", "Docs", "https://docs.google.com/"),
    site("drive", "Drive", "https://drive.google.com/"),
    site("outlook", "Outlook", "https://outlook.office.com/mail/"),
    site("youtube", "YouTube", "https://www.youtube.com/"),
    site("spotify", "Spotify", "https://open.spotify.com/"),
];

/// The apps the step offers (`PINNABLE_SITES`).
pub fn pin_catalog() -> &'static [PinnableSite] {
    &PINNABLE_SITES
}

/// One history entry as `preselectedSites` reads it (`HistoryEntry.url`, `visits`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryVisit {
    pub url: &'static str,
    pub visits: u32,
}

/// What the step suggests from: the window's history and the hosts it has pinned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinSuggestions {
    pub history: Vec<HistoryVisit>,
    pub pinned_hosts: HashSet<String>,
}

/// The placeholder history and pins: Slack is pinned already, so GitHub, Gmail, Figma and Linear are suggested.
/// shortcut: sample data, read `state/history` and `pinnedHosts` of `state/onboarding/sites` when those stores land.
pub fn pin_suggestions() -> PinSuggestions {
    let visit = |url: &'static str, visits: u32| HistoryVisit { url, visits };
    PinSuggestions {
        history: vec![
            visit("https://github.com/i098/ria/pulls", 9),
            visit("https://github.com/notifications", 5),
            visit("https://mail.google.com/mail/u/0/#inbox", 9),
            visit("https://app.slack.com/client/T01", 12),
            visit("https://www.figma.com/files/recent", 6),
            visit("https://linear.app/ria/inbox", 5),
            visit("https://www.youtube.com/watch?v=1", 4),
            visit("https://news.ycombinator.com/", 8),
            visit("https://open.spotify.com/", 2),
        ],
        pinned_hosts: HashSet::from(["app.slack.com".to_owned()]),
    }
}

/// `preselectedSites` (sites.ts:33-46): up to four unpinned apps with three or more visits, most visited first.
pub fn preselected_sites(
    history: &[HistoryVisit],
    already_pinned: &HashSet<String>,
) -> Vec<&'static str> {
    let mut visits: HashMap<String, u32> = HashMap::new();
    for entry in history {
        let host = host_of(entry.url);
        if !host.is_empty() {
            *visits.entry(host).or_default() += entry.visits;
        }
    }
    let mut picks: Vec<(&'static str, u32)> = PINNABLE_SITES
        .iter()
        .map(|site| (site, host_of(site.url)))
        .filter(|(_, host)| !already_pinned.contains(host))
        .map(|(site, host)| (site.id, visits.get(&host).copied().unwrap_or(0)))
        .filter(|(_, visits)| *visits >= 3)
        .collect();
    picks.sort_by_key(|p| std::cmp::Reverse(p.1));
    picks.into_iter().take(4).map(|(id, _)| id).collect()
}

/// What Continue recorded: the apps and the picked-answer line (`pinSites`, `confirmAnswer("pins", …)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickedPins {
    pub sites: Vec<&'static str>,
    pub picked: Vec<String>,
}

/// The step's state for one onboarding session.
#[derive(Default)]
struct Pins {
    session: Option<u32>,
    /// `extras.pins`: `None` until the user toggles an app, `Some(vec![])` for an explicit empty selection.
    chosen: Option<Vec<&'static str>>,
    recorded: Option<PickedPins>,
}

thread_local! {
    static PINS: RefCell<Pins> = RefCell::new(Pins::default());
}

/// The sample selection of `RIA_ONBOARDING_PINS`.
fn sample() -> Option<Vec<&'static str>> {
    match std::env::var("RIA_ONBOARDING_PINS").as_deref() {
        Ok("empty") => Some(Vec::new()),
        Ok("one") => Some(vec!["github"]),
        Ok("many") => Some(vec![
            "gmail", "calendar", "slack", "notion", "figma", "github", "linear",
        ]),
        _ => None,
    }
}

/// Records the apps and the picked-answer line of Continue; it opens no tab.
/// shortcut: local record, call `pinSites` and `confirmAnswer` of `state/onboarding` when that store lands.
pub fn set_picked_pins(sites: Vec<&'static str>, picked: Vec<String>) {
    PINS.with_borrow_mut(|p| p.recorded = Some(PickedPins { sites, picked }));
}

/// What Continue recorded in this session.
pub fn picked_pins() -> Option<PickedPins> {
    PINS.with_borrow(|p| p.recorded.clone())
}

/// `selected` (PinnedTabsStep.tsx:16-22): the user's choice, else the suggestion from history.
fn selected(session: u32) -> Vec<&'static str> {
    PINS.with_borrow_mut(|p| {
        if p.session != Some(session) {
            *p = Pins {
                session: Some(session),
                chosen: sample(),
                recorded: None,
            };
        }
        p.chosen.clone()
    })
    .unwrap_or_else(|| {
        let s = pin_suggestions();
        preselected_sites(&s.history, &s.pinned_hosts)
    })
}

/// `toggle` (PinnedTabsStep.tsx:24-25).
fn toggle(id: &'static str) {
    let session = with_flow(|f| f.session());
    let mut next = selected(session);
    match next.iter().position(|x| *x == id) {
        Some(at) => {
            next.remove(at);
        }
        None => next.push(id),
    }
    PINS.with_borrow_mut(|p| p.chosen = Some(next));
}

/// The title of Continue (PinnedTabsStep.tsx:37).
fn continue_title(count: usize) -> String {
    match count {
        0 => "Continue".to_owned(),
        1 => "Pin 1 Tab".to_owned(),
        n => format!("Pin {n} Tabs"),
    }
}

/// The picked-answer line (PinnedTabsStep.tsx:29).
fn picked_line(count: usize) -> Vec<String> {
    match count {
        0 => Vec::new(),
        1 => vec!["1 app pinned".to_owned()],
        n => vec![format!("{n} apps pinned")],
    }
}

/// `PinnedTabsStep` (PinnedTabsStep.tsx:16-51).
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let session = with_flow(|f| f.session());
    let selected = selected(session);
    let grid = row().w_full().flex_wrap().gap(space::M).children(
        PINNABLE_SITES
            .iter()
            .map(|site| site_tile::<S>(site, selected.contains(&site.id))),
    );
    let preview = pinned_preview(&selected);
    let count = selected.len();
    let mut actions = StepActions::<S>::new(move |s: &mut S| {
        set_picked_pins(selected.clone(), picked_line(count));
        if !with_flow(|f| f.next()) {
            close(s);
        }
    });
    actions.continue_title = continue_title(count);
    actions.on_skip = Some(Rc::new(|s: &mut S| {
        if !with_flow(|f| f.skip()) {
            close(s);
        }
    }));
    let mut layout = StepLayout::new(
        "Keep your favorite apps handy",
        grid,
        actions.build(),
        preview,
    );
    layout.subtitle = Some("Pin the apps you use most. They stay put when you open Ria.".into());
    layout.build(cx)
}

/// `SiteTile` (PinnedTabsStep.tsx:53-64): an 80 × 70 checkbox tile, its logo dimmed until selected or hovered.
fn site_tile<S: Host>(site: &'static PinnableSite, selected: bool) -> El {
    let dark = use_theme().dark;
    let mut tile = SelectTile::new(format!("pins-site-{}", site.id), site.title, 70.0);
    tile.width = 80.0;
    tile.selected = selected;
    tile.role = TileRole::Checkbox;
    tile.ring = site_ring(site.url, dark, selected);
    let id = site.id;
    tile.build::<S>(
        move |hovered| {
            el().opacity(if selected || hovered { 1.0 } else { 0.7 })
                .child(site_logo(site.url, 22.0))
        },
        move |_| toggle(id),
    )
}

/// `PREVIEW` (PinnedTabsStep.tsx:66).
mod preview {
    pub const WIDTH: f32 = 236.0;
    pub const SCALE: f32 = 0.75;
    pub const COLUMNS: usize = 3;
    pub const TILE_HEIGHT: f32 = 40.0;
    pub const ROW: f32 = 22.0;
    pub const ROW_ICON: f32 = 12.0;
    pub const ROW_BAR: f32 = 6.0;
}
/// `LIGHT` (PinnedTabsStep.tsx:67).
const LIGHT: f32 = 12.0;
/// The widths of the three sample rows (PinnedTabsStep.tsx:104).
const SAMPLE_ROWS: [f32; 3] = [0.7, 0.5, 0.6];

/// The rows of the preview grid: enough for every app, two at least (PinnedTabsStep.tsx:72).
fn preview_rows(apps: usize) -> usize {
    apps.div_ceil(preview::COLUMNS).max(2)
}

/// `PinnedPreview` (PinnedTabsStep.tsx:69-113): the window buttons, the pinned tiles with dashed empty slots, the
/// separator and three sample rows.
fn pinned_preview(selected: &[&str]) -> El {
    use preview::*;
    let c = colors();
    let sites: Vec<&PinnableSite> = PINNABLE_SITES
        .iter()
        .filter(|s| selected.contains(&s.id))
        .collect();
    let tile_radius = radius(RadiusName::Chrome) * SCALE;
    let mut card = col().w(WIDTH).padding(space::XL).gap(space::L);
    if traffic_lights_drawn(None) {
        card = card.child(
            row().gap(space::M * SCALE).children(
                TRAFFIC_LIGHTS
                    .iter()
                    .map(|color| dot(LIGHT * SCALE, hx(color), None, None)),
            ),
        );
    }
    let grid = col()
        .w_full()
        .gap(space::S)
        .children((0..preview_rows(sites.len())).map(|r| {
            row()
                .w_full()
                .gap(space::S)
                .children((0..COLUMNS).map(|column| {
                    let slot = el().w(0.0).grow(1.0).h(TILE_HEIGHT);
                    let tile = match sites.get(r * COLUMNS + column) {
                        Some(site) => ChoiceCard::new(tile_radius)
                            .fill(c.button)
                            .border(None)
                            .build(el())
                            .child(site_logo(site.url, 18.0)),
                        None => ChoiceCard::new(tile_radius)
                            .dashed(true)
                            .fill(ink::CLEAR)
                            .build(el()),
                    };
                    slot.child(tile.w_full().h_full().center())
                }))
        }));
    card = card
        .child(grid)
        .child(el().w_full().h(HAIRLINE_X2).fill(c.separator))
        .children(SAMPLE_ROWS.iter().map(|w| {
            row()
                .w_full()
                .center_y()
                .gap(space::M)
                .h(ROW)
                .child(
                    el().size(ROW_ICON, ROW_ICON)
                        .radius(radius(RadiusName::Hair))
                        .fill(c.progress_track),
                )
                .child(
                    el().w_frac(*w)
                        .h(ROW_BAR)
                        .radius(capsule(ROW_BAR))
                        .fill(c.progress_track),
                )
        }));
    ChoiceCard::new(radius(RadiusName::Sheet))
        .plain(true)
        .build(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_skip_pinned_hosts_and_keep_the_four_most_visited() {
        let s = pin_suggestions();
        assert_eq!(
            preselected_sites(&s.history, &s.pinned_hosts),
            ["github", "gmail", "figma", "linear"]
        );
        let few = [HistoryVisit {
            url: "https://www.notion.so/a",
            visits: 2,
        }];
        assert!(preselected_sites(&few, &HashSet::new()).is_empty());
        assert_eq!(preview_rows(0), 2);
        assert_eq!(preview_rows(7), 3);
        assert_eq!(continue_title(2), "Pin 2 Tabs");
        assert_eq!(picked_line(1), ["1 app pinned"]);
    }
}
