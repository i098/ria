// Ported from ardia apps/browser/src/components/littleArdia/LittleArdiaWindow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `LittleArdiaWindow`: the small window, its pinch and swipe motion, its bar with the history buttons and the
//! page field, and the command panel over it.
//!
//! Changes from Ardia:
//! - The window's state lives in [`super::placeholder`] until the browser store lands.
//! - The pinch has its own magnify handler around the kit's `pinch_step`: closing the window needs the `Tx`, which
//!   the kit's `pinch_area` does not pass on. A follow lands in an instant transaction, the settle on
//!   `pinch_spring`.
//! - The swipe comes from the horizontal trackpad scroll over the window; Ardia's comes from the page through
//!   `SwipeCloseContext`. A scroll over the native page goes to the page.
//! - shortcut: Rune gives a screen no timer that can close the window, so the swipe close starts the 140 ms leave
//!   and closes the window in the same transaction; upgrade when the host polls the screens.
//! - shortcut: the backdrop is the theme's window tint without the grain and the vibrancy; upgrade when the kit
//!   ports `WindowBackdrop`.
//! - The window corner is `smallWindowRadius`: Ria has no `windowCornerRadius` of the platform.
//! - The page field is not a drag region: a Rune press either moves the window or presses the field.
//! - `startLittleArdiaNewTabLinks` is not run: Ria has no `setLittleArdiaOpensNewTabLinks` page option yet.
//! - The downloads popover and the extension overlays are not drawn here: Ria draws them as demos of their own.
//!   The app menu (`HeaderAppMenu`) draws nothing on the Mac, so it is not ported.

use std::rc::Rc;
use std::time::Duration;

use ria_state::shared::window_layout::CARD_INSET;
use rune::{
    Anim, Chrome, Curve, Cx, El, GesturePhase, Icon, MagnifyEvent, TextEdit, Titlebar, Tx,
    WheelEvent, el, icon,
};

use super::bar_layout::{LittleArdiaBarLayout, little_ardia_bar_layout};
use super::placeholder::{self, SmallWindow, TabRow, WINDOW, active_tab, history_availability};
use super::small_chrome::{SmallBar, SmallBarButton, page_label};
use super::tokens::{
    PINCH_LARGEST, PINCH_SMALLEST, SMALL_LIGHTS_CENTER, SWIPE_CLOSE_DISTANCE, SWIPE_CLOSE_VELOCITY,
    SWIPE_FADE_OVER, SWIPE_LEAVE_MS, small_bar_hit, small_window_frame, small_window_radius,
};
use crate::commands::catalog::Cmd;
use crate::commands::shortcuts::with_shortcut;
use crate::extensions::toolbar::anchors::{ANY_SLOT, measured};
use crate::extensions::toolbar::tokens::BUTTON as EXTENSION_BUTTON;
use crate::host::{Host, PAGE_SLOT};
use crate::profiles::switcher::icons::{BadgeProfile, profile_badge};
use crate::route::Route;
use crate::ui::controls::Lit;
use crate::ui::controls::button::IconButton;
use crate::ui::motion::pinch::{PinchMotion, PinchPhase, pinch_scale, pinch_spring, pinch_step};
use crate::ui::motion::reduce_motion;
use crate::ui::theme::theme::layout::card_radius;
use crate::ui::theme::{ProfileLook, use_theme};

/// `copied` lasts 1.4 s (`LittleArdiaWindow.tsx:181`).
const COPIED_FOR: Duration = Duration::from_millis(1400);
/// `SPREAD_STARTS`.
const SPREAD_STARTS: f32 = 0.0001;
/// `arrow.up.left.and.arrow.down.right`, the SF Symbol of Open in Ardia, on the kit's 16-unit grid: the kit's symbol
/// table has no such name.
static OPEN_IN_ARDIA: Icon = Icon {
    name: "ria-little-ardia-open",
    view: 16.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 7V2.5H7M2.5 2.5L7 7M13.5 9V13.5H9M13.5 13.5L9 9"/></g>"#,
};

/// `LittleArdiaWindow`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let fx = placeholder::snapshot();
    let gestures = !fx.window.fullscreen;
    let bar = little_ardia_bar_layout(None);
    // `setTrafficLightsCenter(windowId, SMALL_LIGHTS_CENTER)`.
    cx.set_titlebar(Titlebar::new(bar.height).traffic_lights(
        SMALL_LIGHTS_CENTER[0] - Chrome::TRAFFIC_LIGHT / 2.0,
        SMALL_LIGHTS_CENTER[1] - Chrome::TRAFFIC_LIGHT / 2.0,
    ));
    let [width, height] = cx.layout_size("window").unwrap_or_default();
    let frame = CARD_INSET as f32;
    let window_radius = small_window_radius();
    let headroom = bar.height.min(window_radius);
    let corner = zoomed_corner(
        fx.pinch.scale,
        width,
        height,
        frame,
        card_radius(),
        window_radius,
    );

    let mut content = el().key(PAGE_SLOT).w_full().grow(1.0).fill(theme.card);
    if let Some(corner) = corner {
        content = content.clip_rounded(corner);
    }
    let card = el()
        .w_full()
        .grow(1.0)
        .pt(bar.height - headroom)
        .pl(frame)
        .pr(frame)
        .pb(frame)
        .child(el().w_full().grow(1.0).pt(headroom).child(content));

    let address_width = cx.layout_size("address").map(|[w, _]| w);
    let scaled = el()
        .w_full()
        .h_full()
        .scale(fx.pinch.scale)
        .scale_motion(pinch_spring())
        .child(card)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                .child(little_ardia_bar(state, &fx, &bar, address_width)),
        );
    let pinch_area = if gestures {
        scaled.on_magnify(|_: &mut S, ev: MagnifyEvent, tx: &mut Tx| on_magnify(ev, tx))
    } else {
        scaled
    };

    let mut moving = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .offset(fx.swipe.x, 0.0)
        .opacity(1.0 - (fx.swipe.x / SWIPE_FADE_OVER).clamp(0.0, 1.0))
        .child(window_backdrop(
            theme.window_tint,
            theme.dark,
            window_radius,
        ))
        .child(pinch_area);
    let leave = if fx.swipe.leaving {
        Anim::new(Curve::ease_in_out(SWIPE_LEAVE_MS as f32 / 1000.0))
    } else {
        pinch_spring()
    };
    moving = moving.offset_motion(leave).opacity_motion(leave);
    if gestures {
        moving = moving.on_wheel(|_: &mut S, ev: WheelEvent, tx: &mut Tx| on_swipe(ev, tx));
    }

    let mut root = el().key("window").w_full().h_full().child(moving);
    let overlays = el()
        .key("overlays")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    if state.ui().overlays.contains(&Route::CommandBar) {
        root = root.child(overlays.child(crate::omnibox::bar::view(state, cx)));
    } else {
        root = root.child(overlays.inert());
    }
    root
}

/// `WindowBackdrop`: the theme tint of the window, inside the two rims of the small window frame.
fn window_backdrop(tint: [rune::Color; 2], dark: bool, window_radius: f32) -> El {
    let [top, bottom] = tint;
    let rims = small_window_frame(dark);
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(std::f32::consts::PI, [(0.0, top), (1.0, bottom)])
        .radius(window_radius)
        .border(1.0, rims.outer_rim)
        .child(
            el().pin(Some(1.0), Some(1.0), Some(1.0), Some(1.0))
                .radius(window_radius - 1.0)
                .border(1.0, rims.inner_rim),
        )
}

/// `zoomedCorner`: the corner of the content while the window pinches, divided by the scale so that it draws even.
/// `None` when the page has no frame or the window has no size yet.
fn zoomed_corner(
    scale: f32,
    width: f32,
    height: f32,
    inset: f32,
    card_radius: f32,
    window_radius: f32,
) -> Option<f32> {
    if inset <= 0.0 || width <= 0.0 || height <= 0.0 {
        return None;
    }
    // In f64 as Ardia's JS numbers: in f32, `scale - 1` near the spread start loses most of its digits.
    let (scale, starts) = (f64::from(scale), f64::from(SPREAD_STARTS));
    let (card, window) = (f64::from(card_radius), f64::from(window_radius));
    let spreading = 1.0 + starts;
    let touches_edge =
        (1.0 + 2.0 * f64::from(inset) / f64::from(width.max(height))).max(spreading + starts);
    let corner = if scale <= 1.0 {
        0.0
    } else if scale <= spreading {
        card * (scale - 1.0) / starts
    } else if scale < touches_edge {
        card + (window - card) * (scale - spreading) / (touches_edge - spreading)
    } else {
        window
    };
    Some((corner / scale) as f32)
}

/// `closeLittleArdia`: the window closes and stays closing.
fn close_window(tx: &mut Tx) {
    placeholder::with(|f| {
        f.host.close(WINDOW);
        f.window.closing = true;
    });
    tx.close_window();
}

/// `useLittleArdiaPinch`: the `PinchMotion` of the window over the fixture.
struct WindowPinch<'a> {
    tx: &'a mut Tx,
}

impl PinchMotion for WindowPinch<'_> {
    fn reduce(&self) -> bool {
        reduce_motion() == Some(true)
    }
    fn idle(&self) -> bool {
        placeholder::with(|f| f.pinch.leaving || f.window.closing)
    }
    fn begin(&mut self) {
        // `scale.stopAnimation()`: the next follow lands at once.
        self.tx.instant();
    }
    fn follow(&mut self, magnification: f32) {
        self.tx.instant();
        placeholder::with(|f| {
            f.pinch.scale = pinch_scale(magnification, PINCH_SMALLEST, PINCH_LARGEST)
        });
    }
    fn settle(&mut self) {
        placeholder::with(|f| f.pinch.scale = 1.0);
    }
    fn open(&mut self) {
        placeholder::with(|f| f.host.open_in_main(WINDOW));
        self.settle();
    }
    fn close(&mut self) {
        placeholder::with(|f| f.pinch.leaving = true);
        close_window(self.tx);
    }
}

/// `PinchArea`: one gesture's deltas add up to its magnification.
fn on_magnify(ev: MagnifyEvent, tx: &mut Tx) -> bool {
    let phase = match ev.phase {
        GesturePhase::Began => PinchPhase::Began,
        GesturePhase::Moved => PinchPhase::Changed,
        GesturePhase::Ended => PinchPhase::Ended,
    };
    let magnification = placeholder::with(|f| {
        let before = if phase == PinchPhase::Began {
            0.0
        } else {
            f.pinch.magnification
        };
        f.pinch.magnification = before + ev.delta;
        f.pinch.magnification
    });
    pinch_step(&mut WindowPinch { tx }, phase, magnification);
    true
}

/// `useLittleArdiaSwipeClose`: a horizontal trackpad scroll moves the window; past the distance or the speed it
/// leaves and closes, else it springs back.
fn on_swipe(ev: WheelEvent, tx: &mut Tx) -> bool {
    if ev.momentum || placeholder::with(|f| f.window.closing) {
        return false;
    }
    let now = tx.clock();
    let swipe = placeholder::with(|f| swipe_step(&mut f.swipe, &ev, now));
    if !swipe.active {
        return false;
    }
    match ev.phase {
        GesturePhase::Moved => tx.instant(),
        GesturePhase::Ended => {
            let far = swipe.distance >= SWIPE_CLOSE_DISTANCE;
            let fast = swipe.distance > 0.0 && swipe.velocity >= SWIPE_CLOSE_VELOCITY;
            if far || fast {
                swipe_close(tx);
            } else {
                placeholder::with(|f| f.swipe = placeholder::Swipe::default());
            }
        }
        GesturePhase::Began => {}
    }
    true
}

/// One wheel event of the swipe: a horizontal scroll claims the gesture, then each move tracks its distance and
/// speed. Returns the swipe after the event.
fn swipe_step(s: &mut placeholder::Swipe, ev: &WheelEvent, now: f64) -> placeholder::Swipe {
    match ev.phase {
        GesturePhase::Began => {
            *s = placeholder::Swipe {
                last_at: now,
                ..Default::default()
            };
        }
        GesturePhase::Moved => {
            s.active |= ev.dx.abs() > ev.dy.abs();
            if s.active {
                let dt = (now - s.last_at).max(1e-3) as f32;
                s.velocity = ev.dx / dt;
                s.distance += ev.dx;
                s.x = s.distance.max(0.0);
            }
            s.last_at = now;
        }
        GesturePhase::Ended => {}
    }
    *s
}

/// The swipe passed the threshold: leave to the right, then close; at once under Reduce Motion.
fn swipe_close(tx: &mut Tx) {
    if reduce_motion() != Some(true) {
        placeholder::with(|f| {
            f.swipe.active = false;
            f.swipe.leaving = true;
            f.swipe.x = SWIPE_FADE_OVER;
        });
    }
    close_window(tx);
}

/// `LittleArdiaBar`.
fn little_ardia_bar<S: Host>(
    state: &S,
    fx: &placeholder::Fixture,
    bar: &LittleArdiaBarLayout,
    address_width: Option<f32>,
) -> El {
    let theme = use_theme();
    let tab = active_tab(&fx.window);
    let panel_open = state.ui().overlays.contains(&Route::CommandBar);
    let copied = fx.copied_at.is_some_and(|at| at.elapsed() < COPIED_FOR);
    let has_url = tab.as_ref().is_some_and(|t| !t.url.is_empty());

    let copy_tab = tab.clone();
    let copy = SmallBarButton {
        icon: if copied { "checkmark" } else { "link" },
        tooltip: with_shortcut("Copy Link", Some("⇧⌘C")),
        disabled: !has_url,
        face: None,
        on_press: Rc::new(move |_: &mut S, tx: &mut Tx| {
            let Some(tab) = copy_tab.as_ref().filter(|t| !t.url.is_empty()) else {
                return;
            };
            tx.copy(tab.url.clone());
            placeholder::with(|f| {
                f.host.copy_link(tab);
                f.copied_at = Some(std::time::Instant::now());
            });
            tx.wake_after(COPIED_FOR);
        }),
    };
    let open = SmallBarButton {
        icon: "arrow.up.left.and.arrow.down.right",
        tooltip: with_shortcut("Open in Ardia", Some("⌘O")),
        disabled: false,
        face: Some(
            el().size(16.0, 16.0)
                .center()
                .child(icon(&OPEN_IN_ARDIA, 15.0).color(theme.icon)),
        ),
        on_press: Rc::new(|_: &mut S, _: &mut Tx| {
            placeholder::with(|f| f.host.open_in_main(WINDOW))
        }),
    };

    let mut small = SmallBar::new(bar.field_left);
    small.height = bar.height;
    small.trailing_room = bar.trailing_room;
    small.buttons = vec![copy, open];
    if placeholder::profile_dots_shown() {
        small.trailing.push(profile_button::<S>());
    }
    // `WindowDragRegion` over the whole bar.
    small.children.push(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .window_drag(),
    );
    if let Some(tab) = &tab {
        small.children.extend(history_buttons::<S>(tab, bar));
        // `ToolbarPopupAnchor`.
        small.children.push(measured::<S>(
            el().pin(None, Some(bar.button_top), Some(bar.controls_right), None)
                .size(EXTENSION_BUTTON, EXTENSION_BUTTON)
                .inert(),
            WINDOW,
            &tab.id,
            ANY_SLOT,
        ));
        small.field = Some(page_field::<S>(
            tab,
            panel_open,
            fx.field_hovered,
            address_width,
        ));
    }
    small.build()
}

/// `HistoryButtons`: back and forward at the nav slots of the bar.
fn history_buttons<S: Host>(tab: &TabRow, bar: &LittleArdiaBarLayout) -> Vec<El> {
    let theme = use_theme();
    let history = history_availability(tab);
    let hint = |cmd: Cmd| cmd.spec().keys.first().copied();
    let back_tip = if history.back_closes {
        "Close Tab and Go Back".to_owned()
    } else {
        with_shortcut("Go Back", hint(Cmd::Back))
    };
    let places = [
        (
            "chevron.left",
            back_tip,
            history.back,
            0.0,
            history.back_closes,
        ),
        (
            "chevron.right",
            with_shortcut("Go Forward", hint(Cmd::Forward)),
            history.forward,
            1.0,
            false,
        ),
    ];
    places
        .into_iter()
        .map(|(icon, tip, enabled, slot, closes)| {
            let button = IconButton::new(icon)
                .hit(small_bar_hit())
                .toolbar()
                .disabled(!enabled)
                .tooltip(tip)
                .build(&theme, &Lit::new(true), |_: &mut S, _| {}, None);
            let button = if enabled && closes {
                button.on_press_tx(|_: &mut S, tx| close_window(tx))
            } else {
                button
            };
            el().absolute(bar.nav_left + slot * bar.nav_pitch, bar.button_top)
                .child(button)
        })
        .collect()
}

/// `ProfileButton`.
fn profile_button<S: Host>() -> El {
    let theme = use_theme();
    let profile = BadgeProfile {
        name: "Personal".into(),
        look: ProfileLook::PLUM,
        icon: None,
    };
    IconButton::new("person")
        .hit(small_bar_hit())
        .toolbar()
        .tooltip(format!("Profile: {}", profile.name))
        .child(profile_badge(&profile, 16.0))
        .build(
            &theme,
            &Lit::new(true),
            |_: &mut S, _| placeholder::with(|f| f.host.profile_menu(WINDOW)),
            None,
        )
}

/// `PageField`: the page label; a press opens the command panel with the page's URL, a right press the URL menu.
/// It is the `address` anchor of the panel, and hides while the panel shows.
fn page_field<S: Host>(tab: &TabRow, hidden: bool, hovered: bool, width: Option<f32>) -> El {
    let url = tab.url.clone();
    let menu_tab = tab.clone();
    el().key("address")
        .w_full()
        .h_full()
        .opacity(if hidden { 0.0 } else { 1.0 })
        .role("button")
        .label("Address")
        .child(page_label(tab, hovered, None, width))
        .on_hover_change(|_: &mut S, inside, _| placeholder::with(|f| f.field_hovered = inside))
        .on_press(move |s: &mut S| {
            placeholder::with(|f| f.host.open_panel(WINDOW, &url));
            *s.address_mut() = TextEdit::new(url.clone());
            s.ui_mut().open(Route::CommandBar);
        })
        .on_secondary_press(move |_: &mut S, _, _| {
            if !menu_tab.url.is_empty() {
                placeholder::with(|f| f.host.url_menu(&menu_tab));
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corner_grows_from_the_card_to_the_window_as_the_pinch_spreads() {
        let corner = |scale| zoomed_corner(scale, 800.0, 600.0, 9.0, 10.0, 16.0).unwrap();
        assert_eq!(corner(1.0), 0.0);
        assert!(
            (corner(0.8)).abs() < 1e-6,
            "a pinch in keeps the square page"
        );
        assert!((corner(1.0 + SPREAD_STARTS) * (1.0 + SPREAD_STARTS) - 10.0).abs() < 1e-3);
        let edge = 1.0 + 18.0 / 800.0;
        assert!((corner(edge) * edge - 16.0).abs() < 1e-3);
        assert!(
            (corner(1.04) * 1.04 - 16.0).abs() < 1e-3,
            "past the edge it stays the window corner"
        );
        assert_eq!(
            zoomed_corner(1.02, 0.0, 600.0, 9.0, 10.0, 16.0),
            None,
            "no size yet"
        );
        assert_eq!(
            zoomed_corner(1.02, 800.0, 600.0, 0.0, 10.0, 16.0),
            None,
            "no page frame"
        );
    }
}
