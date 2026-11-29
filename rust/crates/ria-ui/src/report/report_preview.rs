// Ported from ardia apps/browser/src/components/report/ReportPreview.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ReportPreview` (ReportPreview.tsx:10-58): exactly what leaves the Mac when the user presses Send.

use rune::{El, ScrollSpec, col, row, text};

use super::source::{ReportSource, format_bytes};
use super::{ReportAction, act, label, tokens};
use crate::host::Host;
use crate::ui::controls::Push;
use crate::ui::floating::{Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::Text;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, font, hairline, radius, space, use_theme, with_mono,
};

const SUBTITLE: &str = "Exactly what leaves your Mac when you press Send. Only the title, description, kind and version go to the public GitHub issue.";

/// A small monospaced text the user can select.
fn mono(content: impl Into<String>) -> El {
    text(content)
        .font(with_mono(font(TypeSize::Small)))
        .color(use_theme().roles.text_primary)
        .selectable(true)
        .wrap()
        .shrink()
}

fn heading(title: &str) -> El {
    Text::new(title)
        .size(TypeSize::Small)
        .weight(WeightName::Semibold)
        .tone(|r| r.text_secondary)
        .build()
}

pub fn view<S: Host>(report: &ReportSource) -> El {
    let theme = use_theme();
    let files = report.files();
    let mut body = col()
        .w_full()
        .padding(space::L)
        .child(heading("Report"))
        .child(mono(report.payload()))
        .child(heading("Files").mt(space::L));
    if files.is_empty() {
        body = body.child(label("None", TypeSize::Small, |r| r.text_secondary));
    }
    for file in files {
        body = body.child(row().gap(space::M).child(mono(file.name)).child(label(
            format_bytes(file.bytes),
            TypeSize::Small,
            |r| r.text_secondary,
        )));
    }
    let viewport = col()
        .key("report-preview")
        .h(tokens::PREVIEW_HEIGHT)
        .w_full()
        .mt(space::XL)
        .radius(radius(RadiusName::Tile))
        .fill(theme.roles.group_fill)
        .border(hairline::PANEL.max(1.0), theme.roles.group_border)
        .clip_rounded(radius(RadiusName::Tile))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body);
    col()
        .w_full()
        .child(dialog_title(
            "What's sent",
            None,
            Some(Subtitle::Text(SUBTITLE.into())),
        ))
        .child(viewport)
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Back")
                    .build(&theme, |s: &mut S| act(s, ReportAction::SetPreview(false))),
            ],
        ))
}
