// Ported from ardia apps/browser/src/components/report/ReportSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ReportForm` (ReportSheet.tsx:28-169): the header with the kinds, the title and description, the recording, the
//! attachments, the 14-day sharing choice, the contact and the footer with Send.
//!
//! Changes from Ardia:
//! - Enter in the title or contact field sends, as Enter on the dialog does; the description takes Enter as a new line.

use ria_state::report::UploadState;
use rune::{El, col, row};

use super::source::{DraftField, REPORT_KINDS, ReportSource, kind_value, title_counter};
use super::{ReportAction, act, label, record_section, report_preview, tokens};
use crate::host::Host;
use crate::ui::controls::{
    Checkbox, Close, CloseLook, FieldKeys, Push, PushKind, SegmentOption, Segmented, TextField,
};
use crate::ui::floating::{Dialog, SheetSize};
use crate::ui::primitives::{ProgressTrack, Text};
use crate::ui::theme::{TypeSize, WeightName, space, use_theme};

const FOOTER_NOTE: &str = "Your title and description become a public GitHub issue. Recordings, contact and details stay private.";

/// `ReportForm` (ReportSheet.tsx:28-54): the wide dialog, or the preview of what is sent.
pub fn view<S: Host>(report: &ReportSource) -> El {
    Dialog::<S>::new(SheetSize::Xl)
        .animated(true)
        .on_dismiss(|s: &mut S, _| act(s, ReportAction::Close))
        .on_submit(|s: &mut S, _| act(s, ReportAction::Send))
        .build("report-sheet", || {
            if report.store.preview {
                return report_preview::view::<S>(report);
            }
            let mut form = col()
                .w_full()
                .child(header::<S>(report))
                .children(fields::<S>(report));
            if report.can_record {
                form = form.child(record_section::view::<S>(report).mt(space::L));
            }
            form = form.child(super::attached_row::view::<S>(report).mt(space::L));
            if !report.sharing {
                form = form.child(watch::<S>(report));
            }
            form.child(contact::<S>(report)).child(footer::<S>(report))
        })
}

/// `Header` (ReportSheet.tsx:56-67).
fn header<S: Host>(report: &ReportSource) -> El {
    let theme = use_theme();
    let options = REPORT_KINDS
        .iter()
        .map(|(_, value, title)| SegmentOption::new(value, title))
        .collect();
    row()
        .w_full()
        .gap(space::L)
        .items_center()
        .child(
            Text::new("Report a Problem")
                .size(TypeSize::Title)
                .weight(WeightName::Semibold)
                .build()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            Segmented::new("report-kind", options, kind_value(report.store.draft.kind)).build(
                &theme,
                |s: &mut S, value| {
                    if let Some((kind, ..)) = REPORT_KINDS.iter().find(|(_, v, _)| *v == value) {
                        act(s, ReportAction::SetKind(*kind));
                    }
                },
            ),
        )
        .child(
            Close::new(CloseLook::Panel)
                .tooltip("Close")
                .build(&theme, |s: &mut S| act(s, ReportAction::Close)),
        )
}

/// `FieldHint` (ReportSheet.tsx:76-81).
fn hint(hint: Option<&str>) -> Option<El> {
    hint.map(|hint| {
        Text::new(hint)
            .size(TypeSize::Small)
            .weight(WeightName::Medium)
            .tone(|r| r.destructive)
            .build()
    })
}

/// The label row over a field (ReportSheet.tsx:88-91, 99-102).
fn field_label(title: &str, field_hint: Option<&str>) -> El {
    row()
        .w_full()
        .gap(space::M)
        .items_end()
        .mb(space::S)
        .child(
            Text::new(title)
                .weight(WeightName::Medium)
                .tone(|r| r.text_secondary)
                .build()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(hint(field_hint))
}

/// Enter in a one-line field sends.
fn send_keys<S: Host>() -> FieldKeys<S> {
    FieldKeys {
        submit: Some(Box::new(|s: &mut S, _, _| act(s, ReportAction::Send))),
        ..FieldKeys::default()
    }
}

/// `Fields` (ReportSheet.tsx:83-110).
fn fields<S: Host>(report: &ReportSource) -> [El; 4] {
    let theme = use_theme();
    let title_hint = report.hint(DraftField::Title);
    let description_hint = report.hint(DraftField::Description);
    let counter = title_counter(&report.title.text);
    let counter_text = Text::new(format!("{}/{}", counter.count, counter.max))
        .size(TypeSize::Small)
        .weight(if counter.full {
            WeightName::Semibold
        } else {
            WeightName::Regular
        })
        .tone(if counter.full {
            |r| r.destructive
        } else {
            |r| r.text_tertiary
        })
        .build()
        .label(format!("{} of {} characters", counter.count, counter.max));
    let mut title = TextField::new(
        &report.title,
        |s: &mut S| &mut s.ui_mut().report.title,
        "Sidebar tabs flicker after waking from sleep",
    )
    .autofocus()
    .keys(send_keys());
    if counter.full || title_hint.is_some() {
        title = title.invalid();
    }
    let mut description = TextField::new(
        &report.description,
        |s: &mut S| &mut s.ui_mut().report.description,
        "What did you do, what did you expect, what happened instead?",
    )
    .multiline();
    if description_hint.is_some() {
        description = description.invalid();
    }
    [
        field_label("Title", title_hint)
            .child(counter_text)
            .mt(space::XL),
        title.build(&theme),
        field_label("What happened?", description_hint).mt(space::L),
        description.build(&theme),
    ]
}

/// `Watch` (ReportSheet.tsx:112-126): offered only while diagnostic sharing is off.
fn watch<S: Host>(report: &ReportSource) -> El {
    let theme = use_theme();
    let on = report.store.draft.watch;
    row()
        .w_full()
        .gap(space::M)
        .items_start()
        .mt(space::L)
        .child(
            Checkbox::new(on)
                .build(
                    &theme,
                    Some(|s: &mut S, on, _| act(s, ReportAction::SetWatch(on))),
                )
                .label("Help confirm the fix"),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    Text::new("Help confirm the fix: share crash reports and usage for 14 days")
                        .build()
                        .on_press(move |s: &mut S| act(s, ReportAction::SetWatch(!on))),
                )
                .child(label(
                    format!("Turns itself off on {}.", report.watch_end()),
                    TypeSize::Small,
                    |r| r.text_secondary,
                )),
        )
}

/// `Contact` (ReportSheet.tsx:128-140).
fn contact<S: Host>(report: &ReportSource) -> El {
    let theme = use_theme();
    let contact_hint = report.hint(DraftField::Contact);
    let mut field = TextField::new(
        &report.contact,
        |s: &mut S| &mut s.ui_mut().report.contact,
        "@handle or email, if you'd like a reply",
    )
    .keys(send_keys());
    if contact_hint.is_some() {
        field = field.invalid();
    }
    row()
        .w_full()
        .gap(space::L)
        .items_center()
        .mt(space::L)
        .child(
            Text::new("Contact")
                .weight(WeightName::Medium)
                .tone(|r| r.text_secondary)
                .build()
                .w(tokens::LABEL_WIDTH),
        )
        .child(field.build(&theme).grow(1.0).min_w(0.0))
        .children(hint(contact_hint))
}

/// `Footer` (ReportSheet.tsx:142-166): the upload progress, the failure or the public note, then Cancel and Send.
fn footer<S: Host>(report: &ReportSource) -> El {
    let theme = use_theme();
    let upload = &report.store.upload;
    let busy = report.busy();
    let failed = match upload {
        UploadState::Failed { message, .. } => Some(message.as_str()),
        _ => None,
    };
    let status = if busy {
        let (text, value) = match upload {
            UploadState::Creating => ("Sending…".to_owned(), 0.02),
            UploadState::Completing { .. } => ("Finishing…".to_owned(), report.upload_fraction()),
            _ => (
                format!("Uploading… {}%", (report.upload_fraction() * 100.0).round()),
                report.upload_fraction(),
            ),
        };
        col()
            .gap(space::XS)
            .child(label(text, TypeSize::Small, |r| r.text_secondary))
            .child(ProgressTrack::new(value).tone(|r| r.form_accent).build())
    } else if let Some(message) = failed {
        label(message, TypeSize::Small, |r| r.destructive)
    } else {
        label(FOOTER_NOTE, TypeSize::Caption, |r| r.text_secondary)
    };
    let send_title = if failed.is_some() {
        "Try Again"
    } else if busy {
        "Sending…"
    } else {
        "Send"
    };
    row()
        .w_full()
        .gap(space::M)
        .items_center()
        .mt(space::XL)
        .child(col().grow(1.0).min_w(0.0).child(status))
        .child(Push::new("Cancel").build(&theme, |s: &mut S| act(s, ReportAction::Close)))
        .child(
            Push::new(send_title)
                .kind(PushKind::Primary)
                .disabled(!report.may_send())
                .build(&theme, |s: &mut S| act(s, ReportAction::Send)),
        )
}
