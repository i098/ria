// Ported from ardia apps/browser/src/components/settings/panes/ProfileAutofill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `CardSheet` (`ProfileAutofill.tsx:204-294`): the Add Card sheet and the sheet of a saved card, with the hidden
//! number, its reveal and copy, the expiry pop-ups and the invalid-number error.
//!
//! Changes from Ardia:
//! - The fields live in [`AutofillUi`], so [`open`] fills them in place of the sheet's `useState`.
//! - The number field keeps the text as typed: a `TextField` has no change hook to regroup it on each key. The
//!   digits of the text (at most 19) are what the sheet checks and saves, and a revealed number shows grouped.
//! - The pop-up values are `&'static str`, so the years come from [`YEARS`].
//! - Copy Card Number copies the digits as a secret: clipboard histories skip it and it clears after a minute.

use std::sync::LazyLock;
use std::time::Duration;

use rune::{El, Tx, col, row};

use super::address_sheet::{FIELD_WIDTH, sheet_buttons};
use super::placeholder::{Card, CardInput, card_digits, format_card_number, today};
use super::profile_autofill::{card_title, network_badge};
use super::{AutofillUi, Sheet, autofill};
use crate::host::Host;
use crate::settings::form::{Row, group};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, PickOption, PopUp, TextField};
use crate::ui::floating::{SheetSize, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// The room the copy button takes beside the number field.
const COPY_ROOM: f32 = 28.0;
/// `minWidth={90}` of the expiry pop-ups.
const POP_UP_MIN: f32 = 90.0;
/// How long the copied number stays on the clipboard.
const COPY_CLEAR: Duration = Duration::from_secs(60);
const INVALID: &str = "That isn't a valid card number.";

const MONTH_VALUES: [&str; 12] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
];
const MONTH_TITLES: [&str; 12] = [
    "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12",
];

/// The first year of [`YEARS`].
const FIRST_YEAR: i32 = 1970;
/// The years a pop-up can show, from [`FIRST_YEAR`] to 2199, as `'static` text.
static YEARS: LazyLock<Vec<String>> =
    LazyLock::new(|| (FIRST_YEAR..2200).map(|y| y.to_string()).collect());

/// The pop-up value of a year, or "" outside [`YEARS`].
fn year_value(year: i32) -> &'static str {
    usize::try_from(year - FIRST_YEAR)
        .ok()
        .and_then(|i| YEARS.get(i))
        .map_or("", String::as_str)
}

/// `MONTHS`.
fn months() -> Vec<PickOption> {
    std::iter::once(PickOption::new("", "Month"))
        .chain(
            MONTH_VALUES
                .iter()
                .zip(MONTH_TITLES)
                .map(|(v, t)| PickOption::new(*v, t)),
        )
        .collect()
}

/// `yearOptions` (`ProfileAutofill.tsx:205-210`): this year and the 15 after it, with the saved year first when it
/// is not among them.
fn year_options(current: Option<i32>, now: i32) -> Vec<PickOption> {
    let mut years: Vec<i32> = (now..now + 16).collect();
    if let Some(current) = current.filter(|c| !years.contains(c)) {
        years.insert(0, current);
    }
    std::iter::once(PickOption::new("", "Year"))
        .chain(years.into_iter().map(|y| {
            let v = year_value(y);
            PickOption::new(v, v)
        }))
        .collect()
}

/// `showSettingsSheet(<CardSheet saved={saved} />)`.
pub fn open(ui: &mut AutofillUi, saved: Option<Card>) {
    ui.masked = saved.is_some();
    ui.number.replace_text("");
    ui.name
        .replace_text(saved.as_ref().map(|c| c.name.clone()).unwrap_or_default());
    ui.month = saved
        .as_ref()
        .and_then(|c| c.exp_month)
        .and_then(|m| MONTH_VALUES.get((m as usize).checked_sub(1)?).copied())
        .unwrap_or("");
    ui.year = saved
        .as_ref()
        .and_then(|c| c.exp_year)
        .map_or("", year_value);
    ui.error.clear();
    ui.confirm = false;
    ui.sheet = Some(Sheet::Card(saved));
}

/// The saved card of the sheet.
fn saved(ui: &AutofillUi) -> Option<&Card> {
    match &ui.sheet {
        Some(Sheet::Card(saved)) => saved.as_ref(),
        _ => None,
    }
}

/// `reveal`: the number shows, grouped.
pub fn reveal(ui: &mut AutofillUi) {
    let Some(id) = saved(ui).map(|c| c.id.clone()) else {
        return;
    };
    if let Some(full) = ui.source.borrow().reveal_card_number(&id) {
        ui.number.replace_text(format_card_number(&full));
        ui.masked = false;
    }
}

/// `save`: a bad number shows the error and keeps the sheet.
pub fn save(ui: &mut AutofillUi) {
    let card = CardInput {
        id: saved(ui).map(|c| c.id.clone()),
        name: ui.name.text.trim().to_owned(),
        exp_month: ui.month.parse().ok(),
        exp_year: ui.year.parse().ok(),
    };
    let digits = (!ui.masked).then(|| card_digits(&ui.number.text));
    let id = ui.source.borrow_mut().save_card(card, digits.as_deref());
    match id {
        Some(_) => ui.close(),
        None => ui.error = INVALID.to_owned(),
    }
}

/// `CardSheet`.
pub fn view<S: Host>(ui: &AutofillUi, saved: Option<&Card>) -> El {
    let theme = use_theme();
    let number = if ui.masked {
        let last4 = saved.map_or("", |c| c.last4.as_str());
        row()
            .items_center()
            .gap(space::XS)
            .child(Text::new(format!("•••• •••• •••• {last4}")).build())
            .child(
                IconButton::new("eye")
                    .size(IconSize::M)
                    .tooltip("Show Card Number")
                    .build(&theme, &ui.eye, |s: &mut S, _| reveal(autofill(s)), None),
            )
    } else {
        let field = TextField::new(
            &ui.number,
            |s: &mut S| {
                // `setError("")` on each change.
                let ui = autofill(s);
                ui.error.clear();
                &mut ui.number
            },
            "1234 5678 9012 3456",
        )
        .width(if saved.is_some() {
            FIELD_WIDTH - COPY_ROOM
        } else {
            FIELD_WIDTH
        });
        let field = if saved.is_some() {
            field
        } else {
            field.autofocus()
        };
        let mut number = row()
            .items_center()
            .gap(space::XS)
            .child(field.build(&theme));
        if saved.is_some() {
            // The button's own press gives no `Tx`, so the copy replaces it.
            number = number.child(
                IconButton::new("doc.on.doc")
                    .size(IconSize::M)
                    .tooltip("Copy Card Number")
                    .build(&theme, &ui.copy, |_: &mut S, _| {}, None)
                    .on_press_tx(|s: &mut S, tx: &mut Tx| {
                        let digits = card_digits(&autofill(s).number.text);
                        let _ = tx.copy_secret(digits, COPY_CLEAR);
                    }),
            );
        }
        number
    };
    let name = TextField::new(&ui.name, |s: &mut S| &mut autofill(s).name, "")
        .width(FIELD_WIDTH)
        .build(&theme);
    let expiry = row()
        .gap(space::S)
        .child(
            PopUp::new("autofill-card-month", ui.month, months())
                .min_width(POP_UP_MIN)
                .build(&theme, |s: &mut S, v| autofill(s).month = v),
        )
        .child(
            PopUp::new(
                "autofill-card-year",
                ui.year,
                year_options(saved.and_then(|c| c.exp_year), today().0),
            )
            .min_width(POP_UP_MIN)
            .build(&theme, |s: &mut S, v| autofill(s).year = v),
        );
    let rows = [
        Row::<S>::new().title("Card Number").child(number).build(),
        Row::<S>::new().title("Name on Card").child(name).build(),
        Row::<S>::new()
            .title("Expiration Date")
            .child(expiry)
            .build(),
    ];
    let title = saved.map_or_else(|| "Add Card".to_owned(), card_title);
    let mut content = col()
        .w_full()
        .child(dialog_title(
            &title,
            saved.map(|c| network_badge(c.network)),
            None,
        ))
        .child(col().mt(space::XL).children(group(None, rows)));
    if !ui.error.is_empty() {
        content = content.child(
            Text::new(ui.error.clone())
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::ML),
        );
    }
    let save_disabled = !ui.masked && card_digits(&ui.number.text).len() < 12;
    let content = content.child(sheet_buttons::<S>(
        &theme,
        saved.is_some(),
        save_disabled,
        |s: &mut S| save(autofill(s)),
    ));
    sheet::<S>(SheetSize::L, true, |s: &mut S, _| autofill(s).close())
        .build("autofill-card-sheet", || content)
}

#[cfg(test)]
mod tests {
    use super::super::launch;
    use super::*;

    #[test]
    fn the_year_options_keep_an_old_saved_year() {
        let years = year_options(Some(2023), 2026);
        let titles: Vec<&str> = years.iter().map(|o| o.title).collect();
        assert_eq!(&titles[..3], &["Year", "2023", "2026"]);
        assert_eq!(titles.last(), Some(&"2041"));
        assert_eq!(year_options(Some(2030), 2026).len(), 17);
        assert_eq!(year_value(1969), "");
    }

    #[test]
    fn the_scenes_show_the_revealed_number_and_the_error() {
        let revealed = launch("card-revealed");
        assert!(!revealed.masked);
        assert_eq!(revealed.number.text, "4242 4242 4242 4242");
        assert_eq!((revealed.month, revealed.year), ("8", "2030"));

        let invalid = launch("card-invalid");
        assert_eq!(invalid.error, INVALID);
        assert!(matches!(invalid.sheet, Some(Sheet::Card(None))));
    }

    #[test]
    fn a_masked_card_saves_without_its_number() {
        let mut ui = launch("");
        let card = ui.source.borrow().cards()[1].clone();
        open(&mut ui, Some(card));
        ui.name.replace_text("  New Name ");
        save(&mut ui);
        assert_eq!(ui.sheet, None);
        assert_eq!(ui.source.borrow().cards()[1].name, "New Name");
        assert_eq!(ui.source.borrow().cards()[1].last4, "0005");
    }
}
