// Ported from ardia apps/browser/src/components/onboarding/Buttons.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The buttons of the onboarding: the primary pill with an optional trailing symbol, the secondary outline or
//! filled pill, and the circle button that Back draws.
//!
//! Changes from Ardia:
//! - Each button takes a `key` that names its hover and press state in the step ([`super::parts::Local`]).
//! - `pressRef` (the anchor of a coach mark) is the key: a tour reads the button's rect by that key.
//! - The focus ring is Rune's ring on a focusable element, as every kit control draws it.

use rune::{El, el, row};

use super::parts::{colors, hovered, pressing, track_hover};
use super::tokens::onboarding_button;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{WeightName, ink, space};

/// `PressScale` (Buttons.tsx:9-35): the hover, the press dip on `springs.snappy` or the bounce release, the
/// disabled opacity, and the press.
fn press_scale<S: 'static>(
    key: &str,
    title: &str,
    disabled: Option<bool>,
    scale: f32,
    tooltip: Option<&str>,
    face: El,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let off = disabled == Some(true);
    let mut button = el()
        .key(key.to_owned())
        .no_window_drag()
        .child(face)
        .role("button")
        .label(title.to_owned())
        .focusable(!off)
        .disabled(off);
    if let Some(tip) = tooltip {
        button = button.help(tip.to_owned());
    }
    if disabled.is_some() {
        button = button.opacity(if off {
            onboarding_button::DISABLED_OPACITY
        } else {
            1.0
        });
    }
    if !off {
        button = button.on_press(on_press);
    }
    track_hover::<S>(pressing(button, key, !off, scale), key, None)
}

fn pill(height: f32, pad: f32) -> El {
    row().h(height).radius(height / 2.0).px(pad).center()
}

/// `PrimaryButton` (Buttons.tsx:37-62).
pub fn primary_button<S: 'static>(
    key: &str,
    title: &str,
    icon: Option<&str>,
    disabled: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let c = colors();
    let hover = hovered(key) && !disabled;
    let face = pill(onboarding_button::HEIGHT, onboarding_button::PRIMARY_PAD)
        .gap(space::S)
        .fill(if hover { c.primary_hover } else { c.primary })
        .child(
            Text::new(title)
                .weight(WeightName::Semibold)
                .color(c.primary_text)
                .build(),
        )
        .children(icon.map(|name| {
            el().size(12.0, 12.0).center().child(symbol(
                name,
                11.0,
                WeightName::Semibold,
                c.primary_text,
            ))
        }));
    press_scale(
        key,
        title,
        Some(disabled),
        onboarding_button::PRESS_SCALE,
        None,
        face,
        on_press,
    )
}

/// `SecondaryButton` (Buttons.tsx:64-90): an outline pill, or a filled one.
pub fn secondary_button<S: 'static>(
    key: &str,
    title: &str,
    filled: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let c = colors();
    let hover = hovered(key);
    let fill = match (filled, hover) {
        (true, true) => c.button_hover,
        (true, false) => c.button,
        (false, true) => c.outlined_hover,
        (false, false) => ink::CLEAR,
    };
    let mut face = pill(onboarding_button::HEIGHT, onboarding_button::SECONDARY_PAD)
        .fill(fill)
        .child(
            Text::new(title)
                .weight(WeightName::Medium)
                .color(if filled {
                    c.button_text
                } else {
                    c.no_thanks_text
                })
                .build(),
        );
    if !filled {
        face = face.border(1.0, c.no_thanks_border);
    }
    press_scale(
        key,
        title,
        None,
        onboarding_button::PRESS_SCALE,
        None,
        face,
        on_press,
    )
}

/// `CircleButton` (Buttons.tsx:92-127): an outline circle with a symbol.
pub struct CircleButton<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub icon: &'a str,
    pub size: f32,
    pub weight: WeightName,
    pub glyph_box: f32,
    pub tooltip: Option<&'a str>,
}

impl CircleButton<'_> {
    pub fn build<S: 'static>(self, on_press: impl Fn(&mut S) + 'static) -> El {
        let c = colors();
        let side = onboarding_button::HEIGHT;
        let face = el()
            .size(side, side)
            .radius(side / 2.0)
            .center()
            .fill(if hovered(self.key) {
                c.outlined_hover
            } else {
                ink::CLEAR
            })
            .border(1.0, c.no_thanks_border)
            .child(
                el().size(self.glyph_box, self.glyph_box)
                    .center()
                    .child(symbol(self.icon, self.size, self.weight, c.no_thanks_text)),
            );
        press_scale(
            self.key,
            self.title,
            None,
            onboarding_button::CIRCLE_PRESS_SCALE,
            self.tooltip,
            face,
            on_press,
        )
    }
}

/// `BackButton` (Buttons.tsx:129-131).
pub fn back_button<S: 'static>(on_press: impl Fn(&mut S) + 'static) -> El {
    CircleButton {
        key: "onboarding-back",
        title: "Back",
        icon: "chevron.left",
        size: 12.0,
        weight: WeightName::Semibold,
        glyph_box: 14.0,
        tooltip: None,
    }
    .build(on_press)
}
