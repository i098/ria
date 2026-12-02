// Ported from ardia apps/browser/src/components/settings/panes/ProfileAutofill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Saved addresses and Saved cards pages (`Route::SettingsAddresses`, `Route::SettingsCards`, issue #271):
//! the pages ([`profile_autofill`]), their sheets ([`address_sheet`], [`card_sheet`]) and the placeholder store
//! ([`placeholder`]).
//!
//! Changes from Ardia:
//! - The pages draw in the overlay layer on the Settings window colour, until the Settings window hosts them.
//! - `showSettingsSheet` and `closeSettingsSheet` are [`AutofillUi::sheet`]; the sheet's fields live in
//!   [`AutofillUi`] so the host state holds their text.
//! - The native `confirm` of a delete is a small Rune dialog over the sheet.
//! - `RIA_AUTOFILL_SCENE` (see [`launch`]) chooses the state at launch, for the proof screenshots.

pub mod address_sheet;
pub mod card_sheet;
pub mod placeholder;
pub mod profile_autofill;

use std::cell::RefCell;
use std::rc::Rc;

use rune::{Cx, El, ScrollSpec, TextEdit, col, el};

use crate::host::Host;
use crate::route::Route;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::use_settings_colors;
use crate::ui::controls::Lit;
use crate::ui::theme::space;
use placeholder::{Address, AutofillSource, Card, PlaceholderAutofill};

/// The sheet that shows (`useSettingsSheet`): `None` in a sheet adds a new row.
#[derive(Clone, Debug, PartialEq)]
pub enum Sheet {
    Address(Option<Address>),
    Card(Option<Card>),
}

/// The pages' state in the host: the store, the sheet and the text of its fields.
#[derive(Clone)]
pub struct AutofillUi {
    pub source: Rc<RefCell<dyn AutofillSource>>,
    pub sheet: Option<Sheet>,
    /// The delete confirm shows over the sheet.
    pub confirm: bool,
    /// The ten fields of the address sheet, in the order of `ADDRESS_FIELDS`.
    pub address: [TextEdit; 10],
    /// The card number as typed; `masked` while a saved card's number is not shown (`number === null`).
    pub number: TextEdit,
    pub masked: bool,
    pub name: TextEdit,
    /// The values of the Month and Year pop-ups; "" is no choice.
    pub month: &'static str,
    pub year: &'static str,
    pub error: String,
    pub eye: Lit,
    pub copy: Lit,
}

impl Default for AutofillUi {
    fn default() -> Self {
        launch(std::env::var("RIA_AUTOFILL_SCENE").as_deref().unwrap_or(""))
    }
}

/// The state of a scene of `RIA_AUTOFILL_SCENE`: `empty` (no rows), `address-sheet` (the first address in its
/// sheet), `card-revealed` (the Visa with its number shown) and `card-invalid` (a new card with a bad number). Any
/// other value is the seeded store.
pub fn launch(scene: &str) -> AutofillUi {
    let source: Rc<RefCell<dyn AutofillSource>> = Rc::new(RefCell::new(match scene {
        "empty" => PlaceholderAutofill::default(),
        _ => PlaceholderAutofill::seeded(),
    }));
    let mut ui = AutofillUi {
        source,
        sheet: None,
        confirm: false,
        address: Default::default(),
        number: TextEdit::default(),
        masked: false,
        name: TextEdit::default(),
        month: "",
        year: "",
        error: String::new(),
        eye: Lit::default(),
        copy: Lit::default(),
    };
    match scene {
        "address-sheet" => {
            let first = ui.source.borrow().addresses().into_iter().next();
            address_sheet::open(&mut ui, first);
        }
        "card-revealed" | "card-invalid" => {
            let first = ui.source.borrow().cards().into_iter().next();
            if scene == "card-revealed" {
                card_sheet::open(&mut ui, first);
                card_sheet::reveal(&mut ui);
            } else {
                card_sheet::open(&mut ui, None);
                ui.number.replace_text("4242 4242 4242 4241");
                card_sheet::save(&mut ui);
            }
        }
        _ => {}
    }
    ui
}

impl AutofillUi {
    /// `closeSettingsSheet`.
    pub fn close(&mut self) {
        self.sheet = None;
        self.confirm = false;
    }
}

/// Whether the cards page shows: the later of the two routes in the overlay layer, else the page route.
fn shows_cards<S: Host>(state: &S) -> bool {
    let ui = state.ui();
    ui.overlays
        .iter()
        .rev()
        .find(|r| matches!(r, Route::SettingsAddresses | Route::SettingsCards))
        .map_or(ui.router.current() == Route::SettingsCards, |r| {
            *r == Route::SettingsCards
        })
}

/// The page of the route, at the width of a Settings pane, with its sheet and confirm over it.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let ui = &state.ui().autofill;
    let page = if shows_cards(state) {
        profile_autofill::cards_page::<S>(ui)
    } else {
        profile_autofill::addresses_page::<S>(ui)
    };
    let pane = col()
        .key("autofill-page")
        .w_full()
        .h_full()
        .items_center()
        .fill(use_settings_colors().window_fill)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                .px(space::XXL)
                .pb(settings_layout::PANE_BOTTOM)
                .child(page),
        );
    let mut layer = el().key("autofill").w_full().h_full().child(pane);
    match &ui.sheet {
        Some(Sheet::Address(saved)) => {
            layer = layer.child(address_sheet::view::<S>(ui, saved.as_ref()));
        }
        Some(Sheet::Card(saved)) => {
            layer = layer.child(card_sheet::view::<S>(ui, saved.as_ref()));
        }
        None => {}
    }
    if ui.confirm {
        layer = layer.child(profile_autofill::confirm_delete::<S>(ui));
    }
    layer
}

/// The pages' state of the host.
pub(crate) fn autofill<S: Host>(s: &mut S) -> &mut AutofillUi {
    &mut s.ui_mut().autofill
}
