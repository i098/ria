// Ported from ardia apps/browser/src/components/pages/InternalPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `InternalPage`: which native page a tab's internal URL shows, the route that draws it, and the tab fields the
//! page sets (its own title, no page favicon, no loading progress).
//!
//! Changes from Ardia:
//! - Ria's shell owns the dispatch: `crate::shell` draws `Route::HistoryPage`, `Route::BookmarksPage` and
//!   `Route::DownloadsPage` in the card in place of the page slot, so no web page loads for them. This module gives
//!   the route of a URL ([`route_of`]) and the props of the page ([`InternalPage`]), and draws nothing itself.
//! - The effect of `InternalPage.tsx:23-30` is [`sync_tab`], which the host calls when the tab shows. It writes
//!   only when a field differs, as the effect does.
//! - The plug-in pages (`pluginPageOf`, `PluginPage`) are not here: `Route::PluginPage` owns them.
//! - `state/pages/urls.ts` (`INTERNAL_PAGES`, `internalPageOf`, `internalQuery`) is ported here, beside its only
//!   reader. An `appUrlRoute` that throws (a line terminator in the fragment) reads as no page.

use ria_core::url::app_urls::{AppPageHost, AppUrlRoute, app_url_route};
use ria_state::shared::url::decode_uri_component;

use super::source::{InternalPageSource, LivePatch, TabPatch};
use crate::route::Route;

/// One internal page: its `ardia://` host, its tab title and the Ria route that draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InternalPageSpec {
    pub host: AppPageHost,
    pub title: &'static str,
    pub route: fn() -> Route,
}

/// `INTERNAL_PAGES` (`state/pages/urls.ts:12-16`), with the route of each page.
pub const INTERNAL_PAGES: [InternalPageSpec; 3] = [
    InternalPageSpec {
        host: AppPageHost::History,
        title: "History",
        route: || Route::HistoryPage,
    },
    InternalPageSpec {
        host: AppPageHost::Bookmarks,
        title: "Bookmarks",
        route: || Route::BookmarksPage,
    },
    InternalPageSpec {
        host: AppPageHost::Downloads,
        title: "Downloads",
        route: || Route::DownloadsPage,
    },
];

/// The spec of `page`.
pub fn spec_of(page: AppPageHost) -> &'static InternalPageSpec {
    &INTERNAL_PAGES[page as usize]
}

/// `internalPageOf` (`state/pages/urls.ts:20-23`).
pub fn internal_page_of(url: &str) -> Option<AppPageHost> {
    if url.is_empty() {
        return None;
    }
    match app_url_route(url) {
        Ok(Some(AppUrlRoute::Page(page))) => Some(page),
        _ => None,
    }
}

/// The Ria route that draws the internal page of `url`, or `None` when `url` is no internal page.
pub fn route_of(url: &str) -> Option<Route> {
    internal_page_of(url).map(|page| (spec_of(page).route)())
}

/// `internalQuery` (`state/pages/urls.ts:25-32`): the decoded `q` parameter, the raw text when it does not decode,
/// or `""`.
pub fn internal_query(url: &str) -> String {
    // `/[?&]q=([^&#]*)/`: the first `?q=` or `&q=`, up to the next `&` or `#`.
    let Some(start) = url
        .match_indices(['?', '&'])
        .map(|(i, _)| i + 1)
        .find(|&i| url[i..].starts_with("q="))
    else {
        return String::new();
    };
    let value = &url[start + 2..];
    let q = &value[..value.find(['&', '#']).unwrap_or(value.len())];
    decode_uri_component(q).unwrap_or_else(|| q.to_owned())
}

/// The props that `InternalPage.tsx:34-39` gives the page of a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InternalPage {
    pub page: AppPageHost,
    pub route: Route,
    /// The tab title (`INTERNAL_PAGES[page].title`).
    pub title: &'static str,
    /// The destination of the tab.
    pub url: String,
    /// The engine profile of the tab: History reads its visits.
    pub profile_id: String,
    /// The bookmark profile of the window: Bookmarks reads its tree, and remounts when it changes
    /// (`key={bookmarkProfile}`).
    pub bookmark_profile_id: String,
    /// The query of the URL: History opens with it.
    pub initial_query: String,
}

impl InternalPage {
    /// The internal page of the tab, or `None` when its destination is no internal page (`InternalPage.tsx:16-21`).
    pub fn of(source: &dyn InternalPageSource, tab_id: &str) -> Option<InternalPage> {
        let url = source.tab_destination(tab_id);
        let page = internal_page_of(&url)?;
        let spec = spec_of(page);
        Some(InternalPage {
            page,
            route: (spec.route)(),
            title: spec.title,
            initial_query: internal_query(&url),
            url,
            profile_id: source.profile_id(tab_id),
            bookmark_profile_id: source.bookmark_profile_id(tab_id),
        })
    }
}

/// The effect of `InternalPage.tsx:23-30`: give the tab the page's URL and title and no favicon when they differ,
/// stop its loading state and back and forward, and set its progress to 0. Returns the page, or `None` (and
/// writes nothing) when the tab shows no internal page.
pub fn sync_tab(source: &dyn InternalPageSource, tab_id: &str) -> Option<InternalPage> {
    let page = InternalPage::of(source, tab_id)?;
    if let Some((url, title)) = source.current_tab(tab_id)
        && (url != page.url || title != page.title)
    {
        source.update_tab(
            tab_id,
            TabPatch {
                url: page.url.clone(),
                title: page.title.into(),
                favicon: None,
            },
        );
    }
    source.update_live(tab_id, LivePatch::default());
    source.set_page_progress(tab_id, 0.0);
    Some(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::layout::source::{PLACEHOLDER_TAB, PlaceholderInternalPages};

    #[test]
    fn internal_urls_map_to_their_pages_and_routes() {
        assert_eq!(route_of("ardia://history"), Some(Route::HistoryPage));
        assert_eq!(route_of("ARDIA://Bookmarks/x"), Some(Route::BookmarksPage));
        assert_eq!(route_of("chrome://downloads"), None, "an engine URL");
        assert_eq!(route_of("ardia://settings"), None);
        assert_eq!(route_of("https://history.com"), None);
        assert_eq!(route_of(""), None);
    }

    #[test]
    fn the_query_decodes_or_stays_raw() {
        assert_eq!(internal_query("ardia://history?q=a%20b"), "a b");
        assert_eq!(internal_query("ardia://history?x=1&q=c&d=2#q=e"), "c");
        assert_eq!(internal_query("ardia://history?q=%E0%A4"), "%E0%A4");
        assert_eq!(internal_query("ardia://history?qq=a"), "");
        assert_eq!(internal_query("ardia://history"), "");
    }

    #[test]
    fn sync_sets_the_title_once_and_clears_the_live_state() {
        let source = PlaceholderInternalPages::default();
        let page = sync_tab(&source, PLACEHOLDER_TAB).unwrap();
        assert_eq!((page.title, page.route), ("History", Route::HistoryPage));
        assert_ne!(page.profile_id, page.bookmark_profile_id);
        sync_tab(&source, PLACEHOLDER_TAB);
        let writes = source.writes.borrow();
        assert_eq!(
            writes.tabs,
            [(
                PLACEHOLDER_TAB.into(),
                TabPatch {
                    url: "ardia://history".into(),
                    title: "History".into(),
                    favicon: None
                }
            )],
            "the second pass finds the fields set"
        );
        assert_eq!(writes.live.len(), 2);
        assert!(
            writes
                .live
                .iter()
                .all(|(_, live)| *live == LivePatch::default())
        );
        assert_eq!(writes.progress.last(), Some(&(PLACEHOLDER_TAB.into(), 0.0)));
        assert!(sync_tab(&source, "no-such-tab").is_none());
    }
}
