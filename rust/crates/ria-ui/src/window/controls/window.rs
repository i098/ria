// Ported from ardia apps/browser/src/components/window/WindowControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `WindowControls`: the menu, minimize, maximize (or restore) and close buttons the app draws in a row.
//!
//! Changes from Ardia:
//! - The hover and pressed fills are Rune hover and press tracks ([`hover_fill`]), so a button keeps no hover state;
//!   the close glyph takes the close ink from the hover group (`group_color`) and the press (`press_color`).
//! - `opacity` is a number that Rune tweens on A-077 (150 ms, `curve.enter`), not an `Animated` interpolation.
//!   shortcut: the fade tweens straight from rest to rest, not through the keyframes of [`row_fade`] and
//!   [`strip_fade`]; follow the toolbar `fade` value frame by frame when the toolbar of issue #319 drives one.
//! - `hidden` makes the row inert, as `pointerEvents: "none"` does.
//! - `onMenu` is a `menu` flag: the menu button opens the app menu route (`Route::AppMenu`).

use ria_state::shared::window_button_layout::WindowButtonsAllowed;
use ria_state::shared::window_chrome::{
    WINDOW_CONTROLS, WindowButton, window_buttons_for, window_controls_drawn, window_controls_width,
};
use rune::{Anim, El, Tx, el, row};

use super::state::{with_store, with_store_mut};
use crate::host::Host;
use crate::route::Route;
use crate::ui::controls::button::hover_fill;
use crate::ui::motion::curve;
use crate::ui::primitives::symbol;
use crate::ui::theme::{WeightName, use_theme};
use crate::window::card::tokens::window_buttons;

/// `Ink` (`WindowControls.tsx:13`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub icon: rune::Color,
    pub hover: rune::Color,
    pub pressed: rune::Color,
}

/// `Kind` (`WindowControls.tsx:14`): a button as it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Menu,
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Kind {
    /// `LABEL` (`WindowControls.tsx:16`).
    pub fn label(self) -> &'static str {
        match self {
            Kind::Menu => "Menu",
            Kind::Minimize => "Minimize",
            Kind::Maximize => "Maximize",
            Kind::Restore => "Restore Down",
            Kind::Close => "Close",
        }
    }

    /// `button === "maximize" && maximized ? "restore" : button` (`WindowControls.tsx:108`).
    pub fn of(button: WindowButton, maximized: bool) -> Kind {
        match button {
            WindowButton::Menu => Kind::Menu,
            WindowButton::Minimize => Kind::Minimize,
            WindowButton::Maximize if maximized => Kind::Restore,
            WindowButton::Maximize => Kind::Maximize,
            WindowButton::Close => Kind::Close,
        }
    }
}

/// The A-077 fade: 150 ms on `curve.enter` (rust/ANIMATIONS.md).
const FADE_MS: f32 = 150.0;

/// Piecewise linear `interpolate` of React Native, clamped at both ends.
fn interpolate(input: &[f32], output: &[f32], x: f32) -> f32 {
    if x <= input[0] {
        return output[0];
    }
    for (i, pair) in input.windows(2).enumerate() {
        if x <= pair[1] {
            let t = (x - pair[0]) / (pair[1] - pair[0]);
            return output[i] + t * (output[i + 1] - output[i]);
        }
    }
    output[output.len() - 1]
}

/// The opacity of the toolbar row of controls at toolbar fade `fade` (`BrowserWindowControls.tsx:56`).
pub fn row_fade(fade: f32) -> f32 {
    interpolate(
        &[0.0, 0.2, 0.4, 0.6, 1.0],
        &[1.0, 0.45, 0.15, 0.0, 0.0],
        fade,
    )
}

/// The opacity of the strip-height controls at toolbar fade `fade` (`BrowserWindowControls.tsx:57`).
pub fn strip_fade(fade: f32) -> f32 {
    interpolate(&[0.0, 0.5, 1.0], &[0.0, 0.0, 1.0], fade)
}

/// `Math.min(B.plateRadius.most, Math.round(size / B.plateRadius.share))` (`WindowControls.tsx:92`).
pub fn plate_radius(size: f32) -> f32 {
    let plate = window_buttons().plate_radius;
    plate.most.min((size / plate.share).round())
}

/// `height < B.smallBelow ? B.smallGlyph : B.glyph` (`WindowControls.tsx:51`).
pub fn glyph_box(height: f32) -> f32 {
    let b = window_buttons();
    if height < b.small_below {
        b.small_glyph
    } else {
        b.glyph
    }
}

/// `Glyph` (`WindowControls.tsx:18-32`).
fn glyph(kind: Kind, color: rune::Color, box_: f32) -> El {
    let b = window_buttons();
    match kind {
        Kind::Menu => el().size(box_ + 6.0, box_ + 6.0).center().child(symbol(
            "ellipsis",
            box_ + 4.0,
            WeightName::Regular,
            color,
        )),
        Kind::Minimize => el().size(box_, 1.0).fill(color),
        Kind::Maximize => el()
            .size(box_, box_)
            .radius(b.glyph_radius)
            .border(1.0, color),
        Kind::Restore => {
            let pane = box_ - 2.0;
            el().size(box_, box_)
                .child(
                    el().pin(None, Some(0.0), Some(0.0), None)
                        .size(pane, pane)
                        .corners([0.0, b.restore_corner, 0.0, 0.0])
                        .border_sides([1.0, 1.0, 0.0, 0.0], color),
                )
                .child(
                    el().pin(Some(0.0), None, None, Some(0.0))
                        .size(pane, pane)
                        .radius(b.glyph_radius)
                        .border(1.0, color),
                )
        }
        Kind::Close => el()
            .size(box_ + 4.0, box_ + 4.0)
            .center()
            .child(symbol("xmark", box_, WeightName::Regular, color).group_color(b.close_ink)),
    }
}

/// `pressOf` (`WindowControls.tsx:76-77`).
fn press<S: Host>(button: WindowButton, state: &mut S, tx: &mut Tx) {
    match button {
        WindowButton::Menu => {
            // `showAppMenu`: the app menu is an overlay route, so `open` asks no window of the host.
            state.ui_mut().open(Route::AppMenu);
        }
        WindowButton::Minimize => tx.minimize(),
        WindowButton::Maximize => {
            with_store_mut(|store| store.toggle_maximized());
            tx.toggle_maximized();
        }
        WindowButton::Close => tx.close_window(),
    }
}

/// `ControlButton` (`WindowControls.tsx:34-57`).
fn control_button<S: Host>(
    button: WindowButton,
    kind: Kind,
    width: f32,
    height: f32,
    radius: f32,
    ink: Ink,
) -> El {
    let b = window_buttons();
    let close = kind == Kind::Close;
    let (hover, pressed) = if close {
        (b.close_hover, b.close_pressed)
    } else {
        (ink.hover, ink.pressed)
    };
    let plate = el()
        .key(format!("window-control-{}", button.as_str()))
        .size(width, height)
        .radius(radius)
        .center()
        .child(glyph(kind, ink.icon, glyph_box(height)))
        .hover_group();
    let plate = if close {
        plate.press_color(b.close_ink)
    } else {
        plate
    };
    hover_fill(plate, hover, pressed)
        .role("button")
        .label_static(kind.label())
        .focusable(true)
        .no_window_drag()
        .on_press_tx(move |state: &mut S, tx: &mut Tx| press(button, state, tx))
}

/// `WindowControlsProps` (`WindowControls.tsx:59-72`). [`WindowControls::new`] sets the Ardia defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowControls {
    pub center_y: f32,
    pub size: f32,
    pub maximizable: bool,
    pub minimizable: bool,
    /// `onMenu` is set: the menu button draws and opens the app menu.
    pub menu: bool,
    pub ink: Option<Ink>,
    pub opacity: f32,
    pub hidden: bool,
    pub leading: bool,
    pub inset: f32,
    pub buttons: Option<Vec<WindowButton>>,
    /// The element key, so two rows of one window keep their own fade.
    pub key: &'static str,
}

impl WindowControls {
    pub fn new(center_y: f32, size: f32) -> WindowControls {
        WindowControls {
            center_y,
            size,
            maximizable: true,
            minimizable: true,
            menu: false,
            ink: None,
            opacity: 1.0,
            hidden: false,
            leading: false,
            inset: WINDOW_CONTROLS.edge as f32,
            buttons: None,
            key: "window-controls",
        }
    }
}

/// `controlsShown` (`WindowControls.tsx:74`): the app draws window buttons, or the user can choose them.
pub fn controls_shown() -> bool {
    with_store(|store| window_controls_drawn(Some(&store.chrome())) || store.choosable())
}

/// `useControlsShown` (`WindowControls.tsx:79-82`): the live chrome draws buttons.
fn use_controls_shown() -> bool {
    with_store(|store| window_controls_drawn(Some(&store.chrome())))
}

/// `WindowControls` (`WindowControls.tsx:84-112`): the row, or `None` when the chrome draws no button.
pub fn window_controls<S: Host>(p: WindowControls) -> Option<El> {
    let theme = use_theme();
    let maximized = with_store(|store| store.maximized());
    let shown = use_controls_shown();
    let trailing = with_store(|store| store.chrome().trailing_buttons);
    let allowed = WindowButtonsAllowed {
        menu: Some(p.menu),
        minimizable: Some(p.minimizable),
        maximizable: Some(p.maximizable),
    };
    let drawn = window_buttons_for(p.buttons.as_deref().unwrap_or(&trailing), &allowed);
    if !shown || drawn.is_empty() {
        return None;
    }
    let colors = p.ink.unwrap_or(Ink {
        icon: theme.icon,
        hover: theme.toolbar_hover,
        pressed: theme.toolbar_pressed,
    });
    let width = WINDOW_CONTROLS.button as f32;
    let radius = plate_radius(p.size);
    let (left, right) = if p.leading {
        (Some(p.inset), None)
    } else {
        (None, Some(p.inset))
    };
    let mut controls = row()
        .key(p.key)
        .pin(left, Some(p.center_y - p.size / 2.0), right, None)
        .size(
            window_controls_width(Some(drawn.len() as f64)) as f32,
            p.size,
        )
        .gap(WINDOW_CONTROLS.gap as f32)
        .opacity(p.opacity)
        .opacity_motion(Anim::from(curve::ENTER.tween(FADE_MS)))
        .children(drawn.into_iter().map(|button| {
            control_button::<S>(
                button,
                Kind::of(button, maximized),
                width,
                p.size,
                radius,
                colors,
            )
        }));
    if p.hidden {
        controls = controls.inert();
    }
    Some(controls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximize_draws_as_restore_when_maximized() {
        assert_eq!(Kind::of(WindowButton::Maximize, true), Kind::Restore);
        assert_eq!(Kind::of(WindowButton::Maximize, false), Kind::Maximize);
        assert_eq!(Kind::of(WindowButton::Close, true), Kind::Close);
        assert_eq!(Kind::Restore.label(), "Restore Down");
    }

    #[test]
    fn the_plate_and_the_glyph_follow_the_size() {
        assert_eq!(plate_radius(30.0), 7.0, "round(30 / 4) = 8, capped at 7");
        assert_eq!(plate_radius(18.0), 5.0, "round(4.5) = 5");
        assert_eq!(glyph_box(30.0), 10.0);
        assert_eq!(glyph_box(18.0), 8.0);
    }

    #[test]
    fn the_rows_fade_through_the_keyframes() {
        assert_eq!(row_fade(0.0), 1.0);
        assert!((row_fade(0.2) - 0.45).abs() < 1e-6);
        assert!((row_fade(0.3) - 0.3).abs() < 1e-6);
        assert_eq!(row_fade(0.8), 0.0);
        assert_eq!(strip_fade(0.5), 0.0);
        assert_eq!(strip_fade(0.75), 0.5);
        assert_eq!(strip_fade(1.0), 1.0);
    }

    // browserWindowControls.test.mjs:13-17 and macChrome.test.mjs:9: the Mac draws no buttons and offers no choice.
    #[test]
    fn the_mac_draws_no_window_buttons() {
        assert!(!window_controls_drawn(Some(
            &ria_state::shared::window_chrome::WINDOW_CHROME
        )));
        const { assert!(!ria_state::shared::window_chrome::WINDOW_BUTTONS_CHOOSABLE) };
        assert_eq!(ria_state::shared::window_chrome::TRAFFIC_LIGHTS_WIDTH, 78.0);
    }
}
