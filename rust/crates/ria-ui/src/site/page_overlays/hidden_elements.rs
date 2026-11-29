// Ported from ardia apps/browser/src/components/site/HiddenElements.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hidden-elements panel: the rules that hide elements on the current site.
//!
//! Not built yet: the glass `Popover` anchored to the page, `PanelHeader`, `MenuRow` and `MenuSeparator`, and the
//! shared popover dismiss (A-008, A-021). They are kit-floating parts (#226), not on main.

use ria_core::url::idn::display_host;
use rune::El;

use super::fixture::{self, HiddenElement};
use crate::ui::controls::Pill;
use crate::ui::theme::Theme;

/// The cap of the list height (`LIST_HEIGHT`).
pub const LIST_HEIGHT: f32 = 300.0;

/// The row tooltip (`HiddenElements.tsx:54`).
pub fn tooltip(e: &HiddenElement) -> String {
    if e.session {
        format!("{} (this private session only)", e.selector)
    } else {
        e.selector.clone()
    }
}

/// The Show button of one row (`HiddenElements.tsx:55`): `Button variant="pill"`, prompt tone by default.
pub fn show_button<S: 'static>(theme: &Theme, filter: String) -> El {
    Pill::prompt("Show").build(theme, move |_: &mut S| {
        fixture::with(|o| o.restore(std::slice::from_ref(&filter)))
    })
}

/// Show All Again restores every listed element; Ardia offers it only for two or more (`HiddenElements.tsx:62`).
pub fn show_all() {
    fixture::with(|o| {
        let all: Vec<String> = o.elements.iter().map(|e| e.filter.clone()).collect();
        o.restore(&all);
    })
}

/// Whether Show All Again shows.
pub fn offers_show_all(count: usize) -> bool {
    count > 1
}

/// The title of the hide row (`HiddenElements.tsx:61`).
pub fn hide_title(count: usize) -> &'static str {
    if count > 0 {
        "Hide Another Element…"
    } else {
        "Hide an Element…"
    }
}

/// `hideAnother` (`HiddenElements.tsx:33-36`): close the panel first, then start selection mode.
pub fn hide_another(close: impl FnOnce()) {
    close();
    fixture::with(|o| o.start_hiding());
}

/// The row title of a selector (`hiddenElementTitle`, `hiddenElements.ts:74-77`): its last compound, with
/// `:nth-of-type(n)` as ` #n` and escapes removed.
pub fn title(selector: &str) -> String {
    let last = selector
        .split(['>', ' '])
        .rfind(|s| !s.trim().is_empty())
        .unwrap_or(selector)
        .trim();
    let shown = match last.find(":nth-of-type(") {
        Some(at) => {
            let rest = &last[at + ":nth-of-type(".len()..];
            match rest.find(')') {
                Some(end) if end > 0 && rest[..end].bytes().all(|b| b.is_ascii_digit()) => {
                    format!("{} #{}{}", &last[..at], &rest[..end], &rest[end + 1..])
                }
                _ => last.to_owned(),
            }
        }
        None => last.to_owned(),
    }
    .replace('\\', "");
    if shown.is_empty() {
        selector.to_owned()
    } else {
        shown
    }
}

/// The panel heading and subtitle (`HiddenElements.tsx:44-45`); `count` is `None` while the list loads.
pub fn heading(host: &str, count: Option<usize>) -> (String, String) {
    let title = if host.is_empty() {
        "Hidden Elements".to_owned()
    } else {
        format!("Hidden on {}", display_host(host))
    };
    let subtitle = match count {
        None => "…".to_owned(),
        Some(0) => "Nothing hidden on this site".to_owned(),
        Some(1) => "1 element hidden on every visit".to_owned(),
        Some(n) => format!("{n} elements hidden on every visit"),
    };
    (title, subtitle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_one_then_all_and_searches() {
        let filters = || {
            fixture::with(|o| {
                o.elements
                    .iter()
                    .map(|e| e.filter.clone())
                    .collect::<Vec<_>>()
            })
        };
        let first = filters()[0].clone();
        fixture::with(|o| o.restore(std::slice::from_ref(&first)));
        assert_eq!(filters().len(), 2);
        assert!(offers_show_all(2) && !offers_show_all(1));
        show_all();
        assert!(filters().is_empty());
        assert_eq!(fixture::with(|o| o.changes), 2);
        assert_eq!(heading("", Some(0)).1, "Nothing hidden on this site");
        crate::site::page_overlays::selection::search(
            "  a \n b ",
            fixture::ClickModifiers::default(),
        );
        assert_eq!(
            fixture::with(|o| (o.selection.is_none(), o.searched.clone().unwrap().0)),
            (true, "a b".to_owned())
        );
    }

    #[test]
    fn titles() {
        assert_eq!(title("body > div.cookie-banner"), "div.cookie-banner");
        assert_eq!(title("main > section aside:nth-of-type(2)"), "aside #2");
        assert_eq!(title("#newsletter\\-popup"), "#newsletter-popup");
        assert_eq!(title("a>b"), "b");
    }
}
