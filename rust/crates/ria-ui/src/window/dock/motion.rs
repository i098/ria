// Ported from ardia apps/browser/src/components/window/dockMotion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The pure motion of the sidebar dock (`dockMotion.ts:36-126`) and its timings (`tokens.ts:94-99`): the dock
//! states, the move a toggle makes, the edge strip and its arming, and the peek span.
//!
//! Changes from Ardia:
//! - `easeOutCubic`, `easeInOutCubic`, `springAt`, `cubicBezier` and `slideAt` sample a curve for the telemetry
//!   of Ardia's native slide; Rune runs the tween itself, so they are not ported. The timings are Rune [`Anim`]s.
//! - The header tools (`headerToggleXFor`, `navButtonsFitting`) belong to the toolbar issue and are not here.
//! - `easeInOutCubic` becomes its CSS bezier `(0.65, 0, 0.35, 1)`, because a Rune tween takes a CSS curve.

use rune::{Anim, AnimExt, Curve};

use crate::ui::motion::motion::Ease;
use crate::ui::motion::{curve, duration};
use crate::ui::theme::layout;

/// `DOCK_SLIDE_CURVE` and `DOCK_SLIDE` (`tokens.ts:94-95`): the dock slides 200 ms on this bezier (A-058).
pub const DOCK_SLIDE_CURVE: Ease = Ease::Bezier(0.42, 0.0, 0.58, 1.0);
pub const DOCK_SLIDE_MS: f32 = 200.0;
/// `PEEK_IN_MS` (`tokens.ts:97`): the peek slides out from the edge (A-060).
pub const PEEK_IN_MS: f32 = duration::BASE;
/// `ARC_PEEK_OUT_MS` (`tokens.ts:98`): the peek goes back with the address bar in the sidebar (A-059).
pub const ARC_PEEK_OUT_MS: f32 = 150.0;
/// `ARC_HIDE_MS` (`tokens.ts:99`): the dock hides with the address bar in the sidebar (A-059).
pub const ARC_HIDE_MS: f32 = duration::FAST;
/// `SLIDE_MS` (`usePeek.ts:10`): the peek goes back without the address bar in the sidebar (A-061).
pub const PEEK_OUT_MS: f32 = duration::BASE;
/// `easeInOutCubic` (`dockMotion.ts:7`) as its CSS bezier.
const IN_OUT_CUBIC: Ease = Ease::Bezier(0.65, 0.0, 0.35, 1.0);

pub const PEEK_EDGE_STRIP: f32 = 3.0;
pub const TAB_DRAG_EDGE_STRIP: f32 = 8.0;
pub const PEEK_HOLD_SLACK: f32 = 40.0;
/// `PEEK_CLOSE_DELAY_MS` (`dockMotion.ts:73`).
pub const PEEK_CLOSE_DELAY_MS: f32 = 200.0;
pub const PEEK_BLEED: f32 = 16.0;
/// How far the peek starts inside the edge (`SidebarDock.tsx:297`: `-12 * outward`).
pub const PEEK_START: f32 = 12.0;

/// The tween of a dock move (`SidebarDock.tsx:89-91`).
pub fn dock_anim(arc_hide: bool) -> Anim {
    if arc_hide {
        curve::ENTER.tween(ARC_HIDE_MS).into()
    } else {
        DOCK_SLIDE_CURVE.tween(DOCK_SLIDE_MS).into()
    }
}

/// The tween of the peek slide (`usePeek.ts:28-34`): in on `easeOutCubic`, out on `easeInOutCubic` with the
/// address bar in the sidebar, else on `curve.enter`. A slide out waits `delay_ms` first (the close timer).
pub fn peek_anim(out: bool, arc: bool, delay_ms: f32) -> Anim {
    let tween = if out {
        curve::ENTER.tween(PEEK_IN_MS)
    } else if arc {
        IN_OUT_CUBIC.tween(ARC_PEEK_OUT_MS)
    } else {
        curve::ENTER.tween(PEEK_OUT_MS)
    };
    Anim::new(tween).delay(delay_ms / 1000.0)
}

/// The length of a peek slide back to the edge.
pub fn peek_out_ms(arc: bool) -> f32 {
    if arc { ARC_PEEK_OUT_MS } else { PEEK_OUT_MS }
}

/// An instant move: a jump, or a layer that must not travel.
pub fn jump() -> Anim {
    Anim::new(Curve::Instant)
}

/// `sidebarCardGap` (`dockMotion.ts:36`).
pub fn sidebar_card_gap(inset: f32) -> f32 {
    (inset - layout::SIDEBAR_INSET).max(0.0)
}

/// `dockedCardInset` (`dockMotion.ts:38`): the card edge while the dock is open.
pub fn docked_card_inset(sidebar_width: f32, inset: f32) -> f32 {
    sidebar_width + sidebar_card_gap(inset)
}

/// `cardInsetAt` (`dockMotion.ts:40`): the card edge at dock value `dock`.
pub fn card_inset_at(dock: f32, sidebar_width: f32, inset: f32) -> f32 {
    inset + (docked_card_inset(sidebar_width, inset) - inset) * dock
}

/// `peekBleed` (`dockMotion.ts:76`).
pub fn peek_bleed(peek_left: f32) -> f32 {
    if peek_left > 0.0 { 0.0 } else { PEEK_BLEED }
}

/// `DockState` (`dockMotion.ts:78`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockState {
    Fullscreen,
    Docked,
    Peeking,
    Leaving,
    Hiding,
    Away,
}

/// `DockInput` (`dockMotion.ts:79`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DockInput {
    pub open: bool,
    pub fullscreen: bool,
    pub moving: bool,
    pub peek_live: bool,
    pub peek_leaving: bool,
}

/// `dockState` (`dockMotion.ts:81-86`).
pub fn dock_state(i: DockInput) -> DockState {
    if i.peek_live && (i.fullscreen || !i.open) {
        return if i.peek_leaving {
            DockState::Leaving
        } else {
            DockState::Peeking
        };
    }
    if i.fullscreen {
        DockState::Fullscreen
    } else if i.open {
        DockState::Docked
    } else if i.moving {
        DockState::Hiding
    } else {
        DockState::Away
    }
}

/// `peekOnScreen` (`dockMotion.ts:88`).
pub fn peek_on_screen(state: DockState) -> bool {
    matches!(state, DockState::Peeking | DockState::Leaving)
}

/// What the dock shows as (`shownAs`, `dockMotion.ts:90`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownAs {
    Dock,
    Peek,
    Away,
    Fullscreen,
}

/// `shownAs` (`dockMotion.ts:90`): a peek on screen is `Peek`, a hiding dock is `Away`.
pub fn shown_as(state: DockState) -> ShownAs {
    match state {
        DockState::Peeking | DockState::Leaving => ShownAs::Peek,
        DockState::Hiding | DockState::Away => ShownAs::Away,
        DockState::Docked => ShownAs::Dock,
        DockState::Fullscreen => ShownAs::Fullscreen,
    }
}

/// `watchesEdge` (`dockMotion.ts:92`).
pub fn watches_edge(state: DockState, moving: bool) -> bool {
    (peek_on_screen(state) || matches!(state, DockState::Away | DockState::Fullscreen)) && !moving
}

/// `atRevealEdge` (`dockMotion.ts:94`).
pub fn at_reveal_edge(x: f32, right: bool, window_width: f32, band: f32) -> bool {
    if right {
        x >= window_width - band
    } else {
        x < band
    }
}

/// `edgeEventReveals` (`dockMotion.ts:96-97`).
pub fn edge_event_reveals(
    state: DockState,
    x: f32,
    right: bool,
    window_width: f32,
    band: f32,
) -> bool {
    state == DockState::Peeking || at_reveal_edge(x, right, window_width, band)
}

/// `EdgeSource` (`dockMotion.ts:99`): the edge strip of the dock, or the native edge watch of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeSource {
    Strip,
    Native,
}

/// `EdgeArm` (`dockMotion.ts:100`): the edge reveals only once per arrival of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeArm {
    pub armed: bool,
    pub strip: bool,
    pub native: bool,
}

pub const EDGE_ARMED: EdgeArm = EdgeArm {
    armed: true,
    strip: false,
    native: false,
};
pub const EDGE_DISARMED: EdgeArm = EdgeArm {
    armed: false,
    strip: false,
    native: false,
};

/// `edgeSeen` (`dockMotion.ts:104-107`): the pointer left both edges, so the next arrival may reveal again.
pub fn edge_seen(arm: EdgeArm, source: EdgeSource, over: bool) -> EdgeArm {
    let mut next = arm;
    match source {
        EdgeSource::Strip => next.strip = over,
        EdgeSource::Native => next.native = over,
    }
    if next.strip || next.native {
        next
    } else {
        EdgeArm {
            armed: true,
            ..next
        }
    }
}

/// `edgeClosed` (`dockMotion.ts:109`): a peek that closes with the pointer still at the edge stays disarmed.
pub fn edge_closed(arm: EdgeArm) -> EdgeArm {
    EdgeArm {
        armed: !arm.strip && !arm.native,
        ..arm
    }
}

/// `peekHoldWidth` (`dockMotion.ts:111`).
pub fn peek_hold_width(sidebar_width: f32, peek_left: f32) -> f32 {
    peek_left + sidebar_width + PEEK_HOLD_SLACK
}

/// `peekSpan` (`dockMotion.ts:113-114`): the x range of the window the peek covers.
pub fn peek_span(sidebar_width: f32, right: bool, window_width: f32, peek_left: f32) -> [f32; 2] {
    if right {
        [window_width - peek_left - sidebar_width, f32::INFINITY]
    } else {
        [f32::NEG_INFINITY, peek_left + sidebar_width]
    }
}

/// `edgeWatchWidth` (`dockMotion.ts:116-117`): how wide the native edge watch is.
pub fn edge_watch_width(peeking: bool, dragging_tab: bool, hold_width: f32, inset: f32) -> f32 {
    if peeking {
        hold_width
    } else if dragging_tab {
        TAB_DRAG_EDGE_STRIP
    } else if edge_strip_over_page(inset) {
        PEEK_EDGE_STRIP
    } else {
        0.0
    }
}

/// `edgeStripOverPage` (`dockMotion.ts:119`): with a thin card inset the strip would cover the page, so the
/// native watch takes the edge instead.
pub fn edge_strip_over_page(inset: f32) -> bool {
    inset < PEEK_EDGE_STRIP
}

/// `DockMove` (`dockMotion.ts:121`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockMove {
    Jump,
    ArcHide,
    Slide,
}

/// `dockMove` (`dockMotion.ts:123-126`).
pub fn dock_move(open: bool, animated: bool, arc: bool, peek_out: bool) -> DockMove {
    if !animated || (arc && open && peek_out) {
        DockMove::Jump
    } else if arc && !open {
        DockMove::ArcHide
    } else {
        DockMove::Slide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peek_shows_over_a_closed_or_full_screen_dock_only() {
        let base = DockInput {
            peek_live: true,
            ..DockInput::default()
        };
        assert_eq!(dock_state(base), DockState::Peeking);
        let leaving = DockInput {
            peek_leaving: true,
            ..base
        };
        assert_eq!(dock_state(leaving), DockState::Leaving);
        let open = DockInput { open: true, ..base };
        assert_eq!(dock_state(open), DockState::Docked);
        let full = DockInput {
            open: true,
            fullscreen: true,
            ..base
        };
        assert_eq!(dock_state(full), DockState::Peeking);
        let hiding = DockInput {
            moving: true,
            ..DockInput::default()
        };
        assert_eq!(dock_state(hiding), DockState::Hiding);
        assert_eq!(shown_as(DockState::Hiding), ShownAs::Away);
        assert!(!watches_edge(DockState::Away, true));
        assert!(watches_edge(DockState::Fullscreen, false));
    }

    #[test]
    fn the_edge_rearms_only_after_the_pointer_leaves_both_watches() {
        let arm = edge_seen(EDGE_DISARMED, EdgeSource::Strip, true);
        assert!(!arm.armed);
        let arm = edge_seen(arm, EdgeSource::Native, true);
        let arm = edge_seen(arm, EdgeSource::Strip, false);
        assert!(!arm.armed);
        let arm = edge_seen(arm, EdgeSource::Native, false);
        assert!(arm.armed);
        let held = edge_closed(EdgeArm {
            armed: true,
            strip: true,
            native: false,
        });
        assert!(!held.armed);
    }

    #[test]
    fn a_toggle_jumps_slides_or_hides_on_the_arc() {
        assert_eq!(dock_move(true, false, false, false), DockMove::Jump);
        assert_eq!(dock_move(true, true, true, true), DockMove::Jump);
        assert_eq!(dock_move(false, true, true, false), DockMove::ArcHide);
        assert_eq!(dock_move(true, true, true, false), DockMove::Slide);
        assert_eq!(dock_move(false, true, false, true), DockMove::Slide);
    }

    #[test]
    fn the_card_edge_and_the_edge_watch_follow_the_inset() {
        assert_eq!(card_inset_at(0.0, 190.0, 9.0), 9.0);
        assert_eq!(card_inset_at(1.0, 190.0, 9.0), 190.0);
        assert_eq!(card_inset_at(1.0, 190.0, 15.0), 196.0);
        assert_eq!(edge_watch_width(false, false, 240.0, 9.0), 0.0);
        assert_eq!(edge_watch_width(false, false, 240.0, 0.0), PEEK_EDGE_STRIP);
        assert_eq!(edge_watch_width(true, false, 240.0, 0.0), 240.0);
        assert_eq!(peek_span(190.0, true, 1000.0, 9.0), [801.0, f32::INFINITY]);
        assert_eq!(peek_bleed(0.0), PEEK_BLEED);
    }
}
