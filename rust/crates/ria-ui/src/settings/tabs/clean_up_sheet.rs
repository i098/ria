// Ported from ardia apps/browser/src/components/settings/panes/Tabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `CustomCleanUpSheet` (Tabs.tsx:297-345): the sheet that sets a clean-up time of your own.
//!
//! Changes from Ardia:
//! - The `useState` values live in [`CleanUpSheet`], in [`super::TabsUi`], because a text field edits a `TextEdit`
//!   of the host state. `showSettingsSheet` and `closeSettingsSheet` set and clear [`super::TabsUi::clean_up`].
//! - `selectOnFocus`: the amount opens with all of its text selected. The field takes focus when it opens
//!   (`autoFocus`), so the text is selected when it first has focus.

use ria_core::identity::telemetry_wire::js_number_to_string;
use ria_state::kernel::Number;
use ria_state::shared::time::{DurationUnit, duration_minutes, duration_parts};
use rune::{El, TextEdit, Tx, col, el, row};

use super::TabsUi;
use super::placeholder::update_settings;
use crate::host::Host;
use crate::ui::controls::{FieldKeys, PickOption, PopUp, Push, PushKind, TextField};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// `DURATION_UNITS` (Tabs.tsx:75-79).
const DURATION_UNITS: [(DurationUnit, &str, &str); 3] = [
    (DurationUnit::Minutes, "minutes", "Minutes"),
    (DurationUnit::Hours, "hours", "Hours"),
    (DurationUnit::Days, "days", "Days"),
];

/// The red note of a bad amount (Tabs.tsx:336).
pub const INVALID_AMOUNT: &str = "Enter a number above zero, up to 365 days.";

/// The state of the open sheet: `amount`, `unit` and `invalid` (Tabs.tsx:298-301).
#[derive(Clone)]
pub struct CleanUpSheet {
    pub amount: TextEdit,
    pub unit: DurationUnit,
    pub invalid: bool,
}

/// `showSettingsSheet(<CustomCleanUpSheet minutes={minutes} />)`: the sheet, prefilled from `minutes`.
pub fn show_clean_up_sheet(ui: &mut TabsUi, minutes: f64) {
    let (amount, unit) = duration_parts(minutes);
    let text = js_number_to_string(amount);
    let mut amount = TextEdit::new(text.clone());
    amount.set_selection(0, text.len());
    ui.clean_up = Some(CleanUpSheet {
        amount,
        unit,
        invalid: false,
    });
}

/// `closeSettingsSheet`.
fn close<S: Host>(s: &mut S) {
    s.ui_mut().tabs_pane.clean_up = None;
}

/// `save` (Tabs.tsx:302-307): a bad amount shows the note; a good one is written and closes the sheet.
fn save<S: Host>(s: &mut S) {
    let Some(sheet) = &mut s.ui_mut().tabs_pane.clean_up else {
        return;
    };
    match duration_minutes(&sheet.amount.text, sheet.unit) {
        None => sheet.invalid = true,
        Some(chosen) => {
            update_settings(|s| s.clean_up_inactive_tabs_after_minutes = Some(Number(chosen)));
            close(s);
        }
    }
}

/// The sheet's state while it shows; the handlers run only then.
fn sheet_mut<S: Host>(s: &mut S) -> &mut CleanUpSheet {
    s.ui_mut()
        .tabs_pane
        .clean_up
        .as_mut()
        .expect("the clean-up sheet is open")
}

/// `CustomCleanUpSheet` (Tabs.tsx:297-345).
pub fn view<S: Host>(state: &CleanUpSheet) -> El {
    let theme = use_theme();
    let unit = DURATION_UNITS
        .iter()
        .find(|(u, _, _)| *u == state.unit)
        .map_or("days", |&(_, value, _)| value);
    let fields = row()
        .mt(space::L)
        .items_center()
        .gap(space::M)
        .child(
            TextField::new(
                &state.amount,
                |s: &mut S| {
                    // Typing clears the note (Tabs.tsx:314-317).
                    let sheet = sheet_mut(s);
                    sheet.invalid = false;
                    &mut sheet.amount
                },
                "",
            )
            .autofocus()
            .width(80.0)
            .keys(FieldKeys {
                submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| save(s))),
                escape: Some(Box::new(|s: &mut S, _: &mut Tx| close(s))),
                ..FieldKeys::default()
            })
            .build(&theme),
        )
        .child(
            PopUp::new(
                "tabs-clean-up-unit",
                unit,
                DURATION_UNITS
                    .iter()
                    .map(|&(_, value, title)| PickOption::new(value, title))
                    .collect(),
            )
            .min_width(110.0)
            .build(&theme, |s: &mut S, picked| {
                if let Some(&(next, _, _)) = DURATION_UNITS.iter().find(|(_, v, _)| *v == picked) {
                    let sheet = sheet_mut(s);
                    sheet.unit = next;
                    sheet.invalid = false;
                }
            }),
        );
    let mut body = col()
        .w_full()
        .child(dialog_title(
            "Custom Clean Up Time",
            None,
            Some(Subtitle::Text("Close unused tabs after:".to_owned())),
        ))
        .child(fields);
    if state.invalid {
        body = body.child(
            Text::new(INVALID_AMOUNT)
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::L),
        );
    }
    body = body.child(dialog_actions(
        None,
        None,
        vec![
            Push::new("Cancel").build(&theme, close::<S>),
            Push::new("Save")
                .kind(PushKind::Primary)
                .build(&theme, save::<S>),
        ],
    ));
    el().key("tabs-clean-up").w_full().h_full().child(
        sheet::<S>(SheetSize::S, false, |s: &mut S, _| close(s))
            .build("tabs-clean-up-sheet", || body),
    )
}
