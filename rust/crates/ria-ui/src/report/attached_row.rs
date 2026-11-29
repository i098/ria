// Ported from ardia apps/browser/src/components/report/AttachedRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `AttachedRow` (AttachedRow.tsx:27-87): the summary of what is attached, and its checklist when open.
//!
//! Changes from Ardia:
//! - The row's hover fill is Rune's `hover` colour; `useHover` has no port.

use rune::{El, col, row};

use super::source::ReportSource;
use super::{ReportAction, act, label, link};
use crate::host::Host;
use crate::ui::controls::Checkbox;
use crate::ui::primitives::{Divider, Frame, Text, symbol};
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, space, use_theme};

const ROW_HEIGHT: f32 = 34.0;
const ITEM_HEIGHT: f32 = 26.0;
const GLYPH: f32 = 14.0;

/// `AttachedRow` (AttachedRow.tsx:27-51).
pub fn view<S: Host>(report: &ReportSource) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let open = report.store.attached_open;
    let (rows, summary) = report.attached();
    let glyph = |name: &str, size: f32, weight: WeightName| {
        rune::el().size(GLYPH, GLYPH).center().child(symbol(
            name,
            size,
            weight,
            roles.text_secondary,
        ))
    };
    let header = row()
        .w_full()
        .gap(space::M)
        .px(space::L)
        .h(ROW_HEIGHT)
        .items_center()
        .hover(roles.row_hover)
        .role("button")
        .expanded(open)
        .label(format!("Attached: {summary}. Preview"))
        .focusable(true)
        .on_press(move |s: &mut S| act(s, ReportAction::SetAttachedOpen(!open)))
        .child(glyph("paperclip", 12.0, WeightName::Regular))
        .child(label("Attached", TypeSize::Body, |r| r.text_secondary))
        .child(Text::new(summary).lines(1).build().grow(1.0).min_w(0.0))
        .child(
            Text::new("Preview")
                .weight(WeightName::Medium)
                .tone(|r| r.form_accent)
                .build(),
        )
        .child(glyph(
            if open { "chevron.up" } else { "chevron.down" },
            10.0,
            WeightName::Semibold,
        ));
    let mut frame = Frame::new()
        .fill(|r| r.group_fill)
        .border(|r| r.group_border)
        .radius(RadiusName::Panel)
        .build()
        .w_full()
        .clip_rounded(radius(RadiusName::Panel))
        .child(header);
    if open {
        frame = frame.child(Divider::new().build()).child(list::<S>(rows));
    }
    frame
}

/// `AttachedList` (AttachedRow.tsx:53-78).
fn list<S: Host>(rows: Vec<super::source::AttachedItem>) -> El {
    let theme = use_theme();
    let mut list = col().w_full().px(space::L).py(space::M).child(
        Text::new("Sent with this report")
            .size(TypeSize::Small)
            .weight(WeightName::Semibold)
            .tone(|r| r.text_secondary)
            .build()
            .mb(space::XS),
    );
    for item in rows {
        let (key, on, disabled) = (item.key, item.on, item.disabled);
        let mut check = Checkbox::new(on);
        if disabled {
            check = check.disabled();
        }
        let mut line = row()
            .w_full()
            .gap(space::M)
            .h(ITEM_HEIGHT)
            .items_center()
            .child(check.build(
                &theme,
                Some(move |s: &mut S, on, _| act(s, ReportAction::SetAttach(key, on))),
            ))
            .child(
                Text::new(item.title)
                    .tone(if disabled {
                        |r| r.text_tertiary
                    } else {
                        |r| r.text_primary
                    })
                    .build(),
            )
            .child(
                Text::new(item.detail)
                    .size(TypeSize::Small)
                    .tone(|r| r.text_tertiary)
                    .lines(1)
                    .build()
                    .grow(1.0)
                    .min_w(0.0)
                    .align(rune::Align::End),
            );
        if !disabled {
            line = line.on_press(move |s: &mut S| act(s, ReportAction::SetAttach(key, !on)));
        }
        list = list.child(line);
    }
    list.child(row().mt(space::S).child(link::<S>(
        "Preview everything that's sent",
        None,
        ReportAction::SetPreview(true),
    )))
}
