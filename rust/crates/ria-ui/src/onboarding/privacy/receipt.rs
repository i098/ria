// Ported from ardia apps/browser/src/components/onboarding/PrivacyStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Receipt` (PrivacyStep.tsx:84-153): the itemized card over the mock window of the crash-report question, and the
//! lines that it lists.
//!
//! Changes from Ardia:
//! - The header says RIA: the product name in the copy is Ria.

use rune::{Align, Color, El, TextStyle, col, el, row, text};

use crate::onboarding::frame::choice_card::CARD_BORDER;
use crate::onboarding::frame::parts::colors;
use crate::onboarding::frame::tokens::{RECEIPT_STAMP, onboarding_type};
use crate::onboarding::preview_kit::tokens::hx;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, font, radius, space, tracking, weight, with_mono,
};

/// One line of the receipt: its label, the mark at its right edge and whether it draws dimmed (`line`,
/// PrivacyStep.tsx:87-99).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReceiptLine {
    pub label: &'static str,
    pub mark: &'static str,
    pub dimmed: bool,
}

/// The lines of the receipt for one sharing state, in the order of the card (`SENT` with `ALWAYS`, then `NEVER`;
/// PrivacyStep.tsx:78-80).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub sent: &'static [ReceiptLine],
    pub always: &'static [ReceiptLine],
    pub never: &'static [ReceiptLine],
}

/// `line` of the receipt (PrivacyStep.tsx:87).
const fn marked(label: &'static str, mark: &'static str, dimmed: bool) -> ReceiptLine {
    ReceiptLine {
        label,
        mark,
        dimmed,
    }
}

/// The receipt while sharing is off: the sent group is dimmed and marked `—`.
pub(super) const SHARING_OFF: Receipt = Receipt {
    sent: &[
        marked("Crash reports", "—", true),
        marked("Error types", "—", true),
        marked("Feature counts", "—", true),
        marked("Speed and memory", "—", true),
    ],
    always: &[marked("Daily open count", "SENT", false)],
    never: &[
        marked("Sites you visit", "NEVER", false),
        marked("What you type", "NEVER", false),
        marked("Your tabs", "NEVER", false),
        marked("Your name", "NEVER", false),
    ],
};

/// The receipt while sharing is on: the sent group is marked `SENT` and is not dimmed.
pub(super) const SHARING_ON: Receipt = Receipt {
    sent: &[
        marked("Crash reports", "SENT", false),
        marked("Error types", "SENT", false),
        marked("Feature counts", "SENT", false),
        marked("Speed and memory", "SENT", false),
    ],
    ..SHARING_OFF
};

/// `RECEIPT_WIDTH` (PrivacyStep.tsx:82).
const RECEIPT_WIDTH: f32 = 250.0;
/// The leader of a line (PrivacyStep.tsx:92): `".".repeat(40)`, cut where its space ends.
const LEADER: &str = "........................................";
/// The opacity of a dimmed line (PrivacyStep.tsx:88).
const DIMMED: f32 = 0.35;
/// The dash and the gap of a rule: React Native dashes a 1 pt border in runs of 3 pt.
const RULE_DASH: (f32, f32) = (3.0, 3.0);
/// `borderWidth` of the stamp (PrivacyStep.tsx:142).
const STAMP_BORDER: f32 = 1.5;

/// `Receipt` (PrivacyStep.tsx:84-153). `lines` are the lines of the card while sharing is `on`.
pub fn view(lines: Receipt, on: bool) -> El {
    let c = colors();
    let caption = with_mono(font(TypeSize::Caption));
    let bold = TextStyle {
        weight: weight(WeightName::Bold),
        ..caption
    };
    let rule = || {
        el().h(1.0)
            .border(1.0, c.row_border)
            .border_dash(RULE_DASH.0, RULE_DASH.1)
            .my(space::ML)
    };
    let stamp = if on { hx(RECEIPT_STAMP) } else { c.steps };
    col()
        .w(RECEIPT_WIDTH)
        .px(space::XL)
        .py(space::XL)
        .radius(radius(RadiusName::Control))
        .fill(c.card)
        .border(CARD_BORDER, c.row_border)
        .rotate(2.0_f32.to_radians())
        .child(
            text("RIA")
                .font(TextStyle {
                    tracking: tracking::WIDE,
                    ..bold
                })
                .color(c.title)
                .w_full()
                .align(Align::Center),
        )
        .child(
            text("ITEMIZED. UNLIKE SOME EXPENSES.")
                .font(with_mono(onboarding_type::receipt_small()))
                .color(c.subtitle)
                .w_full()
                .align(Align::Center)
                .mt(space::XS),
        )
        .child(rule())
        .child(group(
            lines.sent.iter().chain(lines.always),
            caption,
            c.title,
            c.steps,
        ))
        .child(rule())
        .child(group(lines.never.iter(), caption, c.title, c.steps))
        .child(rule())
        .child(
            row()
                .justify_between()
                .child(text("PERSONAL DATA").font(bold).color(c.title))
                .child(text("0.00").font(bold).color(c.title)),
        )
        .child(
            el().self_center()
                .mt(space::XL)
                .px(space::M)
                .py(space::XS)
                .border(STAMP_BORDER, stamp)
                .radius(radius(RadiusName::Hair))
                .rotate((-6.0_f32).to_radians())
                .child(
                    text(if on { "THANK YOU" } else { "NOT SHARED" })
                        .font(with_mono(onboarding_type::receipt_stamp()))
                        .color(stamp),
                ),
        )
}

/// The lines of one group, with a gap of `space.s` between them (PrivacyStep.tsx:121, :126).
fn group(
    lines: impl Iterator<Item = &ReceiptLine>,
    caption: TextStyle,
    title: Color,
    leader: Color,
) -> El {
    col()
        .gap(space::S)
        .children(lines.map(|l| line(l, caption, title, leader)))
}

/// `line` (PrivacyStep.tsx:87-99): the label, a dotted leader that is cut at its space and never wraps, and the mark.
fn line(l: &ReceiptLine, caption: TextStyle, title: Color, leader: Color) -> El {
    row()
        .center_y()
        .gap(space::S)
        .opacity(if l.dimmed { DIMMED } else { 1.0 })
        .child(text(l.label).font(caption).color(title))
        .child(
            text(LEADER)
                .font(caption)
                .color(leader)
                .max_lines(1)
                .grow(1.0)
                .shrink(),
        )
        .child(text(l.mark).font(caption).color(title))
}
