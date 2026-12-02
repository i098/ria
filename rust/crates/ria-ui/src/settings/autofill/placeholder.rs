// Ported from ardia apps/browser/src/components/settings/panes/ProfileAutofill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The data of the Saved addresses and Saved cards pages until the stores land: [`AutofillSource`] is what
//! `state/site/autofill` and `state/settings/paneData` give the pages in Ardia, and [`PlaceholderAutofill`] keeps
//! the rows in memory, so a save or a delete shows at once.
//!
//! Changes from Ardia:
//! - The engine checks a card number in Ardia (`saveCard` returns no id for a bad one). Here
//!   [`valid_card_number`] runs the Luhn check on 12 to 19 digits, and [`network_of`] names the network.
//! - "Now" is the UTC date of the system clock; Ardia takes the local date.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// `CardNetwork` (`ardiacore/src/engine/api.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardNetwork {
    Visa,
    Mastercard,
    Amex,
    Discover,
    Diners,
    Jcb,
    Unionpay,
    Card,
}

impl CardNetwork {
    /// `cardNetworkName` (`state/site/autofill.ts:12-23`).
    pub fn name(self) -> &'static str {
        match self {
            CardNetwork::Visa => "Visa",
            CardNetwork::Mastercard => "Mastercard",
            CardNetwork::Amex => "American Express",
            CardNetwork::Discover => "Discover",
            CardNetwork::Diners => "Diners Club",
            CardNetwork::Jcb => "JCB",
            CardNetwork::Unionpay => "UnionPay",
            CardNetwork::Card => "Card",
        }
    }

    /// `CARD_BADGES` (`components/site/tokens.ts:32-41`): the badge word and its fill.
    pub fn badge(self) -> (&'static str, &'static str) {
        match self {
            CardNetwork::Visa => ("VISA", "#1A1F71"),
            CardNetwork::Mastercard => ("", "#1C1C1E"),
            CardNetwork::Amex => ("AMEX", "#2E77BC"),
            CardNetwork::Discover => ("DISC", "#FF6000"),
            CardNetwork::Diners => ("DC", "#0079BE"),
            CardNetwork::Jcb => ("JCB", "#0B7A3E"),
            CardNetwork::Unionpay => ("UP", "#D7282F"),
            CardNetwork::Card => ("", "#8E8E93"),
        }
    }
}

/// `SavedAddress`: an absent field is the empty string.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Address {
    /// Empty for an address that is not saved yet.
    pub id: String,
    pub name: String,
    pub organization: String,
    /// The lines of the street, joined with `\n`.
    pub street: String,
    pub city: String,
    pub state: String,
    pub postal_code: String,
    pub country: String,
    pub phone: String,
    pub email: String,
}

/// `SavedCard`: the number itself stays in the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub network: CardNetwork,
    pub last4: String,
    pub exp_month: Option<u32>,
    pub exp_year: Option<i32>,
}

/// What the card sheet saves (`ProfileAutofill.tsx:230`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardInput {
    pub id: Option<String>,
    pub name: String,
    pub exp_month: Option<u32>,
    pub exp_year: Option<i32>,
}

/// The autofill store of the current profile: `state/site/autofill` and `state/settings/paneData` replace it.
pub trait AutofillSource {
    fn addresses(&self) -> Vec<Address>;
    fn cards(&self) -> Vec<Card>;
    /// Add the address, or replace the one with its id.
    fn save_address(&mut self, address: Address);
    fn delete_address(&mut self, id: &str);
    /// Save the card, with its digits when they changed. `None` when the number is not a card number.
    fn save_card(&mut self, card: CardInput, number: Option<&str>) -> Option<String>;
    fn delete_card(&mut self, id: &str);
    /// The digits of the card, after the system unlock in Ardia.
    fn reveal_card_number(&self, id: &str) -> Option<String>;
}

/// The in-memory store.
#[derive(Clone, Debug, Default)]
pub struct PlaceholderAutofill {
    addresses: Vec<Address>,
    cards: Vec<Card>,
    numbers: HashMap<String, String>,
    next: u32,
}

impl PlaceholderAutofill {
    /// The rows of [`placeholder_addresses`] and [`placeholder_cards`].
    pub fn seeded() -> Self {
        let mut store = PlaceholderAutofill {
            addresses: placeholder_addresses(),
            ..PlaceholderAutofill::default()
        };
        for (card, number) in placeholder_cards() {
            store.numbers.insert(card.id.clone(), number.to_owned());
            store.cards.push(card);
        }
        store
    }

    fn new_id(&mut self, kind: &str) -> String {
        self.next += 1;
        format!("{kind}-new-{}", self.next)
    }
}

impl AutofillSource for PlaceholderAutofill {
    fn addresses(&self) -> Vec<Address> {
        self.addresses.clone()
    }

    fn cards(&self) -> Vec<Card> {
        self.cards.clone()
    }

    fn save_address(&mut self, mut address: Address) {
        match self.addresses.iter_mut().find(|a| a.id == address.id) {
            Some(saved) if !address.id.is_empty() => *saved = address,
            _ => {
                address.id = self.new_id("address");
                self.addresses.push(address);
            }
        }
    }

    fn delete_address(&mut self, id: &str) {
        self.addresses.retain(|a| a.id != id);
    }

    fn save_card(&mut self, card: CardInput, number: Option<&str>) -> Option<String> {
        if number.is_some_and(|digits| !valid_card_number(digits)) {
            return None;
        }
        let at = card
            .id
            .as_ref()
            .and_then(|id| self.cards.iter().position(|c| &c.id == id));
        let id = match at {
            Some(at) => self.cards[at].id.clone(),
            None => {
                // A new card needs its number.
                number?;
                let id = self.new_id("card");
                self.cards.push(Card {
                    id: id.clone(),
                    name: String::new(),
                    network: CardNetwork::Card,
                    last4: String::new(),
                    exp_month: None,
                    exp_year: None,
                });
                id
            }
        };
        let saved = self.cards.iter_mut().find(|c| c.id == id)?;
        saved.name = card.name;
        saved.exp_month = card.exp_month;
        saved.exp_year = card.exp_year;
        if let Some(digits) = number {
            saved.network = network_of(digits);
            saved.last4 = digits[digits.len() - 4..].to_owned();
            self.numbers.insert(id.clone(), digits.to_owned());
        }
        Some(id)
    }

    fn delete_card(&mut self, id: &str) {
        self.cards.retain(|c| c.id != id);
        self.numbers.remove(id);
    }

    fn reveal_card_number(&self, id: &str) -> Option<String> {
        self.numbers.get(id).cloned()
    }
}

/// Two addresses: a full one with two street lines, and one with only an email.
pub fn placeholder_addresses() -> Vec<Address> {
    vec![
        Address {
            id: "address-1".into(),
            name: "Mantra Patel".into(),
            organization: "Ria".into(),
            street: "1 Market Street\nSuite 400".into(),
            city: "San Francisco".into(),
            state: "CA".into(),
            postal_code: "94105".into(),
            country: "United States".into(),
            phone: "+1 415 555 0100".into(),
            email: "mantra@example.com".into(),
        },
        Address {
            id: "address-2".into(),
            email: "orders@example.com".into(),
            ..Address::default()
        },
    ]
}

/// A Visa, an Amex and an expired Mastercard, each with its test number.
pub fn placeholder_cards() -> Vec<(Card, &'static str)> {
    let card = |id: &str, name: &str, network, number: &str, month, year| Card {
        id: id.into(),
        name: name.into(),
        network,
        last4: number[number.len() - 4..].into(),
        exp_month: Some(month),
        exp_year: Some(year),
    };
    vec![
        (
            card(
                "card-1",
                "Mantra Patel",
                CardNetwork::Visa,
                "4242424242424242",
                8,
                2030,
            ),
            "4242424242424242",
        ),
        (
            card(
                "card-2",
                "M Patel",
                CardNetwork::Amex,
                "378282246310005",
                3,
                2029,
            ),
            "378282246310005",
        ),
        (
            card(
                "card-3",
                "Mantra Patel",
                CardNetwork::Mastercard,
                "5555555555554444",
                1,
                2023,
            ),
            "5555555555554444",
        ),
    ]
}

/// `formatCardNumber` (`ProfileAutofill.tsx:112-123`): groups of 4-6-5 for Amex, else 4-4-4-4-3, then the rest.
pub fn format_card_number(digits: &str) -> String {
    let groups: &[usize] = if digits.starts_with("34") || digits.starts_with("37") {
        &[4, 6, 5]
    } else {
        &[4, 4, 4, 4, 3]
    };
    let mut out = Vec::new();
    let mut i = 0;
    for &g in groups {
        if i >= digits.len() {
            break;
        }
        out.push(&digits[i..(i + g).min(digits.len())]);
        i += g;
    }
    if i < digits.len() {
        out.push(&digits[i..]);
    }
    out.join(" ")
}

/// The digits of a typed number, at most 19 (`ProfileAutofill.tsx:260`).
pub fn card_digits(typed: &str) -> String {
    typed
        .chars()
        .filter(char::is_ascii_digit)
        .take(19)
        .collect()
}

/// A card number: 12 to 19 digits that pass the Luhn check.
pub fn valid_card_number(digits: &str) -> bool {
    if !(12..=19).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let d = u32::from(b - b'0');
            match (i % 2, d * 2) {
                (0, _) => d,
                (_, twice) if twice > 9 => twice - 9,
                (_, twice) => twice,
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// The network of a card number, by its leading digits.
pub fn network_of(digits: &str) -> CardNetwork {
    let lead = |n: usize| digits.get(..n).and_then(|p| p.parse::<u32>().ok());
    match (lead(1), lead(2), lead(4)) {
        (Some(4), _, _) => CardNetwork::Visa,
        (_, Some(34 | 37), _) => CardNetwork::Amex,
        (_, Some(51..=55), _) | (_, _, Some(2221..=2720)) => CardNetwork::Mastercard,
        (_, Some(65), _) | (_, _, Some(6011)) => CardNetwork::Discover,
        (_, Some(36 | 38 | 30), _) => CardNetwork::Diners,
        (_, Some(35), _) => CardNetwork::Jcb,
        (_, Some(62), _) => CardNetwork::Unionpay,
        _ => CardNetwork::Card,
    }
}

/// The year and month (1-12) of today, in UTC.
pub fn today() -> (i32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    civil(secs.div_euclid(86_400))
}

/// The year and month of a day count since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil(days: i64) -> (i32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year as i32, month as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_group_as_ardia_groups_them() {
        assert_eq!(format_card_number(""), "");
        assert_eq!(format_card_number("42424"), "4242 4");
        assert_eq!(
            format_card_number("4242424242424242"),
            "4242 4242 4242 4242"
        );
        assert_eq!(format_card_number("378282246310005"), "3782 822463 10005");
        assert_eq!(
            format_card_number("4242424242424242424"),
            "4242 4242 4242 4242 424"
        );
        assert_eq!(
            card_digits("4242 4242-4242 4242 9999 9"),
            "4242424242424242999"
        );
    }

    #[test]
    fn a_card_number_passes_luhn_and_names_its_network() {
        assert!(valid_card_number("4242424242424242"));
        assert!(valid_card_number("378282246310005"));
        assert!(!valid_card_number("4242424242424241"));
        assert!(!valid_card_number("42424242"));
        assert_eq!(network_of("378282246310005"), CardNetwork::Amex);
        assert_eq!(network_of("5555555555554444"), CardNetwork::Mastercard);
        assert_eq!(network_of("2223003122003222"), CardNetwork::Mastercard);
        assert_eq!(network_of("6011111111111117"), CardNetwork::Discover);
        assert_eq!(network_of("9999"), CardNetwork::Card);
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1));
        assert_eq!(civil(11_016), (2000, 2)); // 2000-02-29
        assert_eq!(civil(20_786), (2026, 11)); // 2026-11-29
    }

    #[test]
    fn the_store_saves_rejects_and_deletes() {
        let mut store = PlaceholderAutofill::seeded();
        let input = |id: Option<&str>| CardInput {
            id: id.map(str::to_owned),
            name: "A".into(),
            exp_month: Some(1),
            exp_year: Some(2031),
        };
        assert_eq!(store.save_card(input(None), Some("4242424242424241")), None);
        assert_eq!(store.save_card(input(None), None), None);
        let id = store
            .save_card(input(None), Some("6011111111111117"))
            .unwrap();
        let card = store.cards().into_iter().find(|c| c.id == id).unwrap();
        assert_eq!(
            (card.network, card.last4.as_str()),
            (CardNetwork::Discover, "1117")
        );
        assert_eq!(
            store.save_card(input(Some("card-1")), None).as_deref(),
            Some("card-1")
        );
        assert_eq!(store.cards()[0].name, "A");
        assert_eq!(
            store.reveal_card_number("card-1").as_deref(),
            Some("4242424242424242")
        );
        store.delete_card("card-1");
        assert_eq!(store.reveal_card_number("card-1"), None);
        store.save_address(Address {
            email: "x@example.com".into(),
            ..Address::default()
        });
        assert_eq!(store.addresses().len(), 3);
        store.delete_address("address-1");
        assert_eq!(store.addresses().len(), 2);
    }
}
