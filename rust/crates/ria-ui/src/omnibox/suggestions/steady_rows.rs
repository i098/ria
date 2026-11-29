// Ported from ardia apps/browser/src/components/omnibox/steadyRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Steady rows: while the pointer rests on the list, the list keeps the rows it drew for the same key, so a row
//! does not move under the pointer.
//!
//! Changes from Ardia:
//! - The rows are always suggestions with their completion ([`Listed`]); the original is generic.
//! - "Held" is a flag that [`steady_rows`] returns, not a check of object identity.
//! - `noteRowsHeldUnderPointer` (telemetry) is not ported: Ria has no telemetry store. [`SteadyRows::held_count`]
//!   counts the keys that held, once each, as the original counts them.

use ria_core::omnibox::suggestion::Suggestion;
use ria_core::omnibox::suggestion_rows::suggestion_key;

/// The rows of the list and the inline completion that goes with them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    pub items: Vec<Suggestion>,
    pub completion: String,
}

/// `SteadyList` (`steadyRows.ts:4`).
#[derive(Clone, Debug, PartialEq)]
pub struct SteadyList {
    pub key: String,
    pub value: Listed,
}

/// `sameRows` (`steadyRows.ts:6`).
fn same_rows(a: &[Suggestion], b: &[Suggestion]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| suggestion_key(a) == suggestion_key(b))
}

/// `steadyRows` (`steadyRows.ts:8-11`): `shown` when the list holds and the rows for the same key changed, else
/// `value`. The flag says whether `shown` was kept.
pub fn steady_rows(
    shown: Option<&SteadyList>,
    value: &Listed,
    key: &str,
    holding: bool,
) -> (SteadyList, bool) {
    if let Some(shown) = shown
        && holding
        && shown.key == key
        && !shown.value.items.is_empty()
        && !same_rows(&shown.value.items, &value.items)
    {
        return (shown.clone(), true);
    }
    (
        SteadyList {
            key: key.to_owned(),
            value: value.clone(),
        },
        false,
    )
}

/// `useSteadyRows` (`steadyRows.ts:13-38`).
#[derive(Clone, Debug, Default)]
pub struct SteadyRows {
    shown: Option<SteadyList>,
    freed: Option<String>,
    counted: Option<String>,
    drawn_key: String,
    drawn_held: bool,
    held_count: u32,
}

impl SteadyRows {
    /// The rows to draw for `value` under `key`, and whether they are held.
    pub fn rows(&mut self, value: &Listed, key: &str, pointer_over: bool) -> (Listed, bool) {
        let free = pointer_over && self.freed.as_deref() == Some(key);
        let (next, held) = steady_rows(self.shown.as_ref(), value, key, pointer_over && !free);
        if !free {
            self.freed = None;
        }
        if held && self.counted.as_deref() != Some(key) {
            self.counted = Some(key.to_owned());
            self.held_count += 1;
        }
        self.drawn_key = key.to_owned();
        self.drawn_held = held;
        let rows = next.value.clone();
        self.shown = Some(next);
        (rows, held)
    }

    /// `release` (`steadyRows.ts:31-36`): the pointer left, or a panel covers the rows; the next draw shows the
    /// current rows, and the key stays free while the pointer stays.
    pub fn release(&mut self) {
        self.freed = Some(self.drawn_key.clone());
        if self.drawn_held {
            self.shown = None;
        }
    }

    /// How many keys held their rows.
    pub fn held_count(&self) -> u32 {
        self.held_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(urls: &[&str]) -> Listed {
        Listed {
            items: urls
                .iter()
                .map(|u| Suggestion::Page {
                    url: (*u).into(),
                    title: String::new(),
                    favicon: None,
                    tab_id: None,
                    bookmarked: false,
                    visited: true,
                })
                .collect(),
            completion: String::new(),
        }
    }

    #[test]
    fn the_pointer_holds_the_rows_of_one_key_until_release() {
        let mut steady = SteadyRows::default();
        let first = rows(&["https://a.test", "https://b.test"]);
        let second = rows(&["https://c.test"]);
        assert_eq!(steady.rows(&first, "k", true), (first.clone(), false));
        assert_eq!(steady.rows(&second, "k", true), (first.clone(), true));
        assert_eq!(steady.held_count(), 1);
        // A new key never holds.
        assert_eq!(steady.rows(&second, "k2", true), (second.clone(), false));
        assert_eq!(steady.rows(&first, "k2", true), (second.clone(), true));
        steady.release();
        assert_eq!(
            steady.rows(&first, "k2", true),
            (first.clone(), false),
            "freed while the pointer stays"
        );
        // Without the pointer nothing holds.
        assert_eq!(steady.rows(&second, "k2", false), (second, false));
    }
}
