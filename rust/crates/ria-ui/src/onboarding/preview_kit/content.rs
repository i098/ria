// Ported from ardia apps/browser/src/components/onboarding/previews/content.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sample tabs, articles and suggestions that the previews draw. They are made up: no preview reads real
//! browsing history.
//!
//! Changes from Ardia:
//! - [`sample_content`] gathers the records in one place for the screens that draw them (the placeholder data of
//!   issue #229). The suggestions are the `CURRENT` list of `scenes/SceneParts.tsx:62-66`.
//! - A tab is compared by its title and icon, not by object identity, so [`NEW_TAB`] is found by `is_new_tab`.

use super::tokens::{ArticleTints, Pair, article_tints, tab_tints};

/// A sample tab (`Tab`, content.ts:3). `color` is a `#rrggbb` tint and `icon` a symbol name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab {
    pub title: &'static str,
    pub host: &'static str,
    pub color: &'static str,
    pub icon: &'static str,
}

const fn t(
    title: &'static str,
    host: &'static str,
    color: &'static str,
    icon: &'static str,
) -> Tab {
    Tab {
        title,
        host,
        color,
        icon,
    }
}

/// `TABS` (content.ts:5-13).
pub const TABS: [Tab; 7] = [
    t(
        "Field Notes",
        "fieldnotes.blog",
        tab_tints::NOTES,
        "leaf.fill",
    ),
    t(
        "Inbox",
        "mail.fastmail.com",
        tab_tints::MAIL,
        "envelope.fill",
    ),
    t(
        "Weekend in Lisbon",
        "maps.apple.com",
        tab_tints::MAPS,
        "map.fill",
    ),
    t("Q4 roadmap", "docs.new", tab_tints::DOCS, "doc.text.fill"),
    t(
        "Focus mix",
        "music.apple.com",
        tab_tints::MUSIC,
        "music.note",
    ),
    t(
        "Sourdough, day 2",
        "cooking.nytimes.com",
        tab_tints::COOKING,
        "fork.knife",
    ),
    t(
        "Pull requests",
        "github.com",
        tab_tints::GITHUB,
        "arrow.triangle.pull",
    ),
];
/// `NEW_TAB` (content.ts:14): the New Tab row.
pub const NEW_TAB: Tab = t("New Tab", "", tab_tints::NEW_TAB, "plus");
/// `BLANK` (content.ts:15): a blank tab.
pub const BLANK: Tab = t("New Tab", "", tab_tints::BLANK, "globe");

/// `tab` (content.ts:16): sample tab `i`, wrapping round the list.
pub fn tab(i: usize) -> Tab {
    TABS[i % TABS.len()]
}

impl Tab {
    pub fn is_new_tab(&self) -> bool {
        *self == NEW_TAB
    }
}

/// The scenic hero of an article: each layer a light and dark colour (`Article.hero`, content.ts:26).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hero {
    pub sky: Pair<&'static str>,
    pub sun: Pair<&'static str>,
    pub far: Pair<&'static str>,
    pub near: Pair<&'static str>,
    pub sea: Pair<&'static str>,
}

/// A sample article (`Article`, content.ts:20-27).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Article {
    pub site: &'static str,
    pub band: Pair<&'static str>,
    pub title: &'static str,
    pub byline: &'static str,
    pub body: &'static str,
    pub hero: Hero,
}

/// `heroOf` (content.ts:29).
const fn hero_of(a: ArticleTints) -> Hero {
    Hero {
        sky: a.sky,
        sun: a.sun,
        far: a.far,
        near: a.near,
        sea: a.sea,
    }
}

/// `NOTES` (content.ts:31-38).
pub const NOTES: Article = Article {
    site: "Field Notes",
    band: article_tints::NOTES.band,
    title: "A slow morning on the coast trail",
    byline: "Mara Lindqvist · 6 min read",
    body: "We left before the fog lifted, coffee in the side pocket, and walked until the cliffs ran out. Nobody else was there, just gulls and the sound of the tide coming back in.",
    hero: hero_of(article_tints::NOTES),
};

/// `TRIP` (content.ts:40-47).
pub const TRIP: Article = Article {
    site: "Wanderlog",
    band: article_tints::TRIP.band,
    title: "Three days in Lisbon",
    byline: "Itinerary · 12 places · shared with 2",
    body: "Day one starts in Alfama with pastéis de nata at the corner bakery, then the 28 tram up to the castle before the crowds arrive.",
    hero: hero_of(article_tints::TRIP),
};

/// `SITE` (content.ts:49): the site colour of the site-tinted toolbar, light and dark.
pub const SITE: Pair<&str> = NOTES.band;

/// A sample omnibox suggestion (`Suggestion`, content.ts:51): a favicon or a symbol, a title, and an optional
/// detail after the title and hint at the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Suggestion {
    pub icon: Option<&'static str>,
    pub fav: Option<Tab>,
    pub title: &'static str,
    pub detail: Option<&'static str>,
    pub hint: Option<&'static str>,
}

/// The sample records of the previews.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleContent {
    pub articles: [Article; 2],
    pub tabs: [Tab; 7],
    pub new_tab: Tab,
    pub blank: Tab,
    pub suggestions: Vec<Suggestion>,
}

/// The placeholder data of the kit. Every record is made up; nothing reads the user's history.
pub fn sample_content() -> SampleContent {
    SampleContent {
        articles: [NOTES, TRIP],
        tabs: TABS,
        new_tab: NEW_TAB,
        blank: BLANK,
        suggestions: vec![
            Suggestion {
                icon: None,
                fav: Some(tab(0)),
                title: "A slow morning on the coast trail",
                detail: Some("fieldnotes.blog"),
                hint: None,
            },
            Suggestion {
                icon: None,
                fav: Some(tab(2)),
                title: "Weekend in Lisbon",
                detail: None,
                hint: Some("Switch to Tab"),
            },
            Suggestion {
                icon: Some("magnifyingglass"),
                fav: None,
                title: "coast trail walks",
                detail: None,
                hint: None,
            },
        ],
    }
}
