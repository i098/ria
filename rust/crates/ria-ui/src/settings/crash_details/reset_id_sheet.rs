// Ported from ardia apps/browser/src/components/settings/panes/ShareDiagnostics.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ResetIdSheet` (ShareDiagnostics.tsx:103-124): the small sheet that resets the anonymous ID.
//!
//! Changes from Ardia:
//! - The `done` state of the sheet lives in this module, as the sheet slot keeps only the builder; [`show`] clears it,
//!   as Ardia mounts a new sheet.
//! - `resetAnonymousId` is synchronous in the placeholder store, so the confirm press shows the new name at once.

use std::cell::RefCell;
use std::rc::Rc;

use rune::{El, col};

use super::identity_for;
use super::placeholder::{identity_copy, with_telemetry};
use crate::host::Host;
use crate::settings::window::SettingsUi;
use crate::settings::window::sheet::{close_settings_sheet, show_settings_sheet};
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::dialog::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::theme::use_theme;

thread_local! {
    /// `done` (ShareDiagnostics.tsx:104): the name of the new ID once reset.
    static DONE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// `showSettingsSheet(<ResetIdSheet />)`: open a fresh sheet.
pub fn show<S: Host>(ui: &mut SettingsUi) {
    DONE.with(|done| done.borrow_mut().take());
    show_settings_sheet(ui, Rc::new(view::<S>));
}

/// `reset` (ShareDiagnostics.tsx:105-108): make a new ID and keep its name.
pub fn reset() {
    let id = with_telemetry(|t| t.reset_anonymous_id());
    DONE.with(|done| *done.borrow_mut() = Some(identity_for(&id).name));
}

fn close<S: Host>(s: &mut S) {
    close_settings_sheet(&mut s.ui_mut().settings);
}

/// `ResetIdSheet` (ShareDiagnostics.tsx:103-124).
pub fn view<S: Host>() -> El {
    let theme = use_theme();
    let done = DONE.with(|done| done.borrow().clone());
    let subtitle = match &done {
        Some(name) => identity_copy::reset_done(name),
        None => identity_copy::RESET_BODY.to_owned(),
    };
    let actions = match done {
        Some(_) => vec![
            Push::new("Done")
                .kind(PushKind::Primary)
                .build(&theme, close::<S>),
        ],
        None => vec![
            Push::new("Cancel").build(&theme, close::<S>),
            Push::new(identity_copy::RESET_CONFIRM)
                .kind(PushKind::Destructive)
                .build(&theme, |_: &mut S| reset()),
        ],
    };
    sheet::<S>(SheetSize::S, true, |s: &mut S, _| close(s)).build("reset-id-sheet", || {
        col()
            .w_full()
            .child(dialog_title(
                identity_copy::RESET_TITLE,
                None,
                Some(Subtitle::Text(subtitle)),
            ))
            .child(dialog_actions(None, None, actions))
    })
}
