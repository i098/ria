// Ported from ardia apps/browser/src/components/window/SidebarDock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The sidebar dock (`DockedLayout`, `SidebarDock`, `useSidebarDock`): the card inside the dock edge, the sidebar
//! that slides in and out with View > Auto-Hide Tabs (⌘S), the edge strip that reveals the peek, and the peek panel
//! over a closed dock. The route `WindowDock` (`RIA_OPEN=window-dock`) draws it.
//!
//! Changes from Ardia:
//! - Ardia drives one `Animated.Value` (the dock value) and interpolates the card edge, the card top and the sidebar
//!   shift from it. A Rune view sets where each part ends and the move animates it: the toggle commits on the dock
//!   tween ([`dock_anim`], `Tx::motion_curve`) or lands at once (a jump), and the sidebar shift and the peek layer
//!   carry the same tweens as `offset_motion`/`opacity_motion`.
//! - `moving` and the close slide of the peek are deadlines in the dock state.
//!   shortcut: a view reads them on its next build, so a part stays inert until the next event after the slide;
//!   clear them from a poll once the shell polls its screens.
//! - The native screen-edge watcher (`watchSidebarEdge`, `onWindowEvent`) has no Rune host yet: the edge strip and
//!   the hover of the peek panel reveal and hold the peek. The peek span, hold width and edge watch width are
//!   computed ([`DockSpan`]) for that watcher.
//! - The top tab strip (`topTabs`, `useTopStripLights`) belongs to issue #316; the dock draws the sidebar layout.
//! - The `sidebarSlide` kill switch is not read: Ria loads no switch cache into a view yet, and its default is on.
//! - The grain of `WindowBackdrop` is not drawn: the noise layer of the theme editor is private to that module.
//! - The telemetry notes (`noteSidebarPeek`, `noteSidebarSlide`, …) are not ported.

use std::cell::RefCell;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

use ria_state::browser::SidebarSide;
use ria_state::shared::window_layout::page_frame_of;
use rune::{Anim, Cursor, Cx, El, Key, KeyEvent, Tx, el, text};

use super::check::{self, Layer, Probe};
use super::empty_peek::{EmptyAction, EmptyPeek};
use super::lights::{SidebarLights, set_lights, sliding_center};
use super::motion::{
    ARC_HIDE_MS, DOCK_SLIDE_MS, DockInput, DockMove, DockState, EDGE_ARMED, EDGE_DISARMED, EdgeArm,
    EdgeSource, PEEK_EDGE_STRIP, PEEK_START, card_inset_at, dock_anim, dock_move, dock_state,
    edge_closed, edge_seen, edge_watch_width, jump, peek_bleed, peek_hold_width, peek_on_screen,
    peek_out_ms, peek_span,
};
use super::peek::Peek;
use super::state::{with_store, with_store_mut};
use crate::host::Host;
use crate::split_view::WINDOW_RADIUS;
use crate::ui::floating::Panel;
use crate::ui::motion::reduce_motion;
use crate::ui::theme::tokens::shadow;
use crate::ui::theme::use_theme;

/// The layout key of the dock; its size is the window width the peek and the lights count from.
const KEY: &str = "window-dock";

/// `ARC_LIGHTS_CENTER` (`state/windows/dockMotion.ts:17`): the lights with the address bar in the sidebar.
pub const ARC_LIGHTS_CENTER: [f32; 2] = [25.0, 24.0];

/// The state of the dock that Ardia keeps in refs and in `dockMotion` (`moving`, `peekLeaving`).
#[derive(Clone, Copy, Debug)]
struct DockUi {
    peek: Peek,
    empty: EmptyPeek,
    /// The `(empty, enabled)` that [`EmptyPeek::changed`] last saw, as the deps of its effect.
    empty_seen: Option<(bool, bool)>,
    arm: EdgeArm,
    /// The pointer is over the edge strip or the peek panel (`edgeOver`).
    edge_over: bool,
    /// The launch peek of `RIA_DOCK=peek` ran.
    launched: bool,
    /// The end of the dock move (`setDockMoving`).
    moving_until: Option<Instant>,
    /// The end of the close slide of the peek (`peekLeaving`).
    closing_until: Option<Instant>,
    /// The tween of the last dock move.
    dock_anim: Anim,
}

impl Default for DockUi {
    fn default() -> Self {
        DockUi {
            peek: Peek::default(),
            empty: EmptyPeek::default(),
            empty_seen: None,
            arm: EDGE_ARMED,
            edge_over: false,
            launched: false,
            moving_until: None,
            closing_until: None,
            dock_anim: jump(),
        }
    }
}

impl DockUi {
    fn moving(&self, now: Instant) -> bool {
        self.moving_until.is_some_and(|end| now < end)
    }

    fn closing(&self, now: Instant) -> bool {
        self.closing_until.is_some_and(|end| now < end)
    }

    /// `reveal`: the pointer reached the edge; an armed edge shows the peek.
    fn reveal(&mut self, enabled: bool, arc: bool) {
        self.empty.by_hand();
        if self.arm.armed && self.peek.show(enabled, arc).is_some() {
            self.closing_until = None;
        }
    }

    /// `hide` of the peek, with the close slide kept on screen until it ends; `closed` when it slides back.
    fn hide(&mut self, now: bool, arc: bool) {
        let held = self.edge_over || self.empty.held();
        if self.peek.hide(now, held, arc) {
            self.arm = edge_closed(self.arm);
            let delay = self.peek.anim.delay * 1000.0;
            self.closing_until = Some(after(delay + peek_out_ms(arc)));
        }
    }
}

thread_local! {
    static UI: RefCell<DockUi> = RefCell::new(DockUi::default());
}

fn with_ui<R>(f: impl FnOnce(&mut DockUi) -> R) -> R {
    UI.with(|ui| f(&mut ui.borrow_mut()))
}

fn after(ms: f32) -> Instant {
    Instant::now() + Duration::from_secs_f32(ms.max(0.0) / 1000.0)
}

/// What the dock reads from its store for one build or one handler.
#[derive(Clone, Copy, Debug)]
struct Inputs {
    open: bool,
    arc: bool,
    fullscreen: bool,
    width: f32,
    dragging: bool,
    right: bool,
    lights: [f32; 2],
    inset: f32,
    empty: bool,
    peek_at_launch: bool,
}

fn inputs() -> Inputs {
    with_store(|s| {
        let drag = s.drag_width();
        let arc = s.address_in_sidebar();
        Inputs {
            open: s.sidebar_open(),
            arc,
            fullscreen: s.window_full_screen() || s.page_full_screen(),
            width: drag.unwrap_or_else(|| s.shown_width()),
            dragging: drag.is_some(),
            right: s.side() == SidebarSide::Right,
            lights: if arc {
                ARC_LIGHTS_CENTER
            } else {
                s.lights_center()
            },
            inset: s.card_inset(),
            empty: s.empty_window(),
            peek_at_launch: s.peek_live(),
        }
    })
}

/// The peek can show: the dock is closed or the window is full screen, and the dock does not move (`usePeek`'s
/// `enabled`).
fn peek_enabled(i: &Inputs, moving: bool) -> bool {
    (!i.open || i.fullscreen) && !moving
}

/// `toggleSidebar` and the move of `useSidebarDock`: the dock slides, hides on the Arc timing, or jumps.
pub fn toggle(tx: &mut Tx) {
    with_store_mut(|s| s.toggle_sidebar());
    let i = inputs();
    with_ui(|ui| {
        // Reduce Motion that is unknown still animates: Rune itself lands every motion at once under Reduce Motion.
        let animated = !i.fullscreen && reduce_motion() != Some(true);
        let (anim, ms) = match dock_move(i.open, animated, i.arc, ui.peek.out) {
            DockMove::Jump => (jump(), None),
            DockMove::ArcHide => (dock_anim(true), Some(ARC_HIDE_MS)),
            DockMove::Slide => (dock_anim(false), Some(DOCK_SLIDE_MS)),
        };
        if ms.is_none() {
            tx.instant();
        } else {
            tx.motion_curve(anim);
        }
        ui.moving_until = ms.map(after);
        ui.dock_anim = anim;
        if i.open && !i.fullscreen {
            ui.peek.reset();
            ui.closing_until = None;
        }
        if !i.open {
            ui.arm = EDGE_DISARMED;
        }
    });
}

/// `chord`: ⌘S (Ctrl+S off macOS), the shortcut of View > Auto-Hide Tabs.
pub fn is_toggle_key(key: &KeyEvent) -> bool {
    let m = key.mods;
    let command = if cfg!(target_os = "macos") {
        m.cmd
    } else {
        m.ctrl
    };
    command && !m.shift && !m.alt && matches!(&key.key, Key::Text(t) if t.eq_ignore_ascii_case("s"))
}

/// The pointer entered or left the edge strip (`enterStrip`, `leaveStrip`).
fn edge_strip(over: bool) {
    let i = inputs();
    with_ui(|ui| {
        ui.arm = edge_seen(ui.arm, EdgeSource::Strip, over);
        ui.edge_over = over;
        if over {
            let moving = ui.moving(Instant::now());
            ui.reveal(peek_enabled(&i, moving), i.arc);
        }
    });
}

/// The pointer entered or left the peek panel: the panel holds the peek, as the hold width of the native watcher
/// does in Ardia; leaving it closes the peek after the close delay.
fn peek_hover(over: bool) {
    let i = inputs();
    with_ui(|ui| {
        ui.edge_over = over;
        if over {
            ui.peek.held_back = false;
        } else {
            ui.hide(false, i.arc);
        }
    });
}

/// The peek layer (`layerOpacity`, `layerShift`, `panelLayer`): opacity and shift along the sidebar's outward
/// direction. A resting peek counts its shift from the closed dock, which sits a sidebar width outside.
pub fn peek_layer(
    slide: f32,
    peeking: bool,
    resting: bool,
    arc: bool,
    width: f32,
    outward: f32,
) -> (f32, f32) {
    if !peeking {
        return (1.0, 0.0);
    }
    let opacity = if arc { 1.0 } else { slide };
    // `peekIn`: from `-PEEK_START` at the edge to the full width out.
    let shift = (-PEEK_START + (width + PEEK_START) * slide) * outward;
    let rest = if resting { -width * outward } else { 0.0 };
    (opacity, shift + rest)
}

/// The span of the peek and the widths the native edge watcher of the window reads (`setPeekShown`,
/// `watchSidebarEdge`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockSpan {
    pub span: [f32; 2],
    pub hold_width: f32,
    pub watch_width: f32,
}

/// The [`DockSpan`] of a dock `width` wide in a window `window_width` wide.
pub fn dock_span(
    width: f32,
    right: bool,
    window_width: f32,
    peek_left: f32,
    holding: bool,
    inset: f32,
) -> DockSpan {
    let hold_width = peek_hold_width(width, peek_left);
    DockSpan {
        span: peek_span(width, right, window_width, peek_left),
        hold_width,
        watch_width: edge_watch_width(holding, false, hold_width, inset),
    }
}

/// `left`, `right` of a pin on the side of the sidebar: `at` on that side, the other side free.
fn side_pin(e: El, right: bool, at: f32, top: f32, bottom: f32) -> El {
    if right {
        e.pin(None, Some(top), Some(at), Some(bottom))
    } else {
        e.pin(Some(at), Some(top), None, Some(bottom))
    }
}

/// The window of the route `WindowDock`: the card in the dock edge and the dock over it.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let i = inputs();
    let [window_width, _] = cx.layout_size(KEY).unwrap_or([1000.0, 700.0]);
    let frame = page_frame_of(f64::from(i.inset), WINDOW_RADIUS, None);
    let peek_at = frame.peek;
    let (peek_left, peek_top, peek_bottom, peek_radius) = (
        peek_at.left as f32,
        peek_at.top as f32,
        peek_at.bottom as f32,
        peek_at.radius as f32,
    );
    let now = Instant::now();
    let (ui, noted) = with_ui(|ui| {
        let moving = ui.moving(now);
        let enabled = !i.open && !moving && !i.fullscreen;
        let mut noted = false;
        // `useEmptyWindowPeek`: the effect runs when the empty window or the enabled flag changes.
        if ui.empty_seen != Some((i.empty, enabled)) {
            ui.empty_seen = Some((i.empty, enabled));
            ui.empty.enabled(enabled);
            match ui.empty.changed(i.empty, enabled) {
                EmptyAction::Show => {
                    ui.peek.show(true, i.arc);
                    noted = ui.empty.opened();
                }
                EmptyAction::Hide => ui.hide(false, i.arc),
                EmptyAction::Nothing => {}
            }
        }
        if i.peek_at_launch && !ui.launched {
            ui.launched = true;
            ui.peek.show(peek_enabled(&i, moving), i.arc);
        }
        (*ui, noted)
    });
    if noted {
        with_store_mut(|s| s.note_empty_window_peek());
    }
    let moving = ui.moving(now);
    let closing = ui.closing(now);
    let state = dock_state(DockInput {
        open: i.open,
        fullscreen: i.fullscreen,
        moving,
        peek_live: ui.peek.live || closing,
        peek_leaving: closing && !ui.peek.live,
    });
    let peeking = peek_on_screen(state);
    let holding = state == DockState::Peeking;
    let resting = peeking && (i.fullscreen || (!i.open && !moving));
    let outward = if i.right { -1.0 } else { 1.0 };
    let dock = if i.open && !i.fullscreen { 1.0 } else { 0.0 };

    set_lights(
        cx,
        sliding_center(
            &SidebarLights {
                width: i.width,
                peeking,
                fullscreen: i.fullscreen,
                lights: i.lights,
                right: i.right,
                peek_left,
                peek_top,
            },
            dock,
            ui.peek.slide,
        ),
        window_width,
    );

    // `DockedLayout`: the card edge is the card inset with the dock closed, the sidebar width and gap with it open.
    let edge = card_inset_at(dock, i.width, i.inset);
    let (left, right) = if i.right {
        (i.inset, edge)
    } else {
        (edge, i.inset)
    };
    let card = if i.fullscreen {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
    } else {
        el().pin(Some(left), Some(i.inset), Some(right), Some(i.inset))
    };
    let card = card.key("dock-card").child(
        Panel::new(frame.radius as f32)
            .build()
            .w_full()
            .h_full()
            .center()
            .child(
                text("View > Auto-Hide Tabs (⌘S) shows or hides the sidebar.")
                    .color(theme.roles.text_secondary),
            ),
    );

    // The edge strip: a closed dock reveals its peek when the pointer reaches the window edge.
    let strip = (!i.open && !i.fullscreen).then(|| {
        side_pin(el().key("dock-edge"), i.right, 0.0, 0.0, i.inset)
            .w(PEEK_EDGE_STRIP)
            .on_hover_change(|_: &mut S, over, _: &mut Tx| edge_strip(over))
    });

    let (opacity, shift) = peek_layer(ui.peek.slide, peeking, resting, i.arc, i.width, outward);
    check::note(Probe {
        peek: ui.peek,
        open: i.open,
        moving,
        fullscreen: i.fullscreen,
        layer: Layer {
            opacity,
            offset: shift,
        },
    });

    // The peek panel: the window tint with its vibrancy, in the rounded frame of the peek (`SidebarDock.tsx:352-372`).
    let bleed = peek_bleed(peek_left);
    let tint = theme.window_tint;
    let panel = {
        let (left, right) = if i.right {
            (0.0, -bleed)
        } else {
            (-bleed, 0.0)
        };
        let fill = el()
            .pin(Some(left), Some(0.0), Some(right), Some(0.0))
            .inert()
            .opacity(if peeking { 1.0 } else { 0.0 })
            .child(
                Panel::new(peek_radius)
                    .fill(tint[0])
                    .shadow(shadow::PEEK)
                    .build()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
            );
        if peeking {
            fill.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .clip_rounded(peek_radius)
                    .system_material(rune::SystemMaterial::Popover)
                    .linear_gradient(PI, [(0.0, tint[0]), (1.0, tint[1])]),
            )
        } else {
            fill
        }
    };
    let mut content = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(crate::sidebar::frame::view(state, cx));
    if peeking {
        content = content.clip_rounded(peek_radius);
    }
    let layer = el()
        .key("dock-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(opacity)
        .opacity_motion(ui.peek.anim)
        .offset(shift, 0.0)
        .offset_motion(ui.peek.anim)
        .child(panel)
        .child(content);

    // `SidebarDock`: the sidebar sits at the window edge, or at the peek frame while it peeks, and slides out by its
    // width as the dock closes.
    let (top, bottom, at) = if peeking {
        (peek_top, peek_bottom, peek_left)
    } else {
        (0.0, 0.0, 0.0)
    };
    let slide_out = if resting {
        0.0
    } else {
        -i.width * outward * (1.0 - dock)
    };
    let mut sidebar = side_pin(el().key("sidebar-dock"), i.right, at, top, bottom)
        .w(i.width)
        .offset(slide_out, 0.0)
        .offset_motion(ui.dock_anim)
        .on_hover_change(|_: &mut S, over, _: &mut Tx| peek_hover(over))
        .child(layer);
    if moving || ((i.fullscreen || !i.open) && !holding) {
        sidebar = sidebar.inert();
    }

    // The column cursor while the user drags the width of the sidebar.
    let resizing = i.dragging.then(|| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .cursor(Cursor::ResizeColumn)
            .inert()
    });

    el().key(KEY)
        .w_full()
        .h_full()
        .linear_gradient(PI, [(0.0, tint[0]), (1.0, tint[1])])
        .label("Sidebar dock")
        .focusable(true)
        .on_key(|_: &mut S, key, tx| {
            let hit = is_toggle_key(key);
            if hit {
                toggle(tx);
            }
            hit
        })
        .child(card)
        .children(strip)
        .child(sidebar)
        .children(resizing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peek_layer_rests_at_the_edge_when_out_and_off_screen_when_in() {
        assert_eq!(peek_layer(1.0, true, true, false, 200.0, 1.0), (1.0, 0.0));
        assert_eq!(
            peek_layer(0.0, true, true, false, 200.0, 1.0),
            (0.0, -PEEK_START - 200.0)
        );
        assert_eq!(
            peek_layer(0.0, true, true, true, 200.0, -1.0),
            (1.0, PEEK_START + 200.0)
        );
        assert_eq!(peek_layer(0.4, false, false, false, 200.0, 1.0), (1.0, 0.0));
    }

    #[test]
    fn the_span_holds_the_peek_and_watches_the_strip() {
        let span = dock_span(200.0, false, 1000.0, 9.0, true, 9.0);
        assert_eq!(span.span, [f32::NEG_INFINITY, 209.0]);
        assert_eq!(span.watch_width, span.hold_width);
        let idle = dock_span(200.0, true, 1000.0, 9.0, false, 0.0);
        assert_eq!(idle.span, [791.0, f32::INFINITY]);
        assert_eq!(idle.watch_width, PEEK_EDGE_STRIP);
    }

    #[test]
    fn command_s_toggles_the_dock() {
        let key = |text: &str, cmd: bool, shift: bool| KeyEvent {
            key: Key::Text(text.into()),
            mods: rune::Mods {
                cmd: cmd && cfg!(target_os = "macos"),
                ctrl: cmd && !cfg!(target_os = "macos"),
                shift,
                ..rune::Mods::default()
            },
        };
        assert!(is_toggle_key(&key("s", true, false)));
        assert!(!is_toggle_key(&key("s", false, false)));
        assert!(!is_toggle_key(&key("s", true, true)));
        assert!(!is_toggle_key(&key("d", true, false)));
    }
}
