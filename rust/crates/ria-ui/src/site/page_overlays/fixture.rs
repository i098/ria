// Ported from ardia apps/browser/src/state/site/hiddenElements.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder data of the page overlays (captain order 2026-11-28: UI first, stores later).
//!
//! `state/site/hiddenElements`, `state/site/selection`, `state/tabs/pageState` and `state/settings` replace
//! [`site_page_overlays_fixture`] when their stores land. State changes and action results stay in this struct.

use std::cell::RefCell;
use std::rc::Rc;

/// One hidden element rule (`HiddenElement`, `hiddenElements.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenElement {
    /// The content-blocker filter; unique per rule.
    pub filter: String,
    pub selector: String,
    /// The rule applies only to the private session.
    pub session: bool,
}

/// A rectangle in page points, before zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The text selection of a page (`PageSelection`, `selection.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct PageSelection {
    pub text: String,
    pub rect: Rect,
}
pub use crate::ui::controls::ClickModifiers;

/// The content blocker's hiding rules (`platform/contentBlocker`): `ria-app` sets it, tests keep the fixture.
pub trait HiddenStore {
    /// The kept `host##selector` filters of the profile, as last read.
    fn filters(&self) -> Vec<String>;
    /// `restoreElements`.
    fn restore(&self, filters: &[String]);
}

thread_local! {
    /// The placeholder provider: the one fixture page, changed in place by the overlay actions.
    static OVERLAYS: RefCell<PageOverlays> = RefCell::new(site_page_overlays_fixture());
    static STORE: RefCell<Option<Rc<dyn HiddenStore>>> = const { RefCell::new(None) };
}

/// Put the content blocker in place of the fixture rules.
pub fn set_store(store: Rc<dyn HiddenStore>) {
    STORE.set(Some(store));
}

/// Read or change the placeholder provider.
pub fn with<R>(f: impl FnOnce(&mut PageOverlays) -> R) -> R {
    OVERLAYS.with(|o| f(&mut o.borrow_mut()))
}

/// `hiddenElementsOn`: with a store, the page is the open tab `url` and its rules are the store's rules that cover
/// its host. A URL that cannot hide elements leaves the fixture.
pub fn load_open_page(url: &str) {
    let Some(store) = STORE.with_borrow(Clone::clone) else {
        return;
    };
    let Some(host) = hiding_host(url) else {
        return;
    };
    let elements = store
        .filters()
        .iter()
        .filter_map(|f| parse_hiding_filter(f))
        .filter(|(rule_host, _)| covers_host(rule_host, &host))
        .map(|(_, e)| e)
        .collect();
    with(|o| {
        o.url = url.to_owned();
        o.host = host;
        o.elements = elements;
    });
}

/// `hidingHost`: the lower-case http(s) host without `www.`.
fn hiding_host(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit('@')
        .next()?
        .split(':')
        .next()?
        .to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    let valid = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-');
    valid.then_some(host)
}

/// `parseHidingFilter`, without the full `HIDING_RULE` check: the store only keeps rules that passed it.
fn parse_hiding_filter(filter: &str) -> Option<(String, HiddenElement)> {
    let (host, selector) = filter.split_once("##")?;
    let element = HiddenElement {
        filter: filter.to_owned(),
        selector: selector.to_owned(),
        session: false,
    };
    Some((host.to_owned(), element))
}

/// `coversHost`.
fn covers_host(rule_host: &str, host: &str) -> bool {
    host == rule_host || host.ends_with(&format!(".{rule_host}"))
}

/// The data of the page overlays and the results of their actions.
#[derive(Clone, Debug, PartialEq)]
pub struct PageOverlays {
    pub url: String,
    pub host: String,
    pub elements: Vec<HiddenElement>,
    /// The change counter of `useHiddenElements`.
    pub changes: u32,
    pub selection: Option<PageSelection>,
    pub zoom: f32,
    /// The page area in points.
    pub viewport: (f32, f32),
    pub engine: String,
    /// The `showSelectionSearch` setting.
    pub selection_search: bool,
    /// The last search the bar ran: the query and its modifiers.
    pub searched: Option<(String, ClickModifiers)>,
    /// Selection mode started by Hide an Element.
    pub hiding: bool,
    /// The hidden-elements panel shows (`pageState` popover `hiddenElements`).
    pub panel_open: bool,
    /// The measured width of the selection bar; 0 until it lays out once.
    pub bar_width: f32,
}

impl PageOverlays {
    /// `restoreHiddenElements`: drop the rules and count a change.
    pub fn restore(&mut self, filters: &[String]) {
        self.elements.retain(|e| !filters.contains(&e.filter));
        self.changes += 1;
        if let Some(store) = STORE.with_borrow(Clone::clone) {
            store.restore(filters);
        }
    }

    /// `startHidingElement`.
    pub fn start_hiding(&mut self) {
        self.hiding = true;
    }

    /// `searchSelection` (`selection.ts:51-60`): normalize the query, clear the selection, keep the result here.
    pub fn search(&mut self, text: &str, modifiers: ClickModifiers) {
        let query = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if query.is_empty() {
            return;
        }
        self.selection = None;
        self.searched = Some((query, modifiers));
    }
}

fn element(filter: &str, selector: &str, session: bool) -> HiddenElement {
    HiddenElement {
        filter: filter.to_owned(),
        selector: selector.to_owned(),
        session,
    }
}

/// The one fixture page: three hidden rules (one private), a selection near the top, zoom 1.25, the panel open.
pub fn site_page_overlays_fixture() -> PageOverlays {
    PageOverlays {
        url: "https://news.example.com/world/2026/11/storm".to_owned(),
        host: "news.example.com".to_owned(),
        elements: vec![
            element(
                "news.example.com##div.cookie-banner",
                "body > div.cookie-banner",
                false,
            ),
            element(
                "news.example.com##aside:nth-of-type(2)",
                "main > section.article aside:nth-of-type(2)",
                true,
            ),
            element(
                "news.example.com###newsletter\\-popup",
                "#newsletter\\-popup",
                false,
            ),
        ],
        changes: 0,
        selection: Some(PageSelection {
            text: "The storm  moved\nnorth overnight and reached the coast before dawn on Tuesday"
                .to_owned(),
            rect: Rect {
                x: 120.0,
                y: 64.0,
                width: 320.0,
                height: 18.0,
            },
        }),
        zoom: 1.25,
        viewport: (900.0, 600.0),
        engine: "Google".to_owned(),
        selection_search: true,
        searched: None,
        hiding: false,
        panel_open: true,
        bar_width: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rules(RefCell<Vec<String>>);

    impl HiddenStore for Rules {
        fn filters(&self) -> Vec<String> {
            self.0.borrow().clone()
        }
        fn restore(&self, filters: &[String]) {
            self.0.borrow_mut().retain(|f| !filters.contains(f));
        }
    }

    #[test]
    fn the_open_page_lists_the_store_rules_of_its_host_and_restores_through_the_store() {
        let rules = [
            "rust-lang.org##div.ad",
            "blog.rust-lang.org##aside",
            "other.org##p",
        ];
        let store = Rc::new(Rules(RefCell::new(rules.map(String::from).to_vec())));
        set_store(store.clone());
        load_open_page("https://WWW.Blog.Rust-lang.org:443/x?y");
        let filters = with(|o| {
            assert_eq!(o.host, "blog.rust-lang.org");
            o.elements
                .iter()
                .map(|e| e.filter.clone())
                .collect::<Vec<_>>()
        });
        assert_eq!(
            filters,
            ["rust-lang.org##div.ad", "blog.rust-lang.org##aside"]
        );
        with(|o| o.restore(&filters[..1]));
        assert_eq!(
            store.filters(),
            ["blog.rust-lang.org##aside", "other.org##p"]
        );
        load_open_page("about:blank");
        assert_eq!(with(|o| o.host.clone()), "blog.rust-lang.org");
    }
}
