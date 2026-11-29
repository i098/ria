// Ported from ardia apps/browser/src/state/site/hiddenElements.ts and apps/browser/src/state/site/selection.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder data of the page overlays (captain order 2026-11-28: UI first, stores later).
//!
//! `state/site/hiddenElements`, `state/site/selection`, `state/tabs/pageState` and `state/settings` replace
//! [`site_page_overlays_fixture`] when their stores land. State changes and action results stay in this struct.

use std::cell::RefCell;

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

thread_local! {
    /// The placeholder provider: the one fixture page, changed in place by the overlay actions.
    static OVERLAYS: RefCell<PageOverlays> = RefCell::new(site_page_overlays_fixture());
}

/// Read or change the placeholder provider.
pub fn with<R>(f: impl FnOnce(&mut PageOverlays) -> R) -> R {
    OVERLAYS.with(|o| f(&mut o.borrow_mut()))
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
