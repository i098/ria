// Ported from ardia apps/browser/src/components/report/SentView.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SentView` (SentView.tsx:9-56): the reference of the sent report, its issue, the made-up name and the watch.
//!
//! Changes from Ardia:
//! - `AnonymousAvatar` (components/settings) is drawn here as a gradient disc of the avatar's three colours.

use ria_state::report::{SentReport, SentReportAvatar};
use rune::{Color, El, col, el, row};

use super::source::format_day;
use super::{ReportAction, act, label, link, tokens};
use crate::host::Host;
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::{Dialog, SheetSize};
use crate::ui::primitives::{Frame, Text, dot, symbol};
use crate::ui::theme::{RadiusName, TypeSize, WeightName, capsule, space, use_theme};

/// `AnonymousAvatar` (AnonymousAvatar.tsx): the avatar's colours along its angle, in a disc.
fn avatar(avatar: &SentReportAvatar, size: f32) -> El {
    let (a, b, c) = &avatar.colors;
    let color = |hex: &str| rune::color::hex(hex).unwrap_or(Color::BLACK);
    el().size(size, size)
        .radius(capsule(size))
        .clip_rounded(capsule(size))
        .linear_gradient(
            avatar.angle.0 as f32,
            [(0.0, color(a)), (0.5, color(b)), (1.0, color(c))],
        )
}

pub fn view<S: Host>(sent: &SentReport) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    Dialog::<S>::new(SheetSize::L)
        .animated(true)
        .on_dismiss(|s: &mut S, _| act(s, ReportAction::Finish))
        .on_submit(|s: &mut S, _| act(s, ReportAction::Finish))
        .build("report-sent", || {
            let check = symbol("checkmark", tokens::SENT_GLYPH, WeightName::Bold, roles.on_accent);
            let mut head = col()
                .w_full()
                .items_center()
                .child(dot(tokens::SENT_ICON, roles.success, None, Some(el().size(tokens::SENT_ICON, tokens::SENT_ICON).center().child(check))))
                .child(
                    Text::new(format!("Sent · {}", sent.id))
                        .size(TypeSize::Large)
                        .weight(WeightName::Semibold)
                        .build()
                        .mt(space::L),
                )
                .child(label("Thanks. Every report gets read and tracked.", TypeSize::Body, |r| r.text_secondary).mt(space::XS));
            if sent.issue_url.is_some() {
                let title = match &sent.issue_number {
                    Some(n) => format!("View on GitHub · #{}", n.0),
                    None => "View on GitHub".into(),
                };
                head = head.child(row().mt(space::XS).child(link::<S>(&title, None, ReportAction::ViewIssue)));
            }
            let name = row()
                .child(Text::new("You appear to us as ").build())
                .child(Text::new(sent.name.clone()).weight(WeightName::Semibold).build());
            let identity = Frame::new()
                .row()
                .gap(space::L)
                .pad(space::L)
                .fill(|r| r.group_fill)
                .border(|r| r.group_border)
                .radius(RadiusName::Panel)
                .build()
                .w_full()
                .items_center()
                .mt(space::XL)
                .child(avatar(&sent.avatar, tokens::AVATAR))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(name)
                        .child(label("A made-up name. No account, no email.", TypeSize::Small, |r| r.text_secondary)),
                );
            let mut body = col().w_full().child(head).child(identity);
            if let Some(until) = &sent.watch_until {
                let day = format_day(until.0);
                let note = if sent.watch_turns_off {
                    format!("Crash reports and usage are shared until {day} to confirm the fix, then sharing turns itself off. Stop early in Settings › Privacy.")
                } else {
                    format!("We'll watch for this problem until {day}.")
                };
                body = body.child(
                    Text::new(note)
                        .size(TypeSize::Small)
                        .tone(|r| r.text_secondary)
                        .build()
                        .align(rune::Align::Center)
                        .mt(space::L),
                );
            }
            body.child(
                col().items_center().mt(space::XL).child(
                    Push::new("Done")
                        .kind(PushKind::Primary)
                        .build(&theme, |s: &mut S| act(s, ReportAction::Finish)),
                ),
            )
        })
}
