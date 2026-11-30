// Ported from ardia apps/browser/src/components/omnibox/useSuggestions.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows of the bar: the tabs, history, bookmarks, remote suggestions, commands, extensions, bangs and provider
//! sections, ranked by `ria_core::omnibox::suggest::build_suggestions`.
//!
//! Changes from Ardia:
//! - The stores are the [`SuggestSource`] trait, and the remote suggestions the [`RemoteSuggest`] trait.
//!   [`DemoSource`] and [`EmptyRemote`] stand in until `ria_state::tabs`, `::history`, `::bookmarks`,
//!   `::omnibox::bar_actions`, `::extensions`, `::omnibox::config_providers` and `::omnibox::suggest_transport`
//!   replace them.
//! - The source gives the bookmark rows of the bookmark engine of the window; the candidate pool of the history
//!   and the bookmarks is the cache, built again only when either list changes. The pool is built when the bar
//!   asks, not warmed in 4 ms slices (`prepareSuggestions`).
//! - A remote answer comes back when it is asked; [`Suggestions::remote_answer`] takes a late one.
//!   `remoteSuggestionsAllowed` (the profile switch) is the `suggestions` setting until profiles have it.
//! - The bang table is the bundled list, loaded once per thread the first time a query has a `!`.
//! - The trace marks and the telemetry (`barFieldMarks`, `noteSiteSuggestionShown`, `during`) are not ported.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use ria_core::omnibox::candidate_pool::Pool;
use ria_core::omnibox::suggest::{Narrowing, build_suggestions};
use ria_core::omnibox::suggestion::{
    BookmarkRow, CommandAction, HistoryRow, SourceTab, SuggestEngine, SuggestOptions,
    SuggestionResult, SuggestionSource,
};
use ria_core::search::bang_list::BANG_LISTS;
use ria_core::search::bangs::{BangTable, bang_table, find_bang, join_bang_tables};
use ria_core::search::engines::{
    BUILT_IN_ENGINES, RemoteSite, RemoteSuggestions, SearchEngine, engine_by_id,
};
use ria_core::search::site_search::{ScopeKind, SearchScope};
use ria_state::omnibox::{CommandBarStart, OmniboxProvider};

use super::dropdown_start::{OpenTab, PinPlace};
use super::extensions::{BarExtension, bar_extensions};
use super::provider_sections::{NoProviders, ProviderAsk, ProviderQuery, ProviderSections};
use ria_core::omnibox::open_tabs::OpenTabRow;

/// The stores the rows come from. Each list is of the profile of the window.
pub trait SuggestSource {
    /// The open tabs (`useTabs`, of the profile).
    fn tabs(&self) -> Vec<SourceTab>;
    /// The visited pages (`useSuggestionHistory`).
    fn history(&self) -> Vec<HistoryRow>;
    /// The bookmarks of the bookmark engine of the window (`engineBookmarks`).
    fn bookmarks(&self) -> Vec<BookmarkRow>;
    /// The commands of the bar (`currentBarActions`).
    fn actions(&self) -> Vec<CommandAction>;
    /// The installed extensions of the window (`useWindowExtensions`).
    fn extensions(&self) -> Vec<BarExtension>;
    /// The active omnibox providers (`useActiveProviders`).
    fn providers(&self) -> Vec<OmniboxProvider>;
    /// The open tabs by their last use, for the start of a New Tab bar (`openTabsByUse`).
    fn open_tabs(&self) -> Vec<OpenTab>;
}

/// The remote suggestions of a search engine (`createSuggestFetcher`).
pub trait RemoteSuggest {
    /// Asks the engine `engine_id` for suggestions of `query`.
    fn request(&mut self, engine_id: &str, query: &str) -> RemoteSuggestions;
    /// Drops a request that runs.
    fn cancel(&mut self);
}

/// No remote suggestions.
#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyRemote;

impl RemoteSuggest for EmptyRemote {
    fn request(&mut self, _engine_id: &str, _query: &str) -> RemoteSuggestions {
        RemoteSuggestions::default()
    }
    fn cancel(&mut self) {}
}

/// The settings that the rows read.
#[derive(Clone, Debug, PartialEq)]
pub struct BarSettings {
    /// `commandBarHistory`: the history gives rows.
    pub history_rows: bool,
    /// `searchSuggestions`: the engine gives rows.
    pub suggestions: bool,
    /// `commandBarStart`: what the bar of a New Tab lists before anything is typed.
    pub start: CommandBarStart,
}

impl Default for BarSettings {
    fn default() -> Self {
        BarSettings {
            history_rows: true,
            suggestions: true,
            start: CommandBarStart::default(),
        }
    }
}

/// Placeholder data: two tabs, four visited pages, no bookmarks, two commands and no extensions.
#[derive(Clone, Copy, Debug, Default)]
pub struct DemoSource;

/// A day in milliseconds, for the visit times of [`DemoSource`].
const DAY_MS: f64 = 86_400_000.0;
/// A fixed "now" of [`DemoSource`] (2026-11-01), so its rows rank the same on every run.
pub const DEMO_NOW_MS: f64 = 1_793_491_200_000.0;

impl SuggestSource for DemoSource {
    fn tabs(&self) -> Vec<SourceTab> {
        let tab = |id: &str, url: &str, title: &str| SourceTab {
            id: id.into(),
            url: url.into(),
            title: title.into(),
            custom_title: None,
            favicon: None,
        };
        vec![
            tab(
                "demo-tab-1",
                "https://github.com/i098/ria",
                "i098/ria: Ria browser",
            ),
            tab("demo-tab-2", "https://docs.rs/rune", "rune - Rust docs"),
        ]
    }

    fn history(&self) -> Vec<HistoryRow> {
        let visit = |url: &str, title: &str, visits: f64, days_ago: f64| HistoryRow {
            url: url.into(),
            title: title.into(),
            favicon: None,
            visits,
            last_visit: DEMO_NOW_MS - days_ago * DAY_MS,
        };
        vec![
            visit("https://github.com/", "GitHub", 40.0, 0.1),
            visit("https://news.ycombinator.com/", "Hacker News", 25.0, 0.5),
            visit("https://www.wikipedia.org/", "Wikipedia", 8.0, 2.0),
            visit(
                "https://gitlab.com/explore",
                "Explore projects · GitLab",
                3.0,
                6.0,
            ),
        ]
    }

    fn bookmarks(&self) -> Vec<BookmarkRow> {
        Vec::new()
    }

    fn actions(&self) -> Vec<CommandAction> {
        let action =
            |id: &str, title: &str, icon: &str, hint: &str, keywords: &[&str]| CommandAction {
                id: id.into(),
                title: title.into(),
                keywords: keywords.iter().map(|k| (*k).into()).collect(),
                icon: Some(icon.into()),
                hint: Some(hint.into()),
            };
        vec![
            action("closeTab", "Close Tab", "xmark", "⌘W", &["close", "tab"]),
            action(
                "copyUrl",
                "Copy URL",
                "link",
                "⇧⌘C",
                &["copy", "url", "link"],
            ),
        ]
    }

    fn extensions(&self) -> Vec<BarExtension> {
        Vec::new()
    }

    fn providers(&self) -> Vec<OmniboxProvider> {
        Vec::new()
    }

    fn open_tabs(&self) -> Vec<OpenTab> {
        self.tabs()
            .into_iter()
            .enumerate()
            .map(|(i, t)| OpenTab {
                row: OpenTabRow {
                    id: t.id,
                    url: t.url,
                    title: t.title,
                    favicon: t.favicon,
                    last_active_at: DEMO_NOW_MS - i as f64 * 60_000.0,
                },
                pin: (i == 0).then_some(PinPlace::Row),
            })
            .collect()
    }
}

thread_local! {
    static SOURCE: RefCell<Option<Rc<dyn SuggestSource>>> = const { RefCell::new(None) };
}

/// Put a store in place of [`DemoSource`] for the bars of this thread (`ria-app` registers it).
pub fn set_source(source: Rc<dyn SuggestSource>) {
    SOURCE.with(|s| *s.borrow_mut() = Some(source));
}

/// Runs `f` on the source of this thread: the store when one is set, else [`DemoSource`].
pub fn with_source<R>(f: impl FnOnce(&dyn SuggestSource) -> R) -> R {
    match SOURCE.with(|s| s.borrow().clone()) {
        Some(store) => f(&*store),
        None => f(&DemoSource),
    }
}

/// What the rows are built for (`useSuggestions.ts:59-77`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SuggestInput<'a> {
    pub text: &'a str,
    pub active: bool,
    pub current_tab_id: Option<&'a str>,
    pub current_url: Option<&'a str>,
    pub scope: Option<&'a SearchScope>,
    pub prevent_inline: bool,
    /// The clock time; `None` reads the clock.
    pub now_ms: Option<f64>,
}

/// `suggestEngine` (`useSuggestions.ts:55-57`): the engine of an engine scope, else the default engine.
fn suggest_engine<'a>(
    scope: Option<&SearchScope>,
    engines: &'a [SearchEngine],
    fallback: &'a SearchEngine,
) -> &'a SearchEngine {
    match scope {
        Some(s) if s.kind == ScopeKind::Engine => engine_by_id(engines, s.engine_id.as_deref()),
        _ => fallback,
    }
}

/// `/^[a-z][a-z0-9+.-]*:\/\//i`.
fn has_scheme(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once("://") else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// Whether the engine is asked (`useSuggestions.ts:117-124`): an active bar with suggestions on, a query, no bang,
/// no scheme, and no history or provider scope. Returns the query to ask.
pub fn remote_query<'a>(
    query: &'a str,
    active: bool,
    suggestions_on: bool,
    bang: bool,
    scope: Option<&SearchScope>,
) -> Option<&'a str> {
    let q = query.strip_prefix('?').unwrap_or(query).trim();
    let scoped_out =
        scope.is_some_and(|s| matches!(s.kind, ScopeKind::History | ScopeKind::Provider));
    (active && suggestions_on && !q.is_empty() && !bang && !has_scheme(q) && !scoped_out)
        .then_some(q)
}

/// `remoteList` (`useSuggestions.ts:128-133`): the answer for `query`, or the rows of an answer for an earlier
/// prefix of it that still start with it.
pub fn remote_rows(answered: &str, list: &[String], query: &str) -> Vec<String> {
    if answered == query {
        return list.to_vec();
    }
    let q = query.to_lowercase();
    if answered.is_empty() || !q.starts_with(&answered.to_lowercase()) {
        return Vec::new();
    }
    list.iter()
        .filter(|s| s.to_lowercase().starts_with(&q))
        .cloned()
        .collect()
}

/// `remoteSites` (`useSuggestions.ts:135-140`): as [`remote_rows`], for a site by its title or its address
/// without the scheme and `www.`.
pub fn remote_site_rows(answered: &str, sites: &[RemoteSite], query: &str) -> Vec<RemoteSite> {
    if answered == query {
        return sites.to_vec();
    }
    let q = query.to_lowercase();
    if answered.is_empty() || !q.starts_with(&answered.to_lowercase()) {
        return Vec::new();
    }
    let bare = |url: &str| {
        let lower = url.to_lowercase();
        let rest = lower
            .strip_prefix("https://")
            .or_else(|| lower.strip_prefix("http://"))
            .map(|r| r.strip_prefix("www.").unwrap_or(r).to_owned());
        rest.unwrap_or(lower)
    };
    sites
        .iter()
        .filter(|s| s.title.to_lowercase().starts_with(&q) || bare(&s.url).starts_with(&q))
        .cloned()
        .collect()
}

thread_local! {
    /// The bundled bang lists (`useBangs`), parsed once per thread. A stored or fetched list replaces them when
    /// `ria_state::omnibox::bangs` lands.
    static BANGS: OnceCell<Rc<BangTable>> = const { OnceCell::new() };
}

/// The bang table, loaded the first time a query has a `!`.
fn bangs() -> Rc<BangTable> {
    BANGS.with(|cell| {
        cell.get_or_init(|| {
            Rc::new(join_bang_tables(
                BANG_LISTS.iter().map(|l| bang_table((*l).into())).collect(),
            ))
        })
        .clone()
    })
}

/// The candidate pool of one history and bookmark list.
struct PoolCache {
    history: Vec<HistoryRow>,
    bookmarks: Vec<BookmarkRow>,
    pool: Pool,
    narrowing: Narrowing,
}

/// `useSuggestions` (`useSuggestions.ts:59-167`): the state of the rows of one bar.
pub struct Suggestions {
    remote: Box<dyn RemoteSuggest>,
    providers: ProviderSections,
    /// The query and the answer of the last remote request.
    answered: (String, RemoteSuggestions),
    /// The engine and the query of the request that runs or ran.
    asked: Option<(String, String)>,
    pool: Option<PoolCache>,
}

impl Default for Suggestions {
    fn default() -> Self {
        Suggestions::new(Box::new(EmptyRemote), Box::new(NoProviders))
    }
}

impl Suggestions {
    pub fn new(remote: Box<dyn RemoteSuggest>, providers: Box<dyn ProviderQuery>) -> Suggestions {
        Suggestions {
            remote,
            providers: ProviderSections::new(providers),
            answered: (String::new(), RemoteSuggestions::default()),
            asked: None,
            pool: None,
        }
    }

    /// A late answer of the engine for `query`.
    pub fn remote_answer(&mut self, query: &str, answer: RemoteSuggestions) {
        self.answered = (query.to_owned(), answer);
    }

    /// The pool and the narrowing of the history and bookmarks, built again when either changed.
    fn pool(
        &mut self,
        history: Vec<HistoryRow>,
        bookmarks: Vec<BookmarkRow>,
    ) -> Option<&mut PoolCache> {
        let fresh = self
            .pool
            .as_ref()
            .is_some_and(|p| p.history == history && p.bookmarks == bookmarks);
        if !fresh {
            self.pool = Pool::new(&history, &bookmarks).ok().map(|pool| PoolCache {
                history,
                bookmarks,
                pool,
                narrowing: Narrowing::default(),
            });
        }
        self.pool.as_mut()
    }

    /// The rows and the inline completion for `input`.
    pub fn suggest(
        &mut self,
        input: SuggestInput<'_>,
        source: &dyn SuggestSource,
        settings: &BarSettings,
    ) -> SuggestionResult {
        let query = input.text.trim();
        let engines: &[SearchEngine] = &BUILT_IN_ENGINES;
        let engine = &engines[0];
        let from_engine = suggest_engine(input.scope, engines, engine);
        let table = (input.active && input.scope.is_none() && query.contains('!')).then(bangs);
        let bang = table
            .as_deref()
            .and_then(|t| find_bang(query, Some(t)))
            .is_some();

        match remote_query(query, input.active, settings.suggestions, bang, input.scope) {
            None => {
                if self.asked.take().is_some() {
                    self.remote.cancel();
                }
            }
            Some(q) => {
                let ask = (from_engine.id.clone(), q.to_owned());
                if self.asked.as_ref() != Some(&ask) {
                    let answer = self.remote.request(&ask.0, &ask.1);
                    self.asked = Some(ask);
                    self.answered = (query.to_owned(), answer);
                }
            }
        }

        let provider_list = source.providers();
        let sections = self.providers.sections(
            ProviderAsk {
                text: input.text,
                active: input.active,
                scope: input.scope,
                skip: bang,
            },
            &provider_list,
        );

        let provider_scope = input.scope.is_some_and(|s| s.kind == ScopeKind::Provider);
        if !input.active || (query.is_empty() && !provider_scope) {
            return SuggestionResult::default();
        }
        let (answered, answer) = &self.answered;
        let remote = remote_rows(answered, &answer.queries, query);
        let remote_sites = match input.scope {
            Some(_) => Vec::new(),
            None => remote_site_rows(answered, &answer.sites, query),
        };
        let options = SuggestOptions {
            now: input.now_ms,
            engine: Some(SuggestEngine {
                name: engine.name.clone(),
                url: engine.url.clone(),
            }),
            remote,
            remote_sites,
            actions: source.actions(),
            extensions: bar_extensions(&source.extensions()),
            current_tab_id: input.current_tab_id.map(str::to_owned),
            current_url: input.current_url.map(str::to_owned),
            scope: input.scope.cloned(),
            prevent_inline: input.prevent_inline,
            bangs: table.as_deref(),
            providers: sections,
            ..SuggestOptions::default()
        };
        let history = if settings.history_rows {
            source.history()
        } else {
            Vec::new()
        };
        let Some(cache) = self.pool(history, source.bookmarks()) else {
            return SuggestionResult::default();
        };
        let rows = SuggestionSource {
            tabs: source.tabs(),
            history: cache.history.clone(),
            bookmarks: cache.bookmarks.clone(),
        };
        build_suggestions(
            input.text,
            &rows,
            &options,
            &mut cache.pool,
            &mut cache.narrowing,
        )
        .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_core::omnibox::suggestion::Suggestion;

    fn input(text: &str) -> SuggestInput<'_> {
        SuggestInput {
            text,
            active: true,
            now_ms: Some(DEMO_NOW_MS),
            ..SuggestInput::default()
        }
    }

    #[test]
    fn an_idle_bar_or_an_empty_query_has_no_rows() {
        let mut rows = Suggestions::default();
        let settings = BarSettings::default();
        assert!(
            rows.suggest(
                SuggestInput {
                    active: false,
                    ..input("git")
                },
                &DemoSource,
                &settings
            )
            .items
            .is_empty()
        );
        assert!(
            rows.suggest(input("  "), &DemoSource, &settings)
                .items
                .is_empty()
        );
    }

    #[test]
    fn the_demo_source_gives_tab_history_and_command_rows() {
        let mut rows = Suggestions::default();
        let settings = BarSettings::default();
        let git = rows.suggest(input("git"), &DemoSource, &settings);
        assert!(
            git.items.iter().any(|s| matches!(
                s,
                Suggestion::Page {
                    tab_id: Some(_),
                    ..
                }
            )),
            "{git:?}"
        );
        assert!(
            git.items
                .iter()
                .any(|s| matches!(s, Suggestion::Page { visited: true, .. })),
            "{git:?}"
        );
        assert!(git.completion.starts_with("hub.com"), "{git:?}");
        let close = rows.suggest(input("close"), &DemoSource, &settings);
        assert!(
            close
                .items
                .iter()
                .any(|s| matches!(s, Suggestion::Action { title, .. } if title == "Close Tab")),
            "{close:?}"
        );
        // Without history rows the history page gives no row.
        let off = BarSettings {
            history_rows: false,
            ..settings
        };
        let wiki = rows.suggest(input("wikip"), &DemoSource, &off);
        assert!(
            !wiki
                .items
                .iter()
                .any(|s| matches!(s, Suggestion::Page { visited: true, .. })),
            "{wiki:?}"
        );
    }

    /// Answers every query with two rows, and counts the requests.
    struct Echo(Rc<std::cell::Cell<u32>>);

    impl RemoteSuggest for Echo {
        fn request(&mut self, _engine_id: &str, query: &str) -> RemoteSuggestions {
            self.0.set(self.0.get() + 1);
            RemoteSuggestions {
                queries: vec![format!("{query} one"), format!("{query} two")],
                sites: Vec::new(),
            }
        }
        fn cancel(&mut self) {}
    }

    #[test]
    fn the_engine_is_asked_once_per_query_and_never_for_an_address() {
        assert_eq!(remote_query("?rust", true, true, false, None), Some("rust"));
        assert_eq!(
            remote_query("https://x.test", true, true, false, None),
            None
        );
        assert_eq!(remote_query("rust", true, false, false, None), None);
        assert_eq!(remote_query("rust", true, true, true, None), None);
        let asked = Rc::new(std::cell::Cell::new(0));
        let mut rows = Suggestions::new(Box::new(Echo(asked.clone())), Box::new(NoProviders));
        let settings = BarSettings::default();
        let first = rows.suggest(input("rust lang"), &DemoSource, &settings);
        rows.suggest(input("rust lang"), &DemoSource, &settings);
        assert_eq!(asked.get(), 1);
        assert!(
            first
                .items
                .iter()
                .any(|s| matches!(s, Suggestion::Search { query, .. } if query == "rust lang one")),
            "{first:?}"
        );
    }

    #[test]
    fn a_stale_answer_keeps_the_rows_that_start_with_the_query() {
        let list = ["rust lang".to_owned(), "rusty".to_owned()];
        assert_eq!(remote_rows("rust", &list, "rust l"), ["rust lang"]);
        assert_eq!(remote_rows("rust", &list, "ru"), Vec::<String>::new());
        let sites = [RemoteSite {
            url: "https://www.rust-lang.org/".into(),
            title: "Rust".into(),
        }];
        assert_eq!(remote_site_rows("r", &sites, "rust-l"), sites);
    }
}
