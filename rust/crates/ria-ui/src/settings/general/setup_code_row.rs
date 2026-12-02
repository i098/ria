// Ported from ardia apps/browser/src/components/settings/panes/SetupCodeRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SetupCodeRow`: the "Apply a setup code" row of Import.
//!
//! Changes from Ardia: `code` and `result` live in [`GeneralUi`]; typing clears the result as the field writes. The
//! code check is the one the onboarding step uses (`setup_code_step::with_setup_code`).

use rune::{El, TextEdit, Tx};

use super::GeneralUi;
use crate::host::Host;
use crate::onboarding::source::setup_code_step::{SETUP_CODE_PREFIX, with_setup_code};
use crate::settings::form::Row;
use crate::ui::controls::{FieldKeys, Push, TextField};
use crate::ui::theme::use_theme;

/// `SETUP_CODE_HINT` (SetupCodeRow.tsx:7).
const SETUP_CODE_HINT: &str = "Paste the code from the demo on ardia.dev to bring over the layout, look and pinned apps you picked there.";

/// `apply` (SetupCodeRow.tsx:12-18): nothing for a blank code; a good code clears the field.
fn apply<S: Host>(s: &mut S) {
    let ui = &mut s.ui_mut().general;
    let code = ui.setup_code.text.clone();
    if code.trim().is_empty() {
        return;
    }
    let applied = with_setup_code(|checker| checker.apply(&code));
    if applied.is_ok() {
        ui.setup_code = TextEdit::new("");
    }
    ui.setup_result = Some(applied);
}

/// `SetupCodeRow` (SetupCodeRow.tsx:9-34).
pub fn setup_code_row<S: Host>(ui: &GeneralUi) -> Option<El> {
    let theme = use_theme();
    let description = match &ui.setup_result {
        Some(Ok(lines)) => format!("Applied: {}.", lines.join(", ")),
        Some(Err(error)) => error.clone(),
        None => SETUP_CODE_HINT.to_owned(),
    };
    let placeholder = format!("{SETUP_CODE_PREFIX}…");
    let field = TextField::new(
        &ui.setup_code,
        |s: &mut S| {
            let ui = &mut s.ui_mut().general;
            ui.setup_result = None;
            &mut ui.setup_code
        },
        &placeholder,
    )
    .width(170.0)
    .keys(FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| apply(s))),
        ..FieldKeys::default()
    })
    .build(&theme);
    let empty = ui.setup_code.text.trim().is_empty();
    let button = Push::new("Apply").disabled(empty).build(&theme, apply::<S>);
    Row::<S>::new()
        .title("Apply a setup code")
        .description(description)
        .child(field)
        .child(button)
        .build()
}
