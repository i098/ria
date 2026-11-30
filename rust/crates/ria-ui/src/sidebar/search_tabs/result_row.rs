// Ported from ardia apps/browser/src/components/sidebar/SearchTabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ResultRow` (`SearchTabs.tsx:124-142`) and the section list (`SearchTabs.tsx:100-118`).
//!
//! Changes from Ardia:
//! - Each row is an accessibility option that speaks its title, URL and detail; the list announces its count.
//! - The favicon goes through the favicon part of #222 over its placeholder source.

use std::rc::Rc;

use ria_core::omnibox::omnibox::url_for_display;
use ria_core::url::page_text::display_url;
use rune::{El, LiveRegion, Tx, col};

use super::placeholder::{Row, RowKind};
use super::ranking::{ROW, Section};
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::sidebar::kit::icons::{TabIcon, folder_or_icon, tab_icon};
use crate::sidebar::kit::labels::section_label;
use crate::sidebar::kit::placeholder::{
    FaviconRequest, FixtureFolder, FixtureLook, IconImages, Mode,
};
use crate::ui::primitives::{ListRow, Text, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, use_theme};

/// The height of a title or URL label (`SearchTabs.tsx:131-132`).
const LABEL_HEIGHT: f32 = 19.0;
/// The gap before the URL label (`URL_LABEL_GAP`, `SearchTabs.tsx:23`).
const URL_LABEL_GAP: f32 = space::XS;

/// The favicons of the rows, from the placeholder favicon source of #222.
pub(crate) struct Favicons(pub(crate) Rc<PlaceholderFavicons>);

impl IconImages for Favicons {
    fn favicon(&self, request: FaviconRequest<'_>) -> El {
        favicon(
            &*self.0,
            &FaviconProps {
                url: request.url.to_owned(),
                favicon: request.favicon.map(str::to_owned),
                size: request.size,
                profile_id: request.profile_id.map(str::to_owned),
                direct: request.direct,
                opacity: request.opacity,
                fallback_color: request.fallback_color,
            },
        )
    }
}

/// `displayUrl` of `@ardia/core`.
fn shown_url(url: &str) -> String {
    display_url(url, |url| {
        url_for_display(url).unwrap_or_else(|_| url.to_owned())
    })
}

/// The detail of a row (`SearchTabs.tsx:126`): "Current Tab" for the active tab of this window, the window of a
/// tab elsewhere, or the detail of a closed row.
pub fn detail(row: &Row) -> Option<String> {
    let text = match row.kind {
        RowKind::Tab if row.current && row.location.is_none() => "Current Tab".to_owned(),
        RowKind::Tab => row.location.clone().unwrap_or_default(),
        RowKind::Closed => row.detail.clone(),
    };
    (!text.is_empty()).then_some(text)
}

/// What a screen reader says for a row: its title, URL and detail.
fn spoken(row: &Row) -> String {
    let mut words = vec![row.title.clone()];
    if !row.url.is_empty() {
        words.push(shown_url(&row.url));
    }
    words.extend(detail(row));
    if row.kind == RowKind::Closed {
        words.push("Recently closed".to_owned());
    }
    words.join(", ")
}

/// The icon of a row: the folder of a closed group, else the tab's icon (`SearchTabs.tsx:129`).
fn icon(theme: &Theme, images: &Favicons, row: &Row) -> El {
    match (&row.kind, &row.group) {
        (RowKind::Closed, Some(group)) => folder_or_icon(
            &FixtureFolder,
            theme,
            images,
            &FixtureLook {
                mode: if theme.dark { Mode::Dark } else { Mode::Light },
                ..FixtureLook::default()
            },
            row.icon.as_deref(),
            false,
            group.color,
            false,
        ),
        _ => tab_icon(
            theme,
            images,
            &TabIcon {
                url: row.url.clone(),
                favicon: row.favicon.clone(),
                icon: row.icon.clone(),
                ..TabIcon::default()
            },
        ),
    }
}

/// `ResultRow` (`SearchTabs.tsx:124-142`): a 36-point list row, selected when the arrows or the pointer chose it.
fn result_row<S: 'static>(
    theme: &Theme,
    images: &Favicons,
    row: &Row,
    selected: bool,
    on_hover: impl Fn(&mut S, &mut Tx) + 'static,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let title_size = TypeSize::Title;
    let body = |_| {
        let mut labels = rune::row()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .items_center()
            .child(
                Text::new(&row.title)
                    .size(title_size)
                    .color(theme.text_primary)
                    .build_fading()
                    .grow(3.0)
                    .min_w(0.0)
                    .h(LABEL_HEIGHT),
            );
        if !row.url.is_empty() {
            labels = labels.child(
                Text::new(format!("— {}", shown_url(&row.url)))
                    .size(title_size)
                    .color(theme.text_secondary)
                    .build_fading()
                    .grow(2.0)
                    .min_w(0.0)
                    .h(LABEL_HEIGHT)
                    .ml(URL_LABEL_GAP),
            );
        }
        let mut line = rune::row()
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .gap(space::M)
            .child(icon(theme, images, row))
            .child(labels);
        if let Some(detail) = detail(row) {
            line = line.child(
                Text::new(detail)
                    .size(TypeSize::Small)
                    .tone(|roles| roles.text_tertiary)
                    .build(),
            );
        }
        if row.kind == RowKind::Closed {
            line = line.child(
                symbol(
                    "clock.arrow.circlepath",
                    12.0,
                    WeightName::Regular,
                    theme.text_tertiary,
                )
                .size(16.0, 16.0),
            );
        }
        line
    };
    ListRow::new()
        .height(ROW)
        .selected(selected)
        .build(body)
        .role("option")
        .label(spoken(row))
        .on_hover_change(move |s: &mut S, hovered, tx: &mut Tx| {
            if hovered {
                on_hover(s, tx);
            }
        })
        .on_press_tx(on_press)
}

/// The text of the empty result (`SearchTabs.tsx:101-105`).
pub fn no_match(query: &str) -> String {
    format!("No tabs match “{}”", query.trim())
}

/// The section list (`SearchTabs.tsx:100-118`): the empty text when no row matches, then each section that has
/// rows, with its label and its rows. `hover(i)` and `choose(i)` act on the row at index `i` of all rows.
pub fn section_list<S: 'static>(
    sections: &[Section],
    query: &str,
    selected: usize,
    hover: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
    choose: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
) -> El {
    let theme = use_theme();
    let images = Favicons(PlaceholderFavicons::themed(theme.dark));
    let count: usize = sections.iter().map(|s| s.rows.len()).sum();
    let mut list = col()
        .role("listbox")
        .label(match count {
            1 => "1 tab".to_owned(),
            n => format!("{n} tabs"),
        })
        .live_region(LiveRegion::Polite);
    if count == 0 {
        list = list.child(
            Text::new(no_match(query))
                .tone(|roles| roles.text_tertiary)
                .build()
                .px(space::XL)
                .py(space::XL),
        );
    }
    let mut index = 0;
    for section in sections.iter().filter(|s| !s.rows.is_empty()) {
        let mut group = col().px(space::S).pt(space::S).child(section_label(
            &theme,
            section.title,
            space::ML,
            space::XS,
            space::XS,
            None,
        ));
        for row in &section.rows {
            let i = index;
            index += 1;
            let hover = hover.clone();
            let choose = choose.clone();
            group = group.child(result_row(
                &theme,
                &images,
                row,
                i == selected,
                move |s: &mut S, tx: &mut Tx| hover(s, i, tx),
                move |s: &mut S, tx: &mut Tx| choose(s, i, tx),
            ));
        }
        list = list.child(group);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_detail_follows_the_kind_and_the_window() {
        let current = Row {
            current: true,
            ..Row::default()
        };
        assert_eq!(detail(&current).as_deref(), Some("Current Tab"));
        let elsewhere = Row {
            current: true,
            location: Some("Window 2".into()),
            ..Row::default()
        };
        assert_eq!(detail(&elsewhere).as_deref(), Some("Window 2"));
        assert_eq!(detail(&Row::default()), None);
        let group = Row {
            kind: RowKind::Closed,
            detail: "Group · 3 tabs".into(),
            ..Row::default()
        };
        assert_eq!(detail(&group).as_deref(), Some("Group · 3 tabs"));
        assert_eq!(no_match("  abc "), "No tabs match “abc”");
    }
}
