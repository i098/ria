// Ported from ardia apps/browser/src/components/report/RecordSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `RecordSection` (RecordSection.tsx:14-191): record the problem, the saved clip and its player, the trace choice
//! for a slow report and the choice to include web pages.
//!
//! Changes from Ardia:
//! - The fixture's clip has no thumbnail file, so the thumbnail is the black plate Ardia shows without one.

use ria_state::report::{Recording, ReportDraftKind, Trace};
use rune::{El, SurfaceFit, col, el, row};

use super::source::{ReportSource, TRACE_MAX_SECONDS, format_bytes, format_duration};
use super::{ReportAction, act, label, link, tokens};
use crate::host::Host;
use crate::ui::controls::{Checkbox, Lit, Push, TextButton, TextLook};
use crate::ui::primitives::{Frame, Text, dot, spinner, symbol};
use crate::ui::theme::{RadiusName, TypeSize, WeightName, ink, radius, space, use_theme};

const RECORD_HINT: &str = "Records this window, its Picture in Picture and the menus and prompts it opens. Never your other windows. Reports with a recording get fixed first.";
const PAGES_WARNING: &str = "Pages and Picture in Picture videos can show private things like email, messages or bank details. Only include them if nothing sensitive is on screen. Tab names, addresses and what Ria itself shows about a page, like suggestions and media controls, always show. WebKit pages with audio or video, where streaming services play, stay black. You'll watch it before it's sent.";
const PRIVATE_NOTE: &str = "Pages always stay hidden when you record a private window. Tab names and addresses still show.";

/// `RecordSection` (RecordSection.tsx:14-54).
pub fn view<S: Host>(report: &ReportSource) -> El {
    let draft = &report.store.draft;
    let recorded = matches!(report.store.recording, Recording::Ready { .. });
    let top = match &report.store.recording {
        Recording::Ready { .. } => recorded_view::<S>(report),
        Recording::Saving { .. } => row()
            .w_full()
            .gap(space::M)
            .items_center()
            .child(spinner(14.0))
            .child(label("Saving the recording…", TypeSize::Body, |r| {
                r.text_secondary
            })),
        other => {
            let (hint, failed) = match other {
                Recording::Failed { message } => (message.as_str(), true),
                _ => (RECORD_HINT, false),
            };
            row()
                .w_full()
                .gap(space::L)
                .items_center()
                .child(
                    Push::new("Record the problem")
                        .icon("record.circle")
                        .build(&use_theme(), |s: &mut S| {
                            act(s, ReportAction::StartRecording)
                        }),
                )
                .child(
                    Text::new(hint)
                        .size(TypeSize::Small)
                        .tone(if failed {
                            |r| r.destructive
                        } else {
                            |r| r.text_secondary
                        })
                        .build()
                        .grow(1.0)
                        .min_w(0.0),
                )
        }
    };
    let mut section = Frame::new()
        .fill(|r| r.group_fill)
        .border(|r| r.group_border)
        .radius(RadiusName::Panel)
        .pad(space::L)
        .gap(space::ML)
        .build()
        .w_full()
        .child(top);
    if draft.kind == ReportDraftKind::Slow {
        section = section.child(trace_row::<S>(report, recorded));
    }
    section.child(pages_choice::<S>(
        draft.include_pages && !report.private_window,
        recorded,
        report.private_window,
    ))
}

/// `Recorded` (RecordSection.tsx:56-126): the thumbnail and summary, or the player while watching.
fn recorded_view<S: Host>(report: &ReportSource) -> El {
    let Recording::Ready {
        seconds,
        bytes,
        include_pages,
        picture_in_picture,
        ..
    } = &report.store.recording
    else {
        return el();
    };
    let theme = use_theme();
    // The checklist hides the player (RecordSection.tsx:36).
    let watching = report.watching && !report.store.attached_open;
    let mut remove = TextButton::new("Remove")
        .look(TextLook::Link)
        .tone(theme.roles.destructive);
    remove.pad = space::M;
    let actions = row()
        .gap(space::L)
        .items_center()
        .mt(space::XS)
        .child(link::<S>(
            if watching { "Hide" } else { "Watch" },
            None,
            ReportAction::Watch(!watching),
        ))
        .child(link::<S>(
            "Record again",
            None,
            ReportAction::StartRecording,
        ))
        .child(remove.build(&theme, &Lit::new(false), |s: &mut S| {
            act(s, ReportAction::DiscardRecording)
        }));
    let summary = format!(
        "Recording · {} · {}{}",
        format_duration(seconds.0),
        if *include_pages {
            "pages included"
        } else {
            "pages hidden"
        },
        if picture_in_picture.unwrap_or(false) {
            " · with Picture in Picture"
        } else {
            ""
        },
    );
    let summary = Text::new(summary).weight(WeightName::Semibold);
    if watching {
        let mut player = el()
            .h(tokens::PLAYER_HEIGHT)
            .w_full()
            .fill(ink::BLACK)
            .clip_rounded(radius(RadiusName::Tile));
        if let Some(clip) = &report.player {
            player = player.video(clip, SurfaceFit::Fit);
        }
        return col().w_full().gap(space::M).child(player).child(
            row()
                .w_full()
                .gap(space::M)
                .items_center()
                .child(summary.build().grow(1.0).min_w(0.0))
                .child(actions),
        );
    }
    let badge = Text::new(format_duration(seconds.0))
        .size(TypeSize::Tiny)
        .weight(WeightName::Semibold)
        .color(ink::WHITE)
        .build()
        .fill(theme.roles.scrim)
        .px(space::XS)
        .radius(radius(RadiusName::Control))
        .pin(None, Some(space::XS), Some(space::XS), None);
    let thumbnail = el()
        .size(tokens::THUMBNAIL_WIDTH, tokens::THUMBNAIL_HEIGHT)
        .fill(ink::BLACK)
        .clip_rounded(radius(RadiusName::Tile))
        .child(badge);
    row()
        .w_full()
        .gap(space::L)
        .items_center()
        .child(thumbnail)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(summary.build())
                .child(label(
                    format!(
                        "{} · You'll watch it before it's sent.",
                        format_bytes(bytes.0 as u64)
                    ),
                    TypeSize::Small,
                    |r| r.text_secondary,
                ))
                .child(actions),
        )
}

/// `TraceRow` (RecordSection.tsx:128-150).
fn trace_row<S: Host>(report: &ReportSource, locked: bool) -> El {
    let theme = use_theme();
    let status = match &report.store.trace {
        Trace::Ready { seconds, bytes, .. } => format!(
            "Trace attached · {} s · {}",
            seconds.0.round(),
            format_bytes(bytes.0 as u64)
        ),
        Trace::Tracing => "Recording a trace…".into(),
        Trace::Saving => "Saving the trace…".into(),
        Trace::Failed => "The trace couldn't be recorded.".into(),
        Trace::None => format!(
            "Records what the engine does for up to {TRACE_MAX_SECONDS} seconds while you record."
        ),
    };
    let failed = report.store.trace == Trace::Failed;
    let mut check = Checkbox::new(report.store.draft.trace);
    if locked {
        check = check.disabled();
    }
    row()
        .w_full()
        .gap(space::M)
        .items_start()
        .child(
            check
                .build(
                    &theme,
                    Some(|s: &mut S, on, _| act(s, ReportAction::SetTrace(on))),
                )
                .label("Record a performance trace"),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(Text::new("Record a performance trace").build())
                .child(label(
                    status,
                    TypeSize::Small,
                    if failed {
                        |r| r.destructive
                    } else {
                        |r| r.text_secondary
                    },
                )),
        )
}

/// `PagesChoice` (RecordSection.tsx:152-182).
fn pages_choice<S: Host>(on: bool, locked: bool, private_window: bool) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let mut check = Checkbox::new(on);
    if locked || private_window {
        check = check.disabled();
    }
    let note = if private_window {
        label(PRIVATE_NOTE, TypeSize::Small, |r| r.text_secondary).mt(space::XXS)
    } else if locked {
        row()
            .gap(space::XS)
            .items_center()
            .child(el().size(12.0, 12.0).center().child(symbol(
                "lock",
                10.0,
                WeightName::Regular,
                roles.text_tertiary,
            )))
            .child(label(
                "Applies to the next recording ·",
                TypeSize::Small,
                |r| r.text_secondary,
            ))
            .child(link::<S>(
                "Record again",
                None,
                ReportAction::StartRecording,
            ))
    } else {
        label(PAGES_WARNING, TypeSize::Small, |r| r.text_secondary).mt(space::XXS)
    };
    let mut choice = row()
        .w_full()
        .gap(space::M)
        .items_start()
        .child(
            check
                .build(
                    &theme,
                    Some(|s: &mut S, on, _| act(s, ReportAction::SetIncludePages(on))),
                )
                .label("Include web pages"),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    Text::new("Include web pages")
                        .tone(if locked {
                            |r| r.text_secondary
                        } else {
                            |r| r.text_primary
                        })
                        .build(),
                )
                .child(note),
        );
    // The warning dot of a recording that will show pages (RecordSection.tsx:180).
    if on && !locked {
        choice = choice.child(dot(tokens::RECORD_DOT, roles.warning, None, None).mt(space::XS));
    }
    choice
}
