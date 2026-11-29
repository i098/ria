// Ported from ardia apps/browser/src/components/settings/panes/ProfileAutofill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `AddressesPage` and `CardsPage` (`ProfileAutofill.tsx:27-88`), the row summaries, the delete confirm and
//! `NetworkBadge` (`components/site/Autofill.tsx:8-35`).
//!
//! Changes from Ardia:
//! - `confirmDelete` is a Rune dialog over the sheet in place of the native alert.
//! - The generic card badge draws `creditcard.fill`, which the symbol table does not have yet, so it shows the
//!   placeholder outline of a missing symbol.

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{El, col, el, row, text};

use super::placeholder::{Address, Card, CardNetwork, today};
use super::{AutofillUi, Sheet, address_sheet, autofill, card_sheet};
use crate::host::Host;
use crate::settings::form::tokens::ink;
use crate::settings::form::{Row, SectionHeader, group, profile_sub_page};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::symbol;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, capsule, font, radius, space, tracking, use_theme,
};

/// `PERSON_ICON`: the frame of the person symbol.
const PERSON_ICON: f32 = 22.0;
/// The size of the person symbol.
const PERSON_GLYPH: f32 = 15.0;
/// The badge of a card network, 28 by 19 points.
const BADGE_W: f32 = 28.0;
const BADGE_H: f32 = 19.0;
/// `RING`: a Mastercard ring.
const RING: f32 = 10.0;
/// `MASTERCARD_RINGS` (`site/tokens.ts:43`).
const RING_LEFT: &str = "#EB001B";
const RING_RIGHT: &str = "#F79E1B";
/// `cardBadgeType.weight`: "800".
const BADGE_WEIGHT: f32 = 800.0;

/// The description of the setting `id` (`setting(id).description`).
fn described(id: SettingId) -> String {
    setting(id).description.clone().unwrap_or_default()
}

/// `AddressesPage` (`ProfileAutofill.tsx:27-57`).
pub fn addresses_page<S: Host>(ui: &AutofillUi) -> El {
    let theme = use_theme();
    let addresses = ui.source.borrow().addresses();
    let rows: Vec<Option<El>> = if addresses.is_empty() {
        vec![
            Row::<S>::new()
                .title("No saved addresses")
                .description("Addresses you enter in forms can be saved here.")
                .build(),
        ]
    } else {
        addresses
            .into_iter()
            .map(|a| {
                let icon = el().size(PERSON_ICON, PERSON_ICON).center().child(symbol(
                    "person.crop.circle",
                    PERSON_GLYPH,
                    WeightName::Regular,
                    theme.roles.icon,
                ));
                let title = address_title(&a);
                let summary = address_summary(&a);
                Row::<S>::new()
                    .icon(icon)
                    .title(title)
                    .description(summary)
                    .on_press(move |s: &mut S| address_sheet::open(autofill(s), Some(a.clone())))
                    .build()
            })
            .collect()
    };
    let add =
        Push::new("Add Address…").build(&theme, |s: &mut S| address_sheet::open(autofill(s), None));
    profile_sub_page(
        col()
            .children(
                SectionHeader::new()
                    .title("Addresses")
                    .description(described(SettingId::ProfilesAddresses))
                    .action(add)
                    .build::<S>(),
            )
            .children(group(None, rows)),
    )
}

/// `CardsPage` (`ProfileAutofill.tsx:59-88`).
pub fn cards_page<S: Host>(ui: &AutofillUi) -> El {
    let theme = use_theme();
    let cards = ui.source.borrow().cards();
    let rows: Vec<Option<El>> = if cards.is_empty() {
        vec![
            Row::<S>::new()
                .title("No saved cards")
                .description("Cards you enter at checkout can be saved here.")
                .build(),
        ]
    } else {
        cards
            .into_iter()
            .map(|c| {
                let title = card_title(&c);
                let summary = card_summary(&c, today());
                Row::<S>::new()
                    .icon(network_badge(c.network))
                    .title(title)
                    .description(summary)
                    .on_press(move |s: &mut S| card_sheet::open(autofill(s), Some(c.clone())))
                    .build()
            })
            .collect()
    };
    let add = Push::new("Add Card…").build(&theme, |s: &mut S| card_sheet::open(autofill(s), None));
    let description = format!(
        "{} Card numbers are kept in {}.",
        described(SettingId::ProfilesCards),
        PLATFORM_TERMS.secret_store
    );
    profile_sub_page(
        col()
            .children(
                SectionHeader::new()
                    .title("Cards")
                    .description(description)
                    .action(add)
                    .build::<S>(),
            )
            .children(group(None, rows)),
    )
}

/// `firstLine`.
fn first_line(street: &str) -> &str {
    street.split('\n').next().unwrap_or_default()
}

/// The title of an address row.
pub fn address_title(a: &Address) -> String {
    [a.name.as_str(), first_line(&a.street), a.email.as_str()]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("Address")
        .to_owned()
}

/// `addressSummary` (`ProfileAutofill.tsx:94-97`).
pub fn address_summary(a: &Address) -> String {
    let place = [&a.city, &a.state, &a.postal_code]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    let street = if a.name.is_empty() {
        ""
    } else {
        first_line(&a.street)
    };
    [street, place.as_str(), a.email.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The title of a card row and sheet: `Visa •••• 4242`.
pub fn card_title(c: &Card) -> String {
    format!("{} •••• {}", c.network.name(), c.last4)
}

/// `isExpired` (`ProfileAutofill.tsx:101-105`), against `now` (year, month).
fn is_expired(c: &Card, now: (i32, u32)) -> bool {
    match (c.exp_month, c.exp_year) {
        (Some(month), Some(year)) => year < now.0 || (year == now.0 && month < now.1),
        _ => false,
    }
}

/// `cardSummary` (`ProfileAutofill.tsx:107-110`).
pub fn card_summary(c: &Card, now: (i32, u32)) -> String {
    let expiry = match (c.exp_month, c.exp_year) {
        (Some(month), Some(year)) => format!(
            "{} {month:02}/{:02}",
            if is_expired(c, now) {
                "Expired"
            } else {
                "Expires"
            },
            year.rem_euclid(100)
        ),
        _ => String::new(),
    };
    [expiry.as_str(), c.name.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// `NetworkBadge` (`components/site/Autofill.tsx:8-35`).
pub fn network_badge(network: CardNetwork) -> El {
    let (label, fill) = network.badge();
    let badge = row()
        .size(BADGE_W, BADGE_H)
        .radius(radius(RadiusName::Control))
        .fill(ink(fill, 1.0))
        .items_center()
        .justify_center();
    if network == CardNetwork::Mastercard {
        let ring = |hex: &str, alpha: f32| {
            el().size(RING, RING)
                .radius(capsule(RING))
                .fill(ink(hex, alpha))
        };
        return badge
            .child(ring(RING_LEFT, 1.0).mr(-space::XS))
            .child(ring(RING_RIGHT, 0.9));
    }
    if label.is_empty() {
        return badge.child(el().size(14.0, 12.0).center().child(symbol(
            "creditcard.fill",
            10.0,
            WeightName::Regular,
            ink("#FFFFFF", 1.0),
        )));
    }
    let mut style = font(TypeSize::Badge).tracking(tracking::CAPS);
    style.weight = BADGE_WEIGHT;
    if network == CardNetwork::Visa {
        style = style.italic();
    }
    badge.child(text(label).font(style).color(ink("#FFFFFF", 1.0)))
}

/// `confirmDelete` (`ProfileAutofill.tsx:129-132`): the confirm of the sheet's Delete.
pub fn confirm_delete<S: Host>(ui: &AutofillUi) -> El {
    let theme = use_theme();
    let (title, message) = match ui.sheet {
        Some(Sheet::Card(_)) => (
            "Delete this card?",
            format!(
                "Its number is removed from {} too.",
                PLATFORM_TERMS.secret_store
            ),
        ),
        _ => (
            "Delete this address?",
            "It won't be offered in forms any more.".to_owned(),
        ),
    };
    Dialog::<S>::new(SheetSize::Xs)
        .on_dismiss(|s: &mut S, _| autofill(s).confirm = false)
        .build("autofill-confirm", || {
            col()
                .w_full()
                .child(dialog_title(title, None, Some(Subtitle::Text(message))))
                .child(dialog_actions(
                    None,
                    None,
                    vec![
                        Push::new("Cancel").build(&theme, |s: &mut S| autofill(s).confirm = false),
                        Push::new("Delete")
                            .kind(PushKind::Destructive)
                            .build(&theme, |s: &mut S| delete(autofill(s))),
                    ],
                ))
        })
}

/// Delete the row of the sheet and close it.
fn delete(ui: &mut AutofillUi) {
    match ui.sheet.take() {
        Some(Sheet::Address(Some(a))) => ui.source.borrow_mut().delete_address(&a.id),
        Some(Sheet::Card(Some(c))) => ui.source.borrow_mut().delete_card(&c.id),
        _ => {}
    }
    ui.close();
}

#[cfg(test)]
mod tests {
    use super::super::placeholder::{placeholder_addresses, placeholder_cards};
    use super::*;

    #[test]
    fn rows_read_as_ardia_writes_them() {
        let addresses = placeholder_addresses();
        assert_eq!(address_title(&addresses[0]), "Mantra Patel");
        assert_eq!(
            address_summary(&addresses[0]),
            "1 Market Street, San Francisco CA 94105, mantra@example.com"
        );
        assert_eq!(address_title(&addresses[1]), "orders@example.com");
        assert_eq!(address_summary(&addresses[1]), "orders@example.com");
        assert_eq!(address_title(&Address::default()), "Address");

        let cards: Vec<Card> = placeholder_cards().into_iter().map(|(c, _)| c).collect();
        let now = (2026, 11);
        assert_eq!(card_title(&cards[0]), "Visa •••• 4242");
        assert_eq!(card_summary(&cards[0], now), "Expires 08/30 · Mantra Patel");
        assert_eq!(card_summary(&cards[2], now), "Expired 01/23 · Mantra Patel");
        let this_month = Card {
            exp_month: Some(11),
            exp_year: Some(2026),
            name: String::new(),
            ..cards[0].clone()
        };
        assert_eq!(card_summary(&this_month, now), "Expires 11/26");
    }
}
