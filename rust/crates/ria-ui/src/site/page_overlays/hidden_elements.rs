// Ported from ardia apps/browser/src/components/site/HiddenElements.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hidden-elements panel: the rules that hide elements on the current site.

use ria_core::url::idn::display_host;
use rune::{El, ScrollSpec, col};

use super::fixture::{self, HiddenElement, PageOverlays};
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::ui::controls::Pill;
use crate::ui::floating::popover::panel;
use crate::ui::floating::{MenuRow, PanelHeader, Popover, PopoverWidth, menu_separator};
use crate::ui::theme::{Theme, use_theme};

/// `HIDDEN_ELEMENTS_WIDTH`: `POPOVER_WIDTH.l`.
pub const WIDTH: PopoverWidth = PopoverWidth::L;
/// The cap of the list height (`LIST_HEIGHT`).
pub const LIST_HEIGHT: f32 = 300.0;

/// `close` (`HiddenElements.tsx:29`): `setPopover(tabId, null)`.
pub fn close() {
    fixture::with(|o| o.panel_open = false);
}

/// `HiddenElementsPanel` (`HiddenElements.tsx:16-66`): the glass popover placed `top` points down and `right`
/// points in from the page's right edge. A press outside it or Escape dismisses it, as `dismissPopoverByPress`.
pub fn panel<S: 'static>(o: &PageOverlays, top: f32, right: f32, dark: bool) -> El {
    let count = o.elements.len();
    let (title, subtitle) = heading(&o.host, Some(count));
    let mut props = FaviconProps::new(o.url.clone());
    props.size = panel::ICON_SLOT;
    let icon = favicon(&*PlaceholderFavicons::themed(dark), &props);
    let elements = o.elements.clone();
    Popover::<S>::new(WIDTH, top)
        .right(right)
        .fit_height(true)
        .glass(true)
        .on_dismiss(|_: &mut S, _| close())
        .build("hidden-elements", move || {
            let theme = use_theme();
            let mut body = col()
                // The kit's fit-height scroll column does not stretch its child, so `w_full` alone shrinks to content.
                .w(WIDTH.points())
                .pt(panel::INSET)
                .pb(panel::ROW_INSET)
                .child(PanelHeader::new(icon, title).subtitle(subtitle).build());
            if count > 0 {
                let rows = elements.iter().map(|e| {
                    MenuRow::new(title_of(&e.selector))
                        .icon("eye.slash")
                        .tooltip(tooltip(e))
                        .accessory(show_button::<S>(&theme, e.filter.clone()))
                        .build()
                });
                body = body.child(
                    col()
                        .w_full()
                        .max_h(LIST_HEIGHT)
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .children(rows),
                );
            }
            body = body.child(menu_separator()).child(
                MenuRow::new(hide_title(count))
                    .icon("eye.slash")
                    .on_press(|_: &mut S| hide_another(close))
                    .build(),
            );
            if offers_show_all(count) {
                body = body.child(
                    MenuRow::new("Show All Again")
                        .icon("eye")
                        .on_press(|_: &mut S| show_all())
                        .build(),
                );
            }
            body
        })
}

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
pub fn title_of(selector: &str) -> String {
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
        assert_eq!(title_of("body > div.cookie-banner"), "div.cookie-banner");
        assert_eq!(title_of("main > section aside:nth-of-type(2)"), "aside #2");
        assert_eq!(title_of("#newsletter\\-popup"), "#newsletter-popup");
        assert_eq!(title_of("a>b"), "b");
    }
}
