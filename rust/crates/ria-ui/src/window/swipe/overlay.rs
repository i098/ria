// Ported from ardia apps/browser/src/components/window/SwipeOverlay.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `NavigationOverlays`, `SwipeOverlay` and `DestinationList` (`SwipeOverlay.tsx:44-331`): the capsule that a
//! horizontal swipe over the page pulls in from the edge, its confirm, the history list that it opens into when the
//! swipe rests, and the navigation when the fingers lift.
//!
//! Changes from Ardia:
//! - Ardia drives a set of `Animated.Value`s; Ria keeps the state of the gesture in [`Shown`] and lets Rune spring
//!   the layout. A move that changes only the travel commits instantly, as Ardia's `setValue`; a confirm, a list
//!   and a selection spring.
//! - The dismiss keeps the faded capsule until the next gesture in place of unmounting it at the end of the fade.
//! - shortcut: Rune gives a screen no timer, so the history list presents on the first move after the swipe stayed
//!   confirmed for `LIST_IDLE_MS`, not after the fingers rest that long; upgrade when the host polls the screens.
//! - The telemetry of the list (`noteSwipeHistoryList`) and the dev handles are not ported.

use std::cell::RefCell;

use ria_state::tabs::{HistoryItem, HistoryItemOffset};
use rune::{
    Anim, AnimExt, Color, Cx, El, Spring, SpringPair, SystemMaterial, Transition, Tx, WheelEvent,
    col, el, row,
};

use crate::favicon::{FaviconProps, Look, PlaceholderFavicons, favicon, new_tab_icon};
use crate::host::Host;
use crate::ui::floating::Panel;
use crate::ui::motion::springs;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::tokens::ShadowLevel;
use crate::ui::theme::{RadiusName, WeightName, concentric, radius, space, use_theme};
use crate::window::card::tokens::{
    Motion, SWIPE_MOTION, SWIPE_PILL_SPRING, swipe_confirmed_wash, window_colors,
};

use super::close::{swipe_close, use_swipe_close};
use super::history_popover::history_popover;
use super::motion::{
    CAPSULE_INSET, CAPSULE_SIZE, CAPSULE_SIZE_CONFIRMED, LIST_FOLD_PROGRESS, LIST_ROW,
    capsule_offset, list_selection, swipe_progress,
};
use super::state::{Haptic, with_store, with_store_mut};
use super::{Direction, Phase, SwipeEvent, Tracker, can_swipe};

const ICON: f32 = 28.0;
const ICON_CONFIRMED: f32 = 34.0;
const LIST_WIDTH: f32 = 200.0;
const LIST_PAD: f32 = space::M;
const LIST_IDLE_MS: f64 = 300.0;
/// `navigate` then `dismiss(120)` of a `swipe` phase.
const SWIPE_DISMISS_DELAY_MS: f32 = 120.0;
/// The key of the swipe area, whose layout is the size of the pane.
const AREA_KEY: &str = "swipe-area";
/// The pane height before the first layout.
const FALLBACK_HEIGHT: f32 = 600.0;

/// `SHADOWS.swipe` (`window/tokens.ts`).
const SWIPE_SHADOW: ShadowLevel = ShadowLevel {
    color: Color::BLACK,
    opacity: Some((0.25, 0.2)),
    panel_share: None,
    radius: 8.0,
    offset: [0.0, 2.0],
};

/// The capsule while it shows (`Shown` and the gesture record `g` of `SwipeOverlay.tsx:54-76`).
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub direction: Direction,
    pub confirmed: bool,
    /// The clock of the confirm, in seconds.
    pub confirmed_at: f64,
    /// The history behind or ahead of the page (`g.items`).
    pub items: Vec<HistoryItem>,
    pub list: Option<Vec<HistoryItem>>,
    /// The vertical travel when the list showed.
    pub list_y: f32,
    pub selected: usize,
    pub nudge: f32,
    pub progress: f32,
    /// A flick puts the capsule at the inset whatever its travel.
    pub at_inset: bool,
    /// The capsule fades out after this delay in ms.
    pub dismissed: Option<f32>,
}

impl Shown {
    fn new(direction: Direction, items: Vec<HistoryItem>) -> Shown {
        Shown {
            direction,
            confirmed: false,
            confirmed_at: 0.0,
            items,
            list: None,
            list_y: 0.0,
            selected: 0,
            nudge: 0.0,
            progress: 0.0,
            at_inset: false,
            dismissed: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Gesture {
    tracker: Tracker,
    /// The back swipe closes the pane (`closing`).
    closing: bool,
    shown: Option<Shown>,
    /// One per gesture: a new gesture builds a new capsule, not a spring from the faded one.
    id: u32,
}

/// The seed of a launch case (`RIA_SWIPE`): `capsule` mid-swipe, `confirmed`, or `list` with its second row
/// picked.
fn seed(case: &str) -> Gesture {
    let has = |flag: &str| case.split(',').any(|f| f.trim() == flag);
    let mut shown = Shown::new(
        Direction::Back,
        with_store(|s| s.history_items(Direction::Back)),
    );
    if has("capsule") {
        shown.progress = 0.6;
    } else if has("confirmed") {
        shown.progress = 1.1;
        shown.confirmed = true;
    } else if has("list") {
        shown.progress = 1.1;
        shown.confirmed = true;
        shown.list = Some(shown.items.iter().take(5).cloned().collect());
        shown.selected = 1;
    } else {
        return Gesture::default();
    }
    Gesture {
        shown: Some(shown),
        ..Gesture::default()
    }
}

thread_local! {
    static GESTURE: RefCell<Gesture> =
        RefCell::new(seed(&std::env::var("RIA_SWIPE").unwrap_or_default()));
}

fn rows_above_selected(count: usize, selected: usize) -> f32 {
    count.saturating_sub(1 + selected) as f32
}

/// `listTop`: the list sits so that its selected row is at the middle of the pane.
fn list_top(height: f32, count: usize, selected: usize) -> f32 {
    height / 2.0 - LIST_ROW / 2.0 - LIST_PAD - rows_above_selected(count, selected) * LIST_ROW
}

/// How many rows fit above the middle of a pane `height` tall (`presentList`).
fn list_fit(height: f32) -> usize {
    ((height / 2.0 + LIST_ROW / 2.0 - LIST_PAD - 8.0) / LIST_ROW)
        .floor()
        .max(2.0) as usize
}

fn haptic(h: Haptic) {
    with_store_mut(|s| s.haptic(h));
}

/// `navigate`: open the picked item, else go back or forward.
fn navigate(direction: Direction, item: Option<&HistoryItem>) {
    with_store_mut(|s| match (item, direction) {
        (Some(item), _) => s.go_to_history_item(item),
        (None, Direction::Back) => s.go_back(),
        (None, Direction::Forward) => s.go_forward(),
    });
}

/// `setConfirmed`: returns whether the confirm changed.
fn set_confirmed(s: &mut Shown, confirmed: bool, now: f64) -> bool {
    if s.confirmed == confirmed {
        return false;
    }
    s.confirmed = confirmed;
    s.confirmed_at = now;
    if confirmed {
        haptic(Haptic::LevelChange);
    }
    true
}

/// `presentList`: the history list replaces the icon when the confirmed swipe rests and two items or more wait.
fn present_list(s: &mut Shown, dy: f32, height: f32) -> bool {
    if s.list.is_some() || !s.confirmed || s.items.len() < 2 {
        return false;
    }
    s.list = Some(s.items.iter().take(list_fit(height)).cloned().collect());
    s.selected = 0;
    s.list_y = dy;
    haptic(Haptic::Generic);
    true
}

/// `select`: the vertical travel picks the row; returns whether the row changed.
fn select(s: &mut Shown, dy: f32) -> bool {
    let count = s.list.as_ref().map_or(0, Vec::len);
    let picked = list_selection(dy - s.list_y, count);
    s.nudge = picked.nudge;
    if picked.index == s.selected {
        return false;
    }
    s.selected = picked.index;
    haptic(Haptic::Alignment);
    true
}

/// `onSwipe` (`SwipeOverlay.tsx:187-218`). Returns whether the layout of the capsule changed in a way that springs.
fn on_swipe(g: &mut Gesture, e: &SwipeEvent, height: f32, now: f64) -> bool {
    if matches!(e.phase, Phase::Began | Phase::Swipe) {
        g.closing =
            use_swipe_close() && e.direction == Direction::Back && !with_store(|s| s.can_go_back());
    }
    if g.closing {
        swipe_close(e);
        return false;
    }
    if matches!(e.phase, Phase::Began | Phase::Swipe) {
        g.id = g.id.wrapping_add(1);
        g.shown = Some(Shown::new(
            e.direction,
            with_store(|s| s.history_items(e.direction)),
        ));
    }
    step(g, e, height, now, navigate)
}

/// The phases of `onSwipe` after the capsule is made: `navigate` runs the navigation of a flick or a confirmed lift.
fn step(
    g: &mut Gesture,
    e: &SwipeEvent,
    height: f32,
    now: f64,
    navigate: fn(Direction, Option<&HistoryItem>),
) -> bool {
    let Some(s) = g.shown.as_mut().filter(|s| s.dismissed.is_none()) else {
        return false;
    };
    match e.phase {
        Phase::Swipe => {
            s.at_inset = true;
            set_confirmed(s, true, now);
            navigate(e.direction, None);
            s.dismissed = Some(SWIPE_DISMISS_DELAY_MS);
            true
        }
        Phase::Cancelled => {
            s.dismissed = Some(0.0);
            true
        }
        Phase::Ended => {
            let target = s.list.as_ref().and_then(|l| l.get(s.selected)).cloned();
            if target.is_some() || s.confirmed {
                navigate(e.direction, target.as_ref());
            }
            s.dismissed = Some(0.0);
            true
        }
        Phase::Wheel => false,
        Phase::Began | Phase::Changed => on_move(s, e, height, now),
    }
}

/// The capsule of one browser window driven by the native swipe area over its page (issue #579), which the host
/// draws in the overlay layer above the native page.
///
/// Changes from Ardia: the host navigates the tab itself (`page_swipe`), so the capsule does not; and it gets no
/// history items, so it shows no history list.
#[derive(Clone, Debug, Default)]
pub struct NativeSwipe(Gesture);

impl NativeSwipe {
    /// One `onSwipe` event of the native area over a page `height` tall, at `now` seconds.
    pub fn step(&mut self, e: &SwipeEvent, height: f32, now: f64) {
        if matches!(e.phase, Phase::Began | Phase::Swipe) {
            self.0.id = self.0.id.wrapping_add(1);
            self.0.shown = Some(Shown::new(e.direction, Vec::new()));
        }
        step(&mut self.0, e, height, now, |_, _| {});
    }

    /// Whether a capsule shows, or fades after the fingers lifted.
    pub fn shown(&self) -> bool {
        self.0.shown.is_some()
    }

    /// Forget the capsule once it faded; a new gesture keeps its capsule.
    pub fn clear_faded(&mut self) {
        if self.0.shown.as_ref().is_some_and(|s| s.dismissed.is_some()) {
            self.0.shown = None;
        }
    }

    /// The capsule over a pane `size` big, while it shows.
    pub fn capsule(&self, size: [f32; 2]) -> Option<El> {
        let shown = self.0.shown.as_ref()?;
        Some(capsule(shown, self.0.id, size))
    }
}

/// A `began` or `changed` event: fold the list under its progress, select a row or confirm, and open the list
/// after the confirmed swipe rests.
fn on_move(s: &mut Shown, e: &SwipeEvent, height: f32, now: f64) -> bool {
    let progress = swipe_progress(e.distance);
    let mut springs = false;
    if s.list.is_some() && progress < LIST_FOLD_PROGRESS {
        // `foldList`.
        s.list = None;
        s.selected = 0;
        s.nudge = 0.0;
        springs = true;
    }
    springs |= if s.list.is_some() {
        select(s, e.dy)
    } else {
        set_confirmed(s, progress >= 1.0, now)
    };
    s.progress = progress;
    if s.confirmed && (now - s.confirmed_at) * 1000.0 >= LIST_IDLE_MS {
        springs |= present_list(s, e.dy, height);
    }
    springs
}

/// The wheel handler of the swipe area.
fn on_wheel(ev: &WheelEvent, size: [f32; 2], tx: &mut Tx) -> bool {
    let now = tx.clock();
    GESTURE.with(|g| {
        let g = &mut *g.borrow_mut();
        let closes = use_swipe_close();
        let can =
            |d: Direction| with_store(|s| can_swipe(s, d)) || (d == Direction::Back && closes);
        let Some(e) = g.tracker.step(ev, size[0], can, now) else {
            return false;
        };
        let springs = on_swipe(g, &e, size[1], now);
        if !springs && e.phase != Phase::Began {
            tx.instant();
        }
        true
    })
}

fn tween(m: Motion) -> Anim {
    Anim::new(m.ease.tween(m.ms)).delay(m.delay_ms / 1000.0)
}

/// `NavigationOverlays` (`SwipeOverlay.tsx:44-52`): the swipe overlay of the pane and the history popover under
/// the back or the forward button.
pub fn navigation_overlays<S: Host>(cx: &mut Cx<S>) -> El {
    let pane_width = cx.layout(AREA_KEY).map_or(0.0, |r| r[2]);
    el().key("navigation-overlays")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(swipe_overlay(cx))
        .children(history_popover::<S>(pane_width))
}

/// `SwipeOverlay` (`SwipeOverlay.tsx:56-287`): the swipe area over the pane and the capsule while it shows.
pub fn swipe_overlay<S: 'static>(cx: &mut Cx<S>) -> El {
    let size = cx
        .layout(AREA_KEY)
        .map_or([0.0, FALLBACK_HEIGHT], |r| [r[2], r[3]]);
    let area = el()
        .key(AREA_KEY)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_wheel(move |_: &mut S, ev: WheelEvent, tx: &mut Tx| on_wheel(&ev, size, tx));
    let (shown, id) = GESTURE.with(|g| {
        let g = g.borrow();
        (g.shown.clone(), g.id)
    });
    match shown {
        Some(shown) => area.child(capsule(&shown, id, size)),
        None => area,
    }
}

/// The frame of the capsule, or of the list it grew into: `[left, top, width, height]` and the corner radius.
fn capsule_frame(shown: &Shown, pane_width: f32, height: f32) -> ([f32; 4], f32) {
    let (width, tall, top, corner) = match &shown.list {
        Some(list) => (
            LIST_WIDTH,
            list.len() as f32 * LIST_ROW + LIST_PAD * 2.0,
            list_top(height, list.len(), shown.selected) + shown.nudge,
            radius(RadiusName::Sheet),
        ),
        None => {
            let s = if shown.confirmed {
                CAPSULE_SIZE_CONFIRMED
            } else {
                CAPSULE_SIZE
            };
            (s, s, height / 2.0 - s / 2.0, s / 2.0)
        }
    };
    let x = if shown.at_inset {
        CAPSULE_INSET
    } else {
        capsule_offset(shown.progress, width)
    };
    let left = if shown.direction == Direction::Back {
        x
    } else {
        pane_width - x - width
    };
    ([left, top, width, tall], corner)
}

/// The chevron, or the cross of a back swipe that closes the pane: half shown, full once confirmed, gone under
/// the list.
fn capsule_icon(shown: &Shown, color: Color) -> El {
    let back = shown.direction == Direction::Back;
    let icon = match (back, back && with_store(|s| s.back_closes_pane())) {
        (true, true) => "xmark",
        (true, false) => "chevron.left",
        (false, _) => "chevron.right",
    };
    let opacity = match (shown.list.is_some(), shown.confirmed) {
        (true, _) => 0.0,
        (false, true) => 1.0,
        (false, false) => 0.5,
    };
    let scale = if shown.confirmed {
        ICON_CONFIRMED / ICON
    } else {
        1.0
    };
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .opacity(opacity)
        .opacity_motion(tween(SWIPE_MOTION.confirm))
        .child(
            el().size(ICON + 6.0, ICON + 6.0)
                .center()
                .scale(scale)
                .scale_motion(springs::SNAPPY.anim())
                .child(symbol(icon, ICON, WeightName::Bold, color)),
        )
}

/// The capsule, or the list it grew into.
fn capsule(shown: &Shown, id: u32, [pane_width, height]: [f32; 2]) -> El {
    let theme = use_theme();
    let colors = window_colors(theme.dark);
    let back = shown.direction == Direction::Back;
    let listed = shown.list.is_some();
    let ([left, top, width, tall], corner) = capsule_frame(shown, pane_width, height);
    let mut clip = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(corner);
    if !theme.dark {
        clip = clip.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(swipe_confirmed_wash())
                .opacity(if shown.confirmed { 1.0 } else { 0.0 })
                .opacity_motion(tween(SWIPE_MOTION.confirm)),
        );
    }
    clip = clip.child(capsule_icon(shown, colors.swipe_chevron));
    if let Some(list) = &shown.list {
        clip = clip.child(destination_list(list, shown.selected, theme.dark));
    }
    let surface = Panel::new(corner)
        .fill(theme.popover_fill)
        .material(SystemMaterial::Popover)
        .shadow(SWIPE_SHADOW)
        .border(Some(colors.swipe_rim))
        .border_width(1.0)
        .build()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(clip);
    let dismiss = |m: Motion| {
        tween(Motion {
            delay_ms: shown.dismissed.unwrap_or(0.0),
            ..m
        })
    };
    let gone = shown.dismissed.is_some();
    let fade = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(if gone { 0.0 } else { 1.0 })
        .scale(if gone { 0.01 } else { 1.0 })
        .opacity_motion(dismiss(SWIPE_MOTION.dismiss))
        .scale_motion(dismiss(SWIPE_MOTION.dismiss))
        .child(surface);
    el().key(format!("swipe-capsule-{id}"))
        .role("status")
        .label(match (back, listed) {
            (_, true) => "History",
            (true, false) => "Back",
            (false, false) => "Forward",
        })
        .absolute(left, top)
        .size(width, tall)
        .motion(springs::SNAPPY.rune())
        .animate_layout()
        .inert()
        .child(fade)
}

/// `DestinationList` (`SwipeOverlay.tsx:289-329`): the rows, the oldest at the top, and the selection pill.
fn destination_list(items: &[HistoryItem], selected: usize, dark: bool) -> El {
    let theme = use_theme();
    let colors = window_colors(dark);
    let (response, damping) = SWIPE_PILL_SPRING;
    let pill_spring = Spring::from_response(response, damping);
    let appear = Spring::new(SWIPE_MOTION.list.ms / 1000.0, 0.0);
    let pill = el()
        .key("swipe-list-pill")
        .absolute(
            space::M,
            LIST_PAD + rows_above_selected(items.len(), selected) * LIST_ROW,
        )
        .size(LIST_WIDTH - 2.0 * space::M, LIST_ROW)
        .radius(concentric(radius(RadiusName::Sheet), space::M))
        .fill(colors.swipe_selection)
        .motion(pill_spring)
        .animate_layout();
    let looks = Look::of(dark);
    let favicons = PlaceholderFavicons::themed(dark);
    let rows = items.iter().enumerate().rev().map(|(i, item)| {
        let icon = match item.offset {
            HistoryItemOffset::String(_) => new_tab_icon(&looks, 16.0, 1.0),
            HistoryItemOffset::Number(_) => {
                let mut props = FaviconProps::new(item.url.clone());
                props.size = 16.0;
                favicon(&*favicons, &props)
            }
        };
        let tone = if i == selected {
            theme.text_primary
        } else {
            theme.text_secondary
        };
        row()
            .key(format!("swipe-row-{}", item.key))
            .h(LIST_ROW)
            .items_center()
            .px(space::XL)
            .gap(space::ML)
            .child(
                el().size(16.0, 16.0)
                    .clip_rounded(radius(RadiusName::Control))
                    .child(icon),
            )
            .child(
                el().grow(1.0)
                    .min_w(0.0)
                    .child(Text::new(item.title.clone()).color(tone).lines(1).build()),
            )
    });
    col()
        .key("swipe-list")
        .absolute(0.0, 0.0)
        .w(LIST_WIDTH)
        .py(LIST_PAD)
        .transition(
            Transition::opacity()
                .combined(Transition::scale(0.9))
                .springs(SpringPair::new(appear, appear)),
        )
        .child(pill)
        .children(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str) -> HistoryItem {
        HistoryItem {
            key: key.into(),
            ..HistoryItem::default()
        }
    }

    fn event(phase: Phase, distance: f32, dy: f32) -> SwipeEvent {
        SwipeEvent {
            phase,
            direction: Direction::Forward,
            distance,
            dx: -distance,
            dy,
            width: 800.0,
        }
    }

    #[test]
    fn crossing_the_limit_confirms_and_resting_confirmed_opens_the_list() {
        let mut g = Gesture::default();
        on_swipe(&mut g, &event(Phase::Began, 10.0, 0.0), 600.0, 0.0);
        let s = g.shown.as_mut().unwrap();
        s.items = vec![item("a"), item("b"), item("c")];
        assert!(!s.confirmed);
        on_swipe(&mut g, &event(Phase::Changed, 80.0, 0.0), 600.0, 0.1);
        assert!(g.shown.as_ref().unwrap().confirmed);
        assert!(g.shown.as_ref().unwrap().list.is_none());
        on_swipe(&mut g, &event(Phase::Changed, 82.0, 0.0), 600.0, 0.5);
        assert_eq!(
            g.shown.as_ref().unwrap().list.as_ref().map(Vec::len),
            Some(3)
        );
        // Vertical travel picks a row; folding under the fold progress restores the capsule.
        on_swipe(&mut g, &event(Phase::Changed, 82.0, 80.0), 600.0, 0.6);
        assert_eq!(g.shown.as_ref().unwrap().selected, 1);
        on_swipe(&mut g, &event(Phase::Changed, 40.0, 80.0), 600.0, 0.7);
        assert!(g.shown.as_ref().unwrap().list.is_none());
    }

    #[test]
    fn a_cancel_dismisses_at_once_and_a_flick_dismisses_after_the_delay() {
        let mut g = Gesture::default();
        on_swipe(&mut g, &event(Phase::Began, 10.0, 0.0), 600.0, 0.0);
        on_swipe(&mut g, &event(Phase::Cancelled, 0.0, 0.0), 600.0, 0.1);
        assert_eq!(g.shown.as_ref().unwrap().dismissed, Some(0.0));
        on_swipe(&mut g, &event(Phase::Swipe, 30.0, 0.0), 600.0, 0.2);
        let s = g.shown.as_ref().unwrap();
        assert!(s.confirmed && s.at_inset);
        assert_eq!(s.dismissed, Some(SWIPE_DISMISS_DELAY_MS));
    }

    #[test]
    fn the_list_sits_its_selected_row_at_the_middle() {
        let top = list_top(600.0, 3, 0);
        let selected_row = top + LIST_PAD + rows_above_selected(3, 0) * LIST_ROW;
        assert_eq!(selected_row + LIST_ROW / 2.0, 300.0);
        assert_eq!(list_fit(100.0), 2);
    }
}
