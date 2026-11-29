// Ported from ardia apps/browser/src/state/plugins/pageNames.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Route::PluginPage` (issue #286): the page of a plugin in a tab, over the placeholder of [`fixture`].
//!
//! The tab's `ardia://<plugin>` URL names the plugin and the page path ([`plugin_page_of`], [`plugin_page_path`]);
//! [`route_of`] maps such a URL to the route. `RIA_OPEN=plugin-page` opens it, and `RIA_PLUGIN_PAGE_SCENE` picks
//! the proof state: `node` (default), `file`, `private`, `off`, `starting` or `stopped`.
//!
//! Changes from Ardia:
//! - `PLATFORM_FEATURES.plugins` and the plugin listings and records are the fixture's ([`fixture::PluginPageFixture::has_page`]).
//! - `PAGE_URL` is matched by hand: ria-ui has no regex dependency.

pub mod fixture;
#[expect(
    clippy::module_inception,
    reason = "the issue's file plan: plugins/page/page.rs"
)]
pub mod page;

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use ria_state::shared::plugin_names::is_page_path;
use rune::{Cx, El, el};

use self::fixture::{TAB, with_fixture};
use crate::host::Host;
use crate::route::Route;

/// `PAGE_URL` (pageNames.ts:6): `ardia://<name><path><query><fragment>`, as `(name, path, query)`. The name is 1 to
/// 40 of `[a-z0-9-]` in any case, not starting with `-`.
fn page_url(url: &str) -> Option<(&str, &str, &str)> {
    let scheme = "ardia://";
    let head = url.get(..scheme.len())?;
    if !head.eq_ignore_ascii_case(scheme) {
        return None;
    }
    let rest = &url[scheme.len()..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .unwrap_or(rest.len());
    let name = &rest[..end];
    if name.is_empty() || name.len() > 40 || name.starts_with('-') {
        return None;
    }
    let (body, fragment) = rest[end..].split_once('#').unwrap_or((&rest[end..], ""));
    // `(?:#.*)?$`: the `.` of a JS pattern stops at a line terminator.
    if fragment.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    let (path, query) = body.split_at(body.find('?').unwrap_or(body.len()));
    if !path.is_empty() && !path.starts_with('/') {
        return None;
    }
    Some((name, path, query))
}

/// `pluginPagePath` (pageNames.ts:11-15): the page path and query of a plugin page URL, or `""`.
pub fn plugin_page_path(url: &str) -> String {
    let (path, query) = page_url(url).map_or(("", ""), |(_, path, query)| (path, query));
    let path = if path == "/" { "" } else { path };
    let path = format!("{path}{query}");
    if is_page_path(&path) {
        path
    } else {
        String::new()
    }
}

/// `pluginPageOf` (pageNames.ts:17-24): the plugin whose page `url` shows, when that plugin has one.
pub fn plugin_page_of(url: &str) -> Option<String> {
    if !PLATFORM_FEATURES.plugins {
        return None;
    }
    let name = page_url(url)?.0.to_ascii_lowercase();
    with_fixture(|f| f.has_page(&name)).then_some(name)
}

/// The route that draws a tab at `url`: `Route::PluginPage` for a plugin page.
pub fn route_of(url: &str) -> Option<Route> {
    plugin_page_of(url).map(|_| Route::PluginPage)
}

/// The screen of `Route::PluginPage`: the plugin page of the fixture's tab.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let url = with_fixture(|f| f.tab_url(TAB).to_owned());
    match plugin_page_of(&url) {
        Some(name) => page::plugin_page(state, TAB, &name, &plugin_page_path(&url)),
        None => el(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_url_gives_its_plugin_and_path() {
        assert_eq!(
            page_url("ARDIA://Reader/a?b=1#c"),
            Some(("Reader", "/a", "?b=1"))
        );
        assert_eq!(page_url("ardia://reader"), Some(("reader", "", "")));
        assert_eq!(page_url("ardia://-reader"), None);
        assert_eq!(page_url("ardia://reader.x"), None);
        assert_eq!(page_url(&format!("ardia://{}", "a".repeat(41))), None);
        assert_eq!(page_url("ardia://reader#a\nb"), None);
        assert_eq!(plugin_page_path("ardia://reader/"), "");
        assert_eq!(
            plugin_page_path("ardia://reader/?ardiaPanel=x"),
            "?ardiaPanel=x"
        );
        assert_eq!(plugin_page_path("ardia://reader/a/../b"), "");
        assert_eq!(
            route_of("ardia://Reader?ardiaPanel=articles"),
            Some(Route::PluginPage)
        );
        assert_eq!(route_of("ardia://history"), None);
    }
}
