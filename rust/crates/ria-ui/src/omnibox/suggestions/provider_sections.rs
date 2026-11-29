// Ported from ardia apps/browser/src/components/omnibox/useProviderSections.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The provider sections of the bar: each active provider answers the query with a section, and the sections
//! stay in the order of the providers.
//!
//! Changes from Ardia:
//! - The hook is a value of the bar, [`ProviderSections`], that owns its queries and cancels them when it drops,
//!   as the original cancels on unmount.
//! - The provider queries are the [`ProviderQuery`] trait: [`NoProviders`] answers nothing until
//!   `ria_state::omnibox::provider_queries` gives the real ones. A query answers when it runs; a later port that
//!   answers late adds the sections with [`ProviderSections::answer`].

use ria_core::search::provider_rows::ProviderSection;
use ria_core::search::site_search::{ScopeKind, SearchScope};
use ria_state::omnibox::OmniboxProvider;

/// The queries of the providers (`state/omnibox/providerQueries.ts`).
pub trait ProviderQuery {
    /// Asks each provider for its section of `query`.
    fn run(&mut self, query: &str, providers: &[OmniboxProvider]) -> Vec<ProviderSection>;
    /// Drops the queries that run.
    fn cancel(&mut self);
}

/// No provider answers.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoProviders;

impl ProviderQuery for NoProviders {
    fn run(&mut self, _query: &str, _providers: &[OmniboxProvider]) -> Vec<ProviderSection> {
        Vec::new()
    }
    fn cancel(&mut self) {}
}

/// What the sections are asked for.
#[derive(Clone, Copy, Debug)]
pub struct ProviderAsk<'a> {
    pub text: &'a str,
    pub active: bool,
    pub scope: Option<&'a SearchScope>,
    /// A bang is typed.
    pub skip: bool,
}

/// The providers that answer (`useProviderSections.ts:27-32`): the provider of a provider scope, else the
/// providers without a keyword for a query that is not a `?` search.
pub fn targets(ask: ProviderAsk<'_>, providers: &[OmniboxProvider]) -> Vec<OmniboxProvider> {
    if !ask.active {
        return Vec::new();
    }
    if let Some(scope) = ask.scope.filter(|s| s.kind == ScopeKind::Provider) {
        return providers
            .iter()
            .filter(|p| Some(&p.id) == scope.provider_id.as_ref())
            .cloned()
            .collect();
    }
    let query = ask.text.trim();
    if ask.scope.is_some() || ask.skip || query.is_empty() || query.starts_with('?') {
        return Vec::new();
    }
    providers
        .iter()
        .filter(|p| p.keyword.is_none())
        .cloned()
        .collect()
}

/// `Answered` (`useProviderSections.ts:10`).
#[derive(Clone, Debug, Default, PartialEq)]
struct Answered {
    query: String,
    targets: Vec<OmniboxProvider>,
    sections: Vec<ProviderSection>,
}

/// `useProviderSections` (`useProviderSections.ts:12-52`).
pub struct ProviderSections {
    queries: Box<dyn ProviderQuery>,
    answered: Answered,
    /// The query and the targets of the last run.
    ran: Option<(String, Vec<OmniboxProvider>)>,
}

impl ProviderSections {
    pub fn new(queries: Box<dyn ProviderQuery>) -> ProviderSections {
        ProviderSections {
            queries,
            answered: Answered::default(),
            ran: None,
        }
    }

    /// The sections for `ask`: a new query or new targets run the queries again, and no targets cancel them.
    pub fn sections(
        &mut self,
        ask: ProviderAsk<'_>,
        providers: &[OmniboxProvider],
    ) -> Vec<ProviderSection> {
        let query = ask.text.trim().to_owned();
        let targets = targets(ask, providers);
        let run = (query.clone(), targets.clone());
        if self.ran.as_ref() != Some(&run) {
            self.ran = Some(run);
            if targets.is_empty() {
                self.queries.cancel();
            } else {
                for section in self.queries.run(&query, &targets) {
                    self.answer(&query, &targets, section);
                }
            }
        }
        if self.answered.query == query && self.answered.targets == targets {
            self.answered.sections.clone()
        } else {
            Vec::new()
        }
    }

    /// One section answers (`useProviderSections.ts:42-46`): it replaces the section of its provider, and the
    /// sections keep the order of the providers.
    pub fn answer(&mut self, query: &str, targets: &[OmniboxProvider], section: ProviderSection) {
        let prev = &mut self.answered;
        let mut kept = if prev.query == query && prev.targets == targets {
            std::mem::take(&mut prev.sections)
        } else {
            Vec::new()
        };
        kept.retain(|s| s.id != section.id);
        kept.push(section);
        let rank = |s: &ProviderSection| {
            targets
                .iter()
                .position(|p| p.id == s.id)
                .map_or(-1, |i| i as isize)
        };
        kept.sort_by_key(rank);
        *prev = Answered {
            query: query.to_owned(),
            targets: targets.to_vec(),
            sections: kept,
        };
    }
}

impl Drop for ProviderSections {
    fn drop(&mut self) {
        self.queries.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_core::search::provider_rows::JsValue;
    use std::cell::Cell;
    use std::rc::Rc;

    fn provider(id: &str, keyword: Option<&str>) -> OmniboxProvider {
        OmniboxProvider {
            id: id.into(),
            title: id.into(),
            keyword: keyword.map(Into::into),
        }
    }

    fn section(id: &str) -> ProviderSection {
        ProviderSection {
            id: id.into(),
            title: id.into(),
            rows: JsValue::Null,
        }
    }

    /// Answers in reverse order, and counts runs and cancels.
    struct Reverse(Rc<Cell<(u32, u32)>>);

    impl ProviderQuery for Reverse {
        fn run(&mut self, _query: &str, providers: &[OmniboxProvider]) -> Vec<ProviderSection> {
            let (runs, cancels) = self.0.get();
            self.0.set((runs + 1, cancels));
            providers.iter().rev().map(|p| section(&p.id)).collect()
        }
        fn cancel(&mut self) {
            let (runs, cancels) = self.0.get();
            self.0.set((runs, cancels + 1));
        }
    }

    #[test]
    fn sections_keep_the_provider_order_and_run_once_per_query() {
        let count = Rc::new(Cell::new((0, 0)));
        let mut sections = ProviderSections::new(Box::new(Reverse(count.clone())));
        let providers = [
            provider("a", None),
            provider("k", Some("k")),
            provider("b", None),
        ];
        let ask = ProviderAsk {
            text: "q",
            active: true,
            scope: None,
            skip: false,
        };
        let ids = |s: Vec<ProviderSection>| s.into_iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(ids(sections.sections(ask, &providers)), ["a", "b"]);
        assert_eq!(ids(sections.sections(ask, &providers)), ["a", "b"]);
        assert_eq!(count.get(), (1, 0));
        // A `?` search asks no provider and cancels the queries.
        assert!(
            sections
                .sections(ProviderAsk { text: "?q", ..ask }, &providers)
                .is_empty()
        );
        assert_eq!(count.get(), (1, 1));
        drop(sections);
        assert_eq!(count.get(), (1, 2), "cancelled on drop");
    }

    #[test]
    fn a_provider_scope_asks_its_provider_even_without_text() {
        let providers = [provider("a", None), provider("k", Some("k"))];
        let scope = SearchScope {
            kind: ScopeKind::Provider,
            name: "K".into(),
            host: String::new(),
            url: String::new(),
            engine_id: None,
            provider_id: Some("k".into()),
        };
        let ask = ProviderAsk {
            text: "",
            active: true,
            scope: Some(&scope),
            skip: false,
        };
        assert_eq!(targets(ask, &providers), [providers[1].clone()]);
        assert!(
            targets(
                ProviderAsk {
                    active: false,
                    ..ask
                },
                &providers
            )
            .is_empty()
        );
    }
}
