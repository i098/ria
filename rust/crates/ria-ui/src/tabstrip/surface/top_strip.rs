// Ported from ardia apps/browser/src/components/tabstrip/TopTabStrip.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The top tab strip of a window (`TopTabStrip.tsx`, `WindowDropGlow.tsx`): the strip frame, the clip of the profile
//! pages, the drop area and its glow, the context menu, the window drag region, the trailing controls, and the
//! top-edge peek panel that shows the strip while it is hidden.
//!
//! Changes from Ardia:
//! - The window width is the laid-out width of the route, or the width the launch case caps it to.
//! - `usePeek` has no port: the peek is open while the pointer is over the 6 point band or the panel, and the panel
//!   springs in and out over the base duration. There is no hover card or menu hold yet.
//! - `ProfileSwipeArea` has no port in Ria, so the strip takes no profile swipe.
//! - The drop target records the drag of another window's tab in the placeholder store and lets the window choose
//!   the place of a drop (`None`), as the sidebar drop area does.

use std::cell::RefCell;
use std::rc::Rc;

use ria_state::pins::TabPlacement;
use ria_state::shared::window_chrome::caption_room;
use rune::{Cx, El, Tx, el, row};

use super::context::with_floating;
use super::drag::StripFrame;
use super::layout::strip_caption_room;
use super::page::strip_page;
use super::state::{IncomingTab, StripFixture, StripStore, fixture, update};
use super::tokens::{
    CONTROLS_GAP, DOWNLOADS_BOX, DROP_GLOW_MS, DROP_RING_WIDTH, FLARE, ITEM_HEIGHT, ITEM_TOP,
    LIGHTS_GAP, MID, PEEK_BORDER, PEEK_HEIGHT, PEEK_HOVER_HEIGHT, PEEK_LEFT, PEEK_PAD, PEEK_TOP,
    PROFILE_ROOM, STRIP_SCROLL_ID, TOP_STRIP_HEIGHT, tab_radius,
};
use crate::downloads::button::downloads_button;
use crate::host::Host;
use crate::menus::popup::{context_area, popup};
use crate::menus::source::MenuKind;
use crate::profiles::switcher::Window;
use crate::profiles::switcher::indicator::{profile_indicator, profile_indicator_width};
use crate::ui::controls::Lit;
use crate::ui::floating::panel::Panel;
use crate::ui::motion::curve;
use crate::ui::motion::duration;
use crate::ui::theme::scope::with_tint_ink;
use crate::ui::theme::theme::layout::TRAFFIC_LIGHTS_WIDTH;
use crate::ui::theme::tokens::shadow;
use crate::ui::theme::{RadiusName, Theme, radius, use_theme};
use crate::window::overlays::tab_drop_area::{DropGate, DropPoint, TabDropTarget, tab_drop_area};

/// The key of the route's root, whose width is the window width.
const ROOT: &str = "top-tab-strip";
/// The window the placeholder strip belongs to.
const WINDOW: &str = "placeholder-window";

/// The target of the strip (`StripDropArea`, `TopTabStrip.tsx:97-114`).
struct StripTarget;

impl TabDropTarget for StripTarget {
    fn window_id(&self) -> String {
        WINDOW.to_owned()
    }

    /// `beginExternalDrag`.
    fn enter(&self, count: usize, at: DropPoint, _token: u64) {
        update(|f| f.incoming = Some(IncomingTab { count, at }));
    }

    /// `moveExternalDrag`.
    fn move_to(&self, at: DropPoint, _token: u64) {
        update(|f| {
            if let Some(i) = f.incoming.as_mut() {
                i.at = at;
            }
        });
    }

    /// `endExternalDrag(windowId, null)`.
    fn leave(&self, _token: u64) {
        update(|f| f.incoming = None);
    }

    /// `endExternalDrag(windowId, at)`: the window chooses the place.
    fn drop(&self, at: DropPoint, _token: u64) -> Option<TabPlacement> {
        update(|f| {
            if let Some(i) = f.incoming.take() {
                f.log.push(format!("Drop {} tabs at {at:?}", i.count));
            }
        });
        None
    }
}

thread_local! {
    static GATE: Rc<RefCell<DropGate>> = Rc::new(RefCell::new(DropGate::default()));
}

/// `WindowDropGlow` (`WindowDropGlow.tsx:11-31`), A-056: a ring in the accent colour over the drop-zone fill that
/// fades in while another window's tab is over this window.
fn drop_glow(theme: &Theme, left: f32, right: f32, over: bool) -> El {
    el().pin(
        Some(left - 4.0),
        Some(ITEM_TOP - 1.0),
        Some(right - 4.0),
        None,
    )
    .h(ITEM_HEIGHT + 2.0)
    .radius(tab_radius() + 1.0)
    .border(DROP_RING_WIDTH, theme.accent)
    .fill(theme.drop_zone_fill)
    .opacity(if over { 1.0 } else { 0.0 })
    .opacity_motion(curve::ENTER.tween(DROP_GLOW_MS))
    .inert()
}

/// `TopTabStrip`: the strip of a window `width` points wide; `floating` draws it in the peek panel.
pub fn top_tab_strip<S: Host>(
    store: &StripFixture,
    width: f32,
    floating: bool,
    frame: StripFrame,
) -> El {
    with_floating(floating, || {
        let theme = use_theme();
        let full_screen = store.full_screen();
        let profile_chip = profile_indicator_width(Window::Main, PROFILE_ROOM, true);
        let controls = (if profile_chip > 0.0 {
            profile_chip + CONTROLS_GAP
        } else {
            0.0
        }) + DOWNLOADS_BOX;
        let left = if floating || full_screen {
            8.0
        } else {
            TRAFFIC_LIGHTS_WIDTH + LIGHTS_GAP
        };
        let room = strip_caption_room(floating, full_screen);
        let right = (controls + 8.0 + 6.0).max(84.0) + room;
        let page_width = (width - left - right).max(0.0);
        let flare = if floating { 0.0 } else { FLARE };
        let current = store.current_profile();
        let pages = store.profile_pages().into_iter().map(|page| {
            el().pin(
                Some(page.slot * (page_width + flare * 2.0)),
                Some(0.0),
                None,
                Some(0.0),
            )
            .child(strip_page::<S>(
                &theme,
                store,
                &page.id,
                page_width,
                page.id == current,
                frame,
            ))
        });
        // `ClipView`: the pages clip to the page plus the flare on both sides.
        let clip = el()
            .pin(
                Some(left - flare),
                Some(0.0),
                Some((right - flare).max(controls + 8.0 + room)),
                Some(0.0),
            )
            .max_w(page_width + flare * 2.0)
            .clip_rounded(0.0)
            .children(pages);
        let background = context_area::<S>(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .window_drag(),
            MenuKind::Sidebar,
        );
        let tools = with_tint_ink(|| {
            row()
                .pin(None, Some(MID - 17.0), Some(8.0 + room), None)
                .items_center()
                .gap(CONTROLS_GAP)
                .no_window_drag()
                .child(profile_indicator::<S>(Window::Main, PROFILE_ROOM, true))
                .child(downloads_button::<S>(&theme, &Lit::new(false), false))
        });
        let mut strip = el()
            .w_full()
            .h(TOP_STRIP_HEIGHT)
            .child(background)
            .child(clip)
            .child(tools);
        if !floating {
            strip = strip.child(drop_glow(
                &theme,
                left,
                right,
                store.incoming_tab().is_some(),
            ));
        }
        tab_drop_area::<S>(GATE.with(Rc::clone), Rc::new(StripTarget), strip).h(TOP_STRIP_HEIGHT)
    })
}

/// `TopStripPeek` (`TopTabStrip.tsx:122-176`), A-055: the 6 point band at the top of the window opens a panel that
/// slides down with the floating strip; leaving the panel hides it.
fn top_strip_peek<S: Host>(store: &StripFixture, width: f32, frame: StripFrame) -> El {
    let theme = use_theme();
    let live = store.peek_open;
    let band = el()
        .key("top-strip-peek-band")
        .pin(
            Some(TRAFFIC_LIGHTS_WIDTH),
            Some(0.0),
            Some(PEEK_LEFT + caption_room(0.0, None, None) as f32),
            None,
        )
        .h(PEEK_HOVER_HEIGHT)
        .on_hover_change(|_: &mut S, inside: bool, _: &mut Tx| {
            if inside {
                update(|f| f.peek_open = true);
            }
        });
    let strip = el()
        .pin(Some(0.0), Some(PEEK_PAD - ITEM_TOP), Some(0.0), None)
        .h(TOP_STRIP_HEIGHT)
        .child(top_tab_strip::<S>(
            store,
            width - 12.0 - PEEK_BORDER * 2.0,
            true,
            frame,
        ));
    let mut panel = Panel::new(radius(RadiusName::Panel))
        .fill(theme.window_tint[0])
        .border_width(PEEK_BORDER)
        .shadow(shadow::PEEK)
        .build()
        .key("top-strip-peek")
        .pin(Some(PEEK_LEFT), Some(PEEK_TOP), None, None)
        .w(width - PEEK_LEFT * 2.0)
        .h(PEEK_HEIGHT)
        .child(strip)
        .opacity(if live { 1.0 } else { 0.0 })
        .offset(0.0, if live { 0.0 } else { -PEEK_HEIGHT - 8.0 })
        .opacity_motion(curve::ENTER.tween(duration::BASE))
        .offset_motion(curve::ENTER.tween(duration::BASE))
        .on_hover_change(|_: &mut S, inside: bool, _: &mut Tx| {
            if !inside {
                update(|f| f.peek_open = false);
            }
        });
    if !live {
        panel = panel.inert();
    }
    el().w_full().h_full().child(band).child(panel)
}

/// The screen of `Route::TopTabStrip`: the strip over the window width, or its peek panel when the strip is hidden.
/// `RIA_TOP_STRIP` picks the launch case ([`super::state::strip_fixture`]).
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let store = fixture();
    let laid = cx.layout_size(ROOT).map_or(1200.0, |[w, _]| w);
    let width = store.window_width().unwrap_or(laid).min(laid);
    let frame =
        cx.window_layout(STRIP_SCROLL_ID)
            .map_or_else(StripFrame::default, |[x, y, w, h]| StripFrame {
                viewport: [x, x + w],
                bottom: y + h,
            });
    let body = if store.hidden {
        top_strip_peek::<S>(&store, width, frame)
    } else {
        top_tab_strip::<S>(&store, width, false, frame)
    };
    let mut root = el()
        .key(ROOT)
        .w_full()
        .h_full()
        .child(el().w(width).h_full().child(body));
    if let Some(menu) = popup::<S>([
        0.0,
        0.0,
        width,
        cx.layout_size(ROOT).map_or(800.0, |[_, h]| h),
    ]) {
        root = root.child(menu);
    }
    root
}
