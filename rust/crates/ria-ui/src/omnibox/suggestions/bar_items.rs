// Ported from ardia apps/browser/src/components/omnibox/useBarItems.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows the bar shows and the text of its field: the start rows or the suggestions, held under the pointer,
//! the selected row and its preview, the inline completion and the site search the Tab key offers.
//!
//! Changes from Ardia:
//! - The hook is a value of the bar, [`BarItems`]; [`BarItems::rows`] builds what the hook returns.
//! - `previewText` and `fullUrlShown` of `barText.ts` are ported here: the bar text module of the command bar
//!   is not in Ria yet.
//! - `copyFieldAs` is the bar's to call with [`BarRows::shown_url`]: the field that copies is the bar's.
//! - The scope sources of `offeredScope` are the built-in engines, the hosts of the history and the providers
//!   with a keyword; the engines of the settings replace the built-in ones when settings have them.

use std::collections::HashSet;

use ria_core::omnibox::omnibox::{host_of, url_for_display};
use ria_core::omnibox::suggestion::{Suggestion, SuggestionVia};
use ria_core::omnibox::suggestion_rows::suggestion_key;
use ria_core::search::engines::BUILT_IN_ENGINES;
use ria_core::search::site_search::{
    KeywordProvider, ScopeKind, ScopeSources, SearchScope, offered_site_search,
};
use ria_core::url::page_text::display_url;

use super::dropdown_start::{dropdown_start, open_tabs_start};
use super::inline::Selection;
use super::inline_completion::InlineCompletion;
use super::steady_rows::{Listed, SteadyRows};
use super::suggestions::{BarSettings, SuggestInput, SuggestSource, Suggestions};

/// `displayUrl` of `@ardia/core`.
pub fn shown_url(url: &str) -> String {
    display_url(url, |u| url_for_display(u).unwrap_or_else(|_| u.to_owned()))
}

/// `previewText` (`barText.ts:43-47`): the text a selected row shows in the field.
pub fn preview_text(s: Option<&Suggestion>) -> Option<String> {
    match s? {
        Suggestion::Search { query, .. } => Some(query.clone()),
        Suggestion::Page { url, .. } => Some(shown_url(url)),
        _ => None,
    }
}

/// `fullUrlShown` (`barText.ts:49`): the full URL when the field shows the display form of a page row.
pub fn full_url_shown(value: &str, s: Option<&Suggestion>) -> Option<String> {
    match s? {
        Suggestion::Page { url, .. } if value == shown_url(url) => Some(url.clone()),
        _ => None,
    }
}

/// The name of a scope kind in the steady key.
fn kind_name(kind: ScopeKind) -> &'static str {
    match kind {
        ScopeKind::Engine => "engine",
        ScopeKind::Site => "site",
        ScopeKind::History => "history",
        ScopeKind::Provider => "provider",
    }
}

/// What the bar holds when it builds its rows (`useBarItems.ts:15-43`).
#[derive(Clone, Copy, Debug, Default)]
pub struct BarInput<'a> {
    pub typed: &'a str,
    pub edited: bool,
    pub scope: Option<&'a SearchScope>,
    pub suppress_completion: bool,
    /// The selected row as the bar keeps it; [`BarRows::selected_index`] clamps it.
    pub selected: usize,
    /// The bar is the dropdown of the toolbar.
    pub dropdown: bool,
    /// The bar opens a New Tab.
    pub opens_tab: bool,
    pub tab_id: Option<&'a str>,
    pub current_url: Option<&'a str>,
    /// The selection of the field now.
    pub caret: Selection,
    /// A held key replays into the field.
    pub replaying: bool,
    /// The clock time for the ranking; `None` reads the clock.
    pub now_ms: Option<f64>,
}

/// What the bar shows (`useBarItems.ts:76`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarRows {
    pub items: Vec<Suggestion>,
    pub completion: String,
    pub via: Option<Vec<(String, SuggestionVia)>>,
    /// The completion the field shows after the typed text.
    pub shown_completion: String,
    /// The text of the field: the preview, or the typed text and the shown completion.
    pub value: String,
    pub selected_index: usize,
    pub current: Option<Suggestion>,
    /// The site search that Tab offers.
    pub tab_scope: Option<SearchScope>,
    pub previewing: bool,
    /// The rows are held under the pointer.
    pub rows_held: bool,
    /// The full URL to copy when the field shows a page row's display URL.
    pub shown_url: Option<String>,
}

/// `useBarItems` (`useBarItems.ts:15-77`): the state of the rows of one bar.
#[derive(Default)]
pub struct BarItems {
    pub suggestions: Suggestions,
    pub inline: InlineCompletion,
    steady: SteadyRows,
    over_rows: bool,
}

impl BarItems {
    pub fn new(suggestions: Suggestions, inline: InlineCompletion) -> BarItems {
        BarItems {
            suggestions,
            inline,
            steady: SteadyRows::default(),
            over_rows: false,
        }
    }

    /// The pointer entered or left the list (`rowsHover`); leaving releases held rows.
    pub fn rows_hover(&mut self, over: bool) {
        self.over_rows = over;
        if !over {
            self.steady.release();
        }
    }

    /// `releaseRows`: a panel covers the rows, so they need not hold.
    pub fn release_rows(&mut self) {
        self.steady.release();
    }

    /// The rows and the field text for `input`.
    pub fn rows(
        &mut self,
        input: BarInput<'_>,
        source: &dyn SuggestSource,
        settings: &BarSettings,
    ) -> BarRows {
        let scope = input.scope;
        let suggested = self.suggestions.suggest(
            SuggestInput {
                text: input.typed,
                active: input.edited || scope.is_some(),
                current_tab_id: input.tab_id,
                current_url: input.current_url.filter(|u| !u.is_empty()),
                scope,
                prevent_inline: input.suppress_completion,
                now_ms: input.now_ms,
            },
            source,
            settings,
        );
        let idle = input.opens_tab && scope.is_none() && input.typed.trim().is_empty();
        let items = start_items(&input, idle, source, settings).unwrap_or(suggested.items);
        let listed = Listed {
            items,
            completion: suggested.completion,
        };
        let (Listed { items, completion }, rows_held) =
            self.steady
                .rows(&listed, &steady_key(&input), self.over_rows);

        let selected_index = input.selected.min(items.len().saturating_sub(1));
        let current = items.get(selected_index).cloned();
        let preview = (!idle && selected_index > 0)
            .then(|| preview_text(current.as_ref()).unwrap_or_else(|| input.typed.to_owned()));
        let previewing = preview.is_some();
        let wanted = if input.suppress_completion || scope.is_some() {
            ""
        } else {
            completion.as_str()
        };
        self.inline.update(
            input.typed,
            wanted,
            preview.as_deref(),
            input.replaying,
            input.caret,
        );
        let shown_completion = if previewing {
            String::new()
        } else {
            self.inline.shown(input.typed, input.replaying).to_owned()
        };
        let value = preview.unwrap_or_else(|| format!("{}{shown_completion}", input.typed));
        let tab_scope = (scope.is_none() && input.edited && !previewing)
            .then(|| offered_scope(input.typed, &shown_completion, source))
            .flatten();
        let shown_url = full_url_shown(&value, current.as_ref());
        BarRows {
            items,
            completion,
            via: suggested.via,
            shown_completion,
            value,
            selected_index,
            current,
            tab_scope,
            previewing,
            rows_held,
            shown_url,
        }
    }
}

/// The start rows of an idle bar: the dropdown's current and recent pages, or the New Tab bar's open tabs;
/// `None` when the bar lists its suggestions.
fn start_items(
    input: &BarInput<'_>,
    idle: bool,
    source: &dyn SuggestSource,
    settings: &BarSettings,
) -> Option<Vec<Suggestion>> {
    if input.dropdown && !input.edited && input.scope.is_none() {
        let tabs = source.tabs();
        let current = tabs.iter().find(|t| Some(t.id.as_str()) == input.tab_id);
        let history = settings
            .history_rows
            .then(|| source.history())
            .unwrap_or_default();
        return Some(dropdown_start(true, current, &history));
    }
    idle.then(|| open_tabs_start(true, &source.open_tabs(), input.tab_id, &settings.start))
}

/// The key the rows hold under (`useBarItems.ts:47`): the scope's kind and name, and the typed text.
fn steady_key(input: &BarInput<'_>) -> String {
    let scope = input.scope;
    format!(
        "{}:{}:{}",
        scope.map_or("", |s| kind_name(s.kind)),
        scope.map_or("", |s| s.name.as_str()),
        input.typed
    )
}

/// `offeredScope` (`state/omnibox/scopes.ts:17-19`).
fn offered_scope(typed: &str, completion: &str, source: &dyn SuggestSource) -> Option<SearchScope> {
    let mut seen = HashSet::new();
    let hosts: Vec<String> = source
        .history()
        .iter()
        .map(|h| host_of(&h.url))
        .filter(|h| !h.is_empty() && seen.insert(h.clone()))
        .collect();
    let providers: Vec<KeywordProvider> = source
        .providers()
        .into_iter()
        .filter_map(|p| {
            Some(KeywordProvider {
                keyword: p.keyword?,
                id: p.id,
                title: p.title,
                host: None,
                url: None,
            })
        })
        .collect();
    offered_site_search(
        typed,
        completion,
        &ScopeSources {
            engines: &BUILT_IN_ENGINES,
            sites: None,
            hosts: &hosts,
            providers: &providers,
        },
    )
}

/// The key of the selected row, for a caller that tracks it.
pub fn selected_key(rows: &BarRows) -> Option<String> {
    rows.current.as_ref().map(suggestion_key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omnibox::suggestions::suggestions::{DEMO_NOW_MS, DemoSource};

    fn input(typed: &str) -> BarInput<'_> {
        BarInput {
            typed,
            edited: true,
            caret: Selection::caret(typed.len()),
            now_ms: Some(DEMO_NOW_MS),
            ..BarInput::default()
        }
    }

    #[test]
    fn typing_completes_inline_and_a_lower_row_previews() {
        let mut bar = BarItems::default();
        let settings = BarSettings::default();
        let rows = bar.rows(input("git"), &DemoSource, &settings);
        assert!(rows.items.len() > 1, "{rows:?}");
        assert_eq!(rows.selected_index, 0);
        assert!(!rows.previewing);
        assert_eq!(rows.value, format!("git{}", rows.shown_completion));
        assert!(rows.shown_completion.starts_with("hub.com"), "{rows:?}");

        let rows = bar.rows(
            BarInput {
                selected: 1,
                ..input("git")
            },
            &DemoSource,
            &settings,
        );
        assert!(rows.previewing);
        assert_eq!(rows.shown_completion, "");
        assert_eq!(
            Some(rows.value.clone()),
            preview_text(rows.current.as_ref())
        );
        if let Some(Suggestion::Page { url, .. }) = &rows.current {
            assert_eq!(rows.shown_url.as_deref(), Some(url.as_str()));
        }

        // The selection stays inside the rows.
        let rows = bar.rows(
            BarInput {
                selected: 99,
                ..input("git")
            },
            &DemoSource,
            &settings,
        );
        assert_eq!(rows.selected_index, rows.items.len() - 1);
    }

    #[test]
    fn the_idle_bars_list_their_start_rows() {
        let mut bar = BarItems::default();
        let settings = BarSettings::default();
        let dropdown = bar.rows(
            BarInput {
                edited: false,
                dropdown: true,
                tab_id: Some("demo-tab-1"),
                ..input("")
            },
            &DemoSource,
            &settings,
        );
        assert_eq!(dropdown.items.len(), 5, "{dropdown:?}");
        assert_eq!(dropdown.items[0].url(), Some("https://github.com/i098/ria"));
        let new_tab = bar.rows(
            BarInput {
                edited: false,
                opens_tab: true,
                tab_id: Some("demo-tab-2"),
                ..input("")
            },
            &DemoSource,
            &settings,
        );
        let ids: Vec<_> = new_tab
            .items
            .iter()
            .filter_map(|s| match s {
                Suggestion::Page { tab_id, .. } => tab_id.as_deref(),
                _ => None,
            })
            .collect();
        assert!(!ids.is_empty(), "{new_tab:?}");
        assert!(
            !ids.contains(&"demo-tab-2"),
            "the active tab is left out: {new_tab:?}"
        );
        assert!(!new_tab.previewing);
    }

    #[test]
    fn a_scope_drops_the_completion_and_the_tab_offer() {
        let mut bar = BarItems::default();
        let settings = BarSettings::default();
        let scope = SearchScope {
            kind: ScopeKind::Site,
            name: "GitHub".into(),
            host: "github.com".into(),
            url: "https://github.com/search?q=%s".into(),
            engine_id: None,
            provider_id: None,
        };
        let rows = bar.rows(
            BarInput {
                scope: Some(&scope),
                ..input("rune")
            },
            &DemoSource,
            &settings,
        );
        assert_eq!(rows.shown_completion, "");
        assert_eq!(rows.tab_scope, None);
    }

    #[test]
    fn preview_and_copy_text_of_a_row() {
        let page = Suggestion::Page {
            url: "https://github.com/".into(),
            title: "GitHub".into(),
            favicon: None,
            tab_id: None,
            bookmarked: false,
            visited: true,
        };
        assert_eq!(preview_text(Some(&page)).as_deref(), Some("github.com"));
        assert_eq!(
            full_url_shown("github.com", Some(&page)).as_deref(),
            Some("https://github.com/")
        );
        assert_eq!(full_url_shown("github.co", Some(&page)), None);
        assert_eq!(preview_text(None), None);
    }
}
