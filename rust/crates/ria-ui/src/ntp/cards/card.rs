// Ported from ardia apps/browser/src/components/ntp/NtpCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `NtpCard`: the slot of a New Tab card, its title, its surface, and the card that fades in, lifts and leaves.
//!
//! Changes from Ardia:
//! - `useCardRetire` keeps the card mounted until its leave animation ends, then runs the action. Rune keeps a
//!   removed element on screen for its removal transition, so a retire runs the action at once and the card
//!   leaves on [`card`]'s removal transition (scale 0.98 and opacity 0 in 250 ms). A second press cannot run a
//!   second action, because the card is gone from the tree after the first.
//! - The appear and leave tweens of 250 ms `curve.enter` are smooth springs of 250 ms: a Rune transition runs on
//!   springs.
//! - `pressed` is the press scale of Rune: while the pointer is on the card, `1.02 × (0.98 / 1.02)` is the 0.98 of
//!   `NtpCard.tsx:69`.

use std::sync::LazyLock;

use rune::{Color, El, Icon, Spring, SpringPair, Transition, el, icon};

use super::{act, hovered, set_hovered, with};
use crate::ntp::page::tokens::{color, ntp_card, ntp_colors};
use crate::ui::controls::{Close, CloseLook};
use crate::ui::floating::panel::Panel;
use crate::ui::motion::motion::lift_spring;
use crate::ui::motion::{duration, motion_allowed};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::shadow;
use crate::ui::theme::{RadiusName, ShadowLevel, TypeSize, WeightName, radius, space, use_theme};

/// The kit glyph table has no `stethoscope` and no `arrow.up.right`, and both cards draw one
/// (`TelemetryAsk.tsx:75`, `CheckInBanner.tsx:48`). These are those SF Symbol outlines on the kit's 16 point grid,
/// stroked at the kit's regular width.
fn drawn(index: usize) -> &'static Icon {
    static CACHE: LazyLock<[Icon; 2]> = LazyLock::new(|| {
        [
            Icon {
                name: "ria-symbol-stethoscope",
                view: 16.0,
                body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 2.5V4a3.5 3.5 0 0 0 7 0V2.5"/><path d="M7 7v1.5a3.5 3.5 0 0 0 6.5 0V8"/><circle cx="13.5" cy="9.6" r="1.7"/></g>"#,
            },
            Icon {
                name: "ria-symbol-arrow-up-right",
                view: 16.0,
                body: r#"<g fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 11.5L11.5 4.5M6 4.5H11.5V10"/></g>"#,
            },
        ]
    });
    &CACHE[index]
}

/// The stethoscope tile glyph of the telemetry ask.
pub fn stethoscope(size: f32, color: Color) -> El {
    icon(drawn(0), size).color(color)
}

/// The up-right arrow of the check-in action.
pub fn arrow_up_right(size: f32, color: Color) -> El {
    icon(drawn(1), size).color(color)
}

/// `LEAVE_SCALE` (`NtpCard.tsx:9`).
pub const LEAVE_SCALE: f32 = 0.98;
const LIFT_SCALE: f32 = 1.02;
/// `CLOSE_PLACE` (`NtpCard.tsx:10`).
const CLOSE_INSET: f32 = -8.0;

/// The edge a slot sits at (`NtpCardSlot` `edge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

/// `NtpCardSlot` (`NtpCard.tsx:22-32`): absolute at the left of `edge`, padded by `space.m`. A slot that a Peek
/// moved notes it once (`notePageOverlay("peekMovedCard")`).
pub fn slot(
    key: &'static str,
    width: f32,
    height: Option<f32>,
    edge: Edge,
    covers: bool,
    child: El,
) -> El {
    let noted = with(|x| {
        if covers {
            !x.moved.insert(key)
        } else {
            x.moved.remove(key);
            true
        }
    });
    if !noted {
        act(|h| h.note_page_overlay("peekMovedCard"));
    }
    let (top, bottom) = match edge {
        Edge::Top => (Some(0.0), None),
        Edge::Bottom => (None, Some(0.0)),
    };
    let slot = el()
        .pin(Some(0.0), top, None, bottom)
        .w(width)
        .padding(space::M)
        .child(child);
    match height {
        Some(h) => slot.h(h),
        None => slot,
    }
}

/// `NtpCardTitle` (`NtpCard.tsx:34-41`).
pub fn title(content: &str) -> El {
    let colors = ntp_colors(use_theme().roles.dark);
    Text::new(content)
        .lines(1)
        .size(TypeSize::Body)
        .weight(WeightName::Medium)
        .color(color(colors.title))
        .build()
}

/// `NtpCardSurface` (`NtpCard.tsx:89-101`): the card fill and border at the panel radius, with the dialog shadow
/// at the card's shadow opacity.
pub fn surface() -> El {
    let colors = ntp_colors(use_theme().roles.dark);
    let o = colors.card_shadow_opacity;
    Panel::new(radius(RadiusName::Panel))
        .fill(color(colors.card_fill))
        .border(Some(color(colors.card_border)))
        .border_width(ntp_card::BORDER)
        .shadow(ShadowLevel {
            opacity: Some((o, o)),
            panel_share: None,
            ..shadow::DIALOG
        })
        .build()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
}

/// What a card does.
pub struct Card {
    pub key: &'static str,
    /// `appearDelay` in milliseconds.
    pub appear_delay: f32,
    pub lift: bool,
    pub on_close: fn(),
}

/// `NtpCard` (`NtpCard.tsx:43-87`): the body and the close button on the top right, which shows on hover only.
pub fn card<S: 'static>(spec: Card, body: El) -> El {
    let theme = use_theme();
    let hover = hovered(spec.key);
    let key = spec.key;
    let on_close = spec.on_close;
    let close = el()
        .pin(None, Some(CLOSE_INSET), Some(CLOSE_INSET), None)
        .opacity(if hover { 1.0 } else { 0.0 })
        .child(Close::new(CloseLook::Hud).build::<S>(&theme, move |_| on_close()));
    let close = if hover { close } else { close.inert() };
    let mut card = el()
        .key(key)
        .child(body)
        .child(close)
        .on_hover_change(move |_: &mut S, on, _| set_hovered(key, on));
    if spec.lift {
        card = card
            .scale(if hover { LIFT_SCALE } else { 1.0 })
            .scale_motion(lift_spring().anim())
            .press_scale(LEAVE_SCALE / LIFT_SCALE);
    }
    card.transition(presence())
        .enter_delay(spec.appear_delay / 1000.0)
}

/// Appear: opacity in `duration.slow`; leave: scale 0.98 and opacity 0 together in `duration.slow`.
/// shortcut: a smooth spring stands for the timed `curve.enter` tweens; Rune transitions run on springs.
fn presence() -> Transition {
    if !motion_allowed() {
        return Transition::none();
    }
    let slow = Spring::smooth(duration::SLOW / 1000.0, 0.0);
    let pair = SpringPair::new(slow, slow);
    Transition::asymmetric(
        Transition::opacity().springs(pair),
        Transition::opacity()
            .combined(Transition::scale(LEAVE_SCALE))
            .springs(pair),
    )
}
