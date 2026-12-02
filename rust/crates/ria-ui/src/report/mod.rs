// Ported from ardia apps/browser/src/components/report/ReportSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Report a Problem sheet (`Route::ReportSheet`, issue #252): the form, the recording, the attachments, the
//! preview of what is sent and the sent view, over the synthetic store of [`source`].
//!
//! Changes from Ardia:
//! - The sheet opens as an overlay route of the window, so `useReportOpenIn(windowId)` is the route being shown.
//! - Closing a sheet that is sending asks nothing: the fixture never sends.

pub mod attached_row;
pub mod record_section;
pub mod report_preview;
pub mod report_sheet;
pub mod sent_view;
pub mod source;
pub mod tokens;

pub use source::{ReportAction, ReportSource};

use ria_state::report::Recording;
use rune::{Cx, El, el};

use crate::host::{Host, TabAction};
use crate::route::Route;
use crate::ui::controls::{Lit, TextButton, TextLook};
use crate::ui::primitives::{Role, Text};
use crate::ui::theme::{TypeSize, use_theme};

/// `ReportSheetHost` (ReportSheet.tsx:19-26): nothing while a recording runs, the sent view once sent, else the form.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let report = &state.ui().report;
    if matches!(
        report.store.recording,
        Recording::Starting | Recording::Recording { .. }
    ) {
        return el();
    }
    match &report.store.sent {
        Some(sent) => sent_view::view::<S>(sent),
        None => report_sheet::view::<S>(report),
    }
}

/// Runs `action` on the window's report and closes the sheet when it asks to.
pub fn act<S: Host>(state: &mut S, action: ReportAction) {
    if action == ReportAction::ViewIssue {
        let url = state
            .ui()
            .report
            .store
            .sent
            .as_ref()
            .and_then(|sent| sent.issue_url.clone());
        if let Some(url) = url {
            state.tab(TabAction::NewTab);
            state.tab(TabAction::Go(url));
        }
        return;
    }
    let ui = state.ui_mut();
    if ui.report.apply(action) {
        ui.overlays.retain(|shown| *shown != Route::ReportSheet);
    }
}

/// A text in `size` and `tone`.
fn label(content: impl Into<String>, size: TypeSize, tone: Role) -> El {
    Text::new(content).size(size).tone(tone).build()
}

/// `Button variant="text" look="link" pad="none"`.
fn link<S: Host>(title: &str, tone: Option<rune::Color>, action: ReportAction) -> El {
    let mut button = TextButton::new(title).look(TextLook::Link);
    button.pad = 0.0;
    if let Some(tone) = tone {
        button = button.tone(tone);
    }
    button.build(&use_theme(), &Lit::new(false), move |s: &mut S| {
        act(s, action.clone())
    })
}
