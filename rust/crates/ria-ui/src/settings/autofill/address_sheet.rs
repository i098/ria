// Ported from ardia apps/browser/src/components/settings/panes/ProfileAutofill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `AddressSheet` (`ProfileAutofill.tsx:143-202`): the Add Address and Edit Address sheet, and `SheetButtons`
//! (`:134-141`), which the card sheet shares.
//!
//! Changes from Ardia: the ten fields live in [`AutofillUi::address`], so [`open`] fills them in place of the
//! sheet's `useState`.

use rune::{El, Tx, col};

use super::placeholder::Address;
use super::{AutofillUi, Sheet, autofill};
use crate::host::Host;
use crate::settings::form::{Row, group};
use crate::ui::controls::{FieldKeys, Push, PushKind, TextField};
use crate::ui::floating::{SheetSize, dialog_actions, dialog_title, sheet};
use crate::ui::theme::{Theme, space, use_theme};

/// `FIELD_WIDTH`.
pub const FIELD_WIDTH: f32 = 250.0;

/// `ADDRESS_FIELDS` (`ProfileAutofill.tsx:143-154`): the titles of the fields, in the order of
/// [`AutofillUi::address`]. Fields 2 and 3 are the two lines of the street.
pub const ADDRESS_FIELDS: [&str; 10] = [
    "Name",
    "Organization",
    "Street Address",
    "Apt, Suite, etc.",
    "City",
    "State / Province",
    "ZIP / Postal Code",
    "Country / Region",
    "Phone",
    "Email",
];

/// `showSettingsSheet(<AddressSheet saved={saved} />)`: the fields take the saved address, or nothing.
pub fn open(ui: &mut AutofillUi, saved: Option<Address>) {
    let a = saved.clone().unwrap_or_default();
    let lines: Vec<&str> = a.street.split('\n').collect();
    let values = [
        a.name.clone(),
        a.organization.clone(),
        lines[0].to_owned(),
        lines[1..].join(", "),
        a.city.clone(),
        a.state.clone(),
        a.postal_code.clone(),
        a.country.clone(),
        a.phone.clone(),
        a.email.clone(),
    ];
    for (field, value) in ui.address.iter_mut().zip(values) {
        field.replace_text(value);
    }
    ui.confirm = false;
    ui.sheet = Some(Sheet::Address(saved));
}

/// `empty`: every field is blank.
fn empty(ui: &AutofillUi) -> bool {
    ui.address.iter().all(|f| f.text.trim().is_empty())
}

/// `save`: the address of the fields, with the street lines joined.
fn save(ui: &mut AutofillUi) {
    if empty(ui) {
        return;
    }
    let id = match &ui.sheet {
        Some(Sheet::Address(Some(saved))) => saved.id.clone(),
        _ => String::new(),
    };
    let v = |i: usize| ui.address[i].text.clone();
    let street = [v(2), v(3)]
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let address = Address {
        id,
        name: v(0),
        organization: v(1),
        street,
        city: v(4),
        state: v(5),
        postal_code: v(6),
        country: v(7),
        phone: v(8),
        email: v(9),
    };
    ui.source.borrow_mut().save_address(address);
    ui.close();
}

/// `SheetButtons` (`ProfileAutofill.tsx:134-141`): Delete leads when the row is saved, then Cancel and Save.
pub fn sheet_buttons<S: Host>(
    theme: &Theme,
    can_delete: bool,
    save_disabled: bool,
    on_save: impl Fn(&mut S) + 'static,
) -> El {
    let delete = can_delete.then(|| {
        Push::new("Delete")
            .kind(PushKind::Destructive)
            .build(theme, |s: &mut S| autofill(s).confirm = true)
    });
    dialog_actions(
        delete,
        None,
        vec![
            Push::new("Cancel").build(theme, |s: &mut S| autofill(s).close()),
            Push::new("Save")
                .kind(PushKind::Primary)
                .disabled(save_disabled)
                .build(theme, on_save),
        ],
    )
}

/// `AddressSheet`.
pub fn view<S: Host>(ui: &AutofillUi, saved: Option<&Address>) -> El {
    let theme = use_theme();
    let rows = ADDRESS_FIELDS.iter().enumerate().map(|(i, title)| {
        let mut field = TextField::new(
            &ui.address[i],
            move |s: &mut S| &mut autofill(s).address[i],
            "",
        )
        .width(FIELD_WIDTH)
        .keys(FieldKeys {
            submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| save(autofill(s)))),
            ..FieldKeys::default()
        });
        if i == 0 && saved.is_none() {
            field = field.autofocus();
        }
        Row::<S>::new()
            .title(*title)
            .child(field.build(&theme))
            .build()
    });
    let content = col()
        .w_full()
        .child(dialog_title(
            if saved.is_some() {
                "Edit Address"
            } else {
                "Add Address"
            },
            None,
            None,
        ))
        .child(col().mt(space::XL).children(group(None, rows)))
        .child(sheet_buttons::<S>(
            &theme,
            saved.is_some(),
            empty(ui),
            |s: &mut S| save(autofill(s)),
        ));
    sheet::<S>(SheetSize::L, true, |s: &mut S, _| autofill(s).close())
        .build("autofill-address-sheet", || content)
}

#[cfg(test)]
mod tests {
    use super::super::launch;
    use super::*;

    #[test]
    fn the_sheet_splits_and_joins_the_street() {
        let mut ui = launch("");
        let first = ui.source.borrow().addresses()[0].clone();
        open(&mut ui, Some(first.clone()));
        assert_eq!(ui.address[2].text, "1 Market Street");
        assert_eq!(ui.address[3].text, "Suite 400");
        ui.address[3].replace_text("  ");
        save(&mut ui);
        assert_eq!(ui.sheet, None);
        let saved = ui.source.borrow().addresses()[0].clone();
        assert_eq!(
            (saved.id, saved.street),
            (first.id, "1 Market Street".to_owned())
        );

        open(&mut ui, None);
        assert!(empty(&ui));
        save(&mut ui);
        assert_eq!(ui.source.borrow().addresses().len(), 2);
        ui.address[9].replace_text("new@example.com");
        save(&mut ui);
        assert_eq!(ui.source.borrow().addresses().len(), 3);
    }
}
