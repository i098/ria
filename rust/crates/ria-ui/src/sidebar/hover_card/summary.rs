// Ported from ardia apps/browser/src/components/sidebar/TabCardSummary.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The summary of a tab card (`TabCardSummary.tsx:16-47`): the header with the icon and the title, the address
//! line and the sleeping line.

use ria_state::browser::tab_title;
use ria_state::shared::url::same_page;
use rune::{El, col, el, row};

use super::address::tab_card_address;
use super::card::{Favicons, WIDTH};
use super::placeholder::CardTab;
use crate::sidebar::kit::hover::{HOVER_CARD_HEADER, HOVER_CARD_PAD};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::labels::{AwayTitle, away_title_label};
use crate::sidebar::kit::tokens::tab_row;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{TypeSize, WeightName, font};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// `awayFromPin` (`state/pins/organize.ts:37`).
pub fn away_from_pin(tab: &CardTab) -> bool {
    tab.pinned_url
        .as_deref()
        .is_some_and(|pinned| !tab.url.is_empty() && !same_page(&tab.url, pinned))
}

/// `awayTitle` (`state/pins/organize.ts:43`): the pinned name and the page, for a tab away from its pin.
pub fn away_title(tab: &CardTab) -> Option<AwayTitle> {
    away_from_pin(tab).then(|| AwayTitle {
        pinned: tab.custom_title.clone().filter(|t| !t.is_empty()),
        page: tab_title(&tab.url, &tab.title, None),
        renamed: false,
    })
}

/// The title of a tab (`tabTitle`).
pub fn title_of(tab: &CardTab) -> String {
    tab_title(&tab.url, &tab.title, tab.custom_title.as_deref())
}

/// `TabCardSummary` (`TabCardSummary.tsx:16-47`). `full_url` is `showFullUrlInTabHoverMenu`.
pub fn summary(tab: &CardTab, full_url: bool) -> Vec<El> {
    let theme = use_theme();
    let images = Favicons::themed(theme.dark);
    let icon = tab_icon(
        &theme,
        &images,
        &TabIcon {
            tab_id: Some(tab.id.clone()),
            url: tab.url.clone(),
            favicon: tab.favicon.clone(),
            icon: tab.custom_icon.clone(),
            profile_id: Some(tab.profile_id.clone()),
            ..TabIcon::default()
        },
    );
    let icon_width = icon_size();
    let title_width = WIDTH - HOVER_CARD_PAD * 2.0 - icon_width - tab_row::TITLE_GAP;
    let title = match away_title(tab) {
        Some(away) => away_title_label(
            &away,
            theme.text_primary,
            font(TypeSize::Body).size,
            true,
            HOVER_CARD_HEADER,
            title_width,
            tab.sleeping,
        ),
        None => Text::new(title_of(tab))
            .weight(WeightName::Medium)
            .color(theme.text_primary)
            .build_fading()
            .h(HOVER_CARD_HEADER),
    };
    let mut out = vec![
        row()
            .h(HOVER_CARD_HEADER)
            .items_center()
            .gap(tab_row::TITLE_GAP)
            .child(icon)
            .child(title.grow(1.0)),
    ];
    let address = tab_card_address(&tab.url, full_url);
    if !address.is_empty() {
        out.push(
            Text::new(address)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .lines(if full_url { 2 } else { 1 })
                .build()
                .mt(space::XS),
        );
    }
    if tab.sleeping {
        out.push(
            row()
                .items_center()
                .gap(space::XS)
                .mt(space::XS)
                .label("Web content has been discarded")
                .child(el().size(14.0, 14.0).center().child(symbol(
                    "moon.zzz",
                    10.0,
                    WeightName::Regular,
                    theme.text_tertiary,
                )))
                .child(
                    Text::new("This tab needs to reload")
                        .size(TypeSize::Caption)
                        .tone(|r| r.text_tertiary)
                        .build(),
                ),
        );
    }
    vec![col().children(out)]
}

/// The side of the tab icon of the header (`TabIcon.tsx` `ICON`).
fn icon_size() -> f32 {
    TabIcon::default().size()
}
