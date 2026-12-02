// Ported from ardia apps/browser/src/components/omnibox/heldSelection.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The held selection: when the rows change under the same text, the selected row stays on the same suggestion.
//! And the provider Enter: Enter in a provider scope waits for the first provider row, then chooses it.
//!
//! Changes from Ardia:
//! - The hooks are values of the bar ([`HeldSelection`], [`ProviderEnter`]); the bar calls them after it builds
//!   the rows, where the original runs a layout effect. They return what the original dispatches or chooses.
//! - "The same rows" and "the same scope" compare by value, where the original compares by identity.

use ria_core::omnibox::suggestion::Suggestion;
use ria_core::omnibox::suggestion_rows::suggestion_key;
use ria_core::search::site_search::{ScopeKind, SearchScope};
use ria_state::omnibox::Disposition;

/// `Held` (`heldSelection.ts:6`).
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub items: Vec<Suggestion>,
    pub typed: String,
    pub scope: Option<SearchScope>,
    pub key: Option<String>,
}

/// `heldIndex` (`heldSelection.ts:8-14`): the index of the row with the held key, or `selected_index`.
pub fn held_index(
    prev: Option<&Held>,
    items: &[Suggestion],
    typed: &str,
    scope: Option<&SearchScope>,
    selected_index: usize,
) -> usize {
    let Some(prev) = prev else {
        return selected_index;
    };
    let Some(key) = &prev.key else {
        return selected_index;
    };
    if prev.items == items || prev.typed != typed || prev.scope.as_ref() != scope {
        return selected_index;
    }
    if items
        .get(selected_index)
        .is_some_and(|s| suggestion_key(s) == *key)
    {
        return selected_index;
    }
    items
        .iter()
        .position(|s| suggestion_key(s) == *key)
        .unwrap_or(selected_index)
}

/// `heldKey` (`heldSelection.ts:16-19`): the key of the selected row; the first row holds none.
pub fn held_key(items: &[Suggestion], selected_index: usize) -> Option<String> {
    (selected_index > 0)
        .then(|| items.get(selected_index))
        .flatten()
        .map(suggestion_key)
}

/// `useHeldSelection` (`heldSelection.ts:21-28`).
#[derive(Clone, Debug, Default)]
pub struct HeldSelection {
    held: Option<Held>,
}

impl HeldSelection {
    /// After the rows are built: `Some(index)` when the selection must move there, as the original dispatches
    /// `selected`. Without a move, the selection is held for the next rows.
    pub fn update(
        &mut self,
        items: &[Suggestion],
        typed: &str,
        scope: Option<&SearchScope>,
        selected_index: usize,
    ) -> Option<usize> {
        let at = held_index(self.held.as_ref(), items, typed, scope, selected_index);
        if at != selected_index {
            return Some(at);
        }
        self.held = Some(Held {
            items: items.to_vec(),
            typed: typed.to_owned(),
            scope: scope.cloned(),
            key: held_key(items, selected_index),
        });
        None
    }
}

/// A wait of the provider Enter (`heldSelection.ts:31`).
#[derive(Clone, Debug, PartialEq)]
struct Wait {
    typed: String,
    scope: SearchScope,
    disposition: Disposition,
}

/// `useProviderEnter` (`heldSelection.ts:30-51`).
#[derive(Clone, Debug, Default)]
pub struct ProviderEnter {
    pending: Option<Wait>,
}

impl ProviderEnter {
    /// After the rows are built: the provider row to choose, with the disposition of the Enter that waited for
    /// it. A change of the text or of the scope drops the wait.
    pub fn rows_changed(
        &mut self,
        items: &[Suggestion],
        typed: &str,
        scope: Option<&SearchScope>,
    ) -> Option<(Suggestion, Disposition)> {
        let wait = self.pending.as_ref()?;
        if wait.typed != typed || Some(&wait.scope) != scope {
            self.pending = None;
            return None;
        }
        let first @ Suggestion::Provider(_) = items.first()? else {
            return None;
        };
        let wait = self.pending.take()?;
        Some((first.clone(), wait.disposition))
    }

    /// Enter: whether it waits for a provider row, in a provider scope with text.
    pub fn enter(
        &mut self,
        typed: &str,
        scope: Option<&SearchScope>,
        disposition: Disposition,
    ) -> bool {
        let Some(scope) = scope.filter(|s| s.kind == ScopeKind::Provider) else {
            return false;
        };
        if typed.trim().is_empty() {
            return false;
        }
        self.pending = Some(Wait {
            typed: typed.to_owned(),
            scope: scope.clone(),
            disposition,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_core::search::provider_rows::ProviderSuggestion;

    fn page(url: &str) -> Suggestion {
        Suggestion::Page {
            url: url.into(),
            title: String::new(),
            favicon: None,
            tab_id: None,
            bookmarked: false,
            visited: true,
        }
    }

    fn provider_scope() -> SearchScope {
        SearchScope {
            kind: ScopeKind::Provider,
            name: "Notes".into(),
            host: String::new(),
            url: String::new(),
            engine_id: None,
            provider_id: Some("notes".into()),
        }
    }

    #[test]
    fn the_selection_follows_its_row_when_the_rows_change() {
        let mut held = HeldSelection::default();
        let rows = [page("https://a.test"), page("https://b.test")];
        assert_eq!(held.update(&rows, "a", None, 1), None);
        let moved = [
            page("https://c.test"),
            page("https://a.test"),
            page("https://b.test"),
        ];
        assert_eq!(held.update(&moved, "a", None, 1), Some(2));
        assert_eq!(held.update(&moved, "a", None, 2), None);
        // Another text drops the hold; the first row holds nothing.
        assert_eq!(held.update(&rows, "ab", None, 1), None);
        assert_eq!(held.update(&rows, "ab", None, 0), None);
        assert_eq!(held.update(&moved, "ab", None, 0), None);
    }

    #[test]
    fn a_provider_enter_waits_for_the_first_provider_row() {
        let scope = provider_scope();
        let mut enter = ProviderEnter::default();
        assert!(!enter.enter("x", None, Disposition::Current));
        assert!(!enter.enter("  ", Some(&scope), Disposition::Current));
        assert!(enter.enter("x", Some(&scope), Disposition::NewTab));
        assert_eq!(
            enter.rows_changed(&[page("https://a.test")], "x", Some(&scope)),
            None
        );
        let row = Suggestion::Provider(ProviderSuggestion {
            provider_id: "notes".into(),
            provider: "Notes".into(),
            title: "x note".into(),
            url: "https://notes.test/x".into(),
            icon: None,
            subtitle: None,
        });
        assert_eq!(
            enter.rows_changed(std::slice::from_ref(&row), "x", Some(&scope)),
            Some((row.clone(), Disposition::NewTab))
        );
        assert_eq!(
            enter.rows_changed(std::slice::from_ref(&row), "x", Some(&scope)),
            None,
            "chosen once"
        );
        assert!(enter.enter("x", Some(&scope), Disposition::NewTab));
        assert_eq!(
            enter.rows_changed(std::slice::from_ref(&row), "xy", Some(&scope)),
            None,
            "the text changed"
        );
        assert_eq!(
            enter.rows_changed(std::slice::from_ref(&row), "x", Some(&scope)),
            None
        );
    }
}
