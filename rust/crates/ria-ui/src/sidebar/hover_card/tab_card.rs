// Ported from ardia apps/browser/src/components/sidebar/HoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab card, the folder peek and its rows (`TabCard`, `FolderPeek`, `PeekRow`, `HoverCard.tsx:82-183`), and
//! the caption action tile (`ActionTile`, `Tile`, `apps/browser/src/components/site/SiteControlsParts.tsx:92-125`).
//!
//! Changes from Ardia:
//! - The site surface module is not in Ria yet, so the caption tile is drawn here, with the tile colours of
//!   `site/tokens.ts` and without its glass look.
//! - PiP gets no press point: the placeholder store toggles it.
//! - The label keeps 4 points from the tile edges; Ardia truncates it at the edge.

use ria_state::browser::plural;
use rune::{Color, El, Tx, col, el, row};

use super::card::{Favicons, WIDTH, act, card};
use super::placeholder::{CardActions, CardFacts, CardFixture, CardTab, FolderPeek, WINDOW};
use super::summary::{away_from_pin, summary, title_of};
use crate::host::Host;
use crate::sidebar::hover_card::address::shown_url;
use crate::sidebar::kit::hover::{HOVER_CARD_PAD, HoverCardBox};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::labels::section_label;
use crate::sidebar::kit::row::{sidebar_list_row, sidebar_row_label};
use crate::ui::controls::button::press_scale;
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, radius};
use crate::ui::theme::tokens::{hairline, space};
use crate::ui::theme::{Theme, use_theme};

/// `SITE_PANEL.captionHeight` (`SiteControlsParts.tsx:12`).
pub const CAPTION_HEIGHT: f32 = 44.0;
/// `PEEK_ROWS` (`HoverCard.tsx:140`).
pub const PEEK_ROWS: usize = 8;
/// The height of a peek row (`HoverCard.tsx:176`).
pub const PEEK_ROW: f32 = 28.0;
/// The width of the card's content: the card less its padding. A row is content wide unless it says so.
/// Rune stretches an element across a column only vertically, so every row here states this width.
const CONTENT_WIDTH: f32 = WIDTH - HOVER_CARD_PAD * 2.0;

/// The colours of a tile (`site/tokens.ts:5-8`, `:17-20`).
fn tile_colors(dark: bool) -> [Color; 3] {
    let ink = if dark { 1.0 } else { 0.0 };
    let alphas = if dark {
        [0.11, 0.16, 0.08]
    } else {
        [0.0825, 0.12, 0.06]
    };
    alphas.map(|a| Color {
        r: ink,
        g: ink,
        b: ink,
        a,
    })
}

/// The rest fill of a tile (`site/tokens.ts:5`, `:17`).
fn tile_rest(dark: bool) -> Color {
    let ink = if dark { 1.0 } else { 0.0 };
    Color {
        r: ink,
        g: ink,
        b: ink,
        a: if dark { 0.07 } else { 0.0525 },
    }
}

/// `ActionTile caption` (`SiteControlsParts.tsx:92-125`): a tile 44 high with a 13-point glyph over a tiny
/// label, the accent glyph when `active`, the control press dip, and a spoken button with the label.
pub fn caption_tile<S: Host>(
    theme: &Theme,
    icon: &str,
    label: &str,
    active: Option<bool>,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let [hover, pressed, stroke] = tile_colors(theme.dark);
    let glyph = el().size(18.0, 16.0).center().child(symbol(
        icon,
        13.0,
        WeightName::Regular,
        if active == Some(true) {
            theme.accent
        } else {
            theme.icon
        },
    ));
    let mut tile = col()
        .h(CAPTION_HEIGHT)
        .grow(1.0)
        .shrink()
        .px(space::XS)
        .radius(radius(RadiusName::Tile))
        .fill(tile_rest(theme.dark))
        .hover(hover)
        .press(pressed)
        .border(hairline::RING, stroke)
        .center()
        .gap(space::XS)
        .child(glyph)
        .child(
            Text::new(label)
                .size(TypeSize::Tiny)
                .tone(|r| r.text_secondary)
                .lines(1)
                .build(),
        )
        .role("button")
        .label(label);
    if let Some(on) = active {
        tile = tile.checked(on);
    }
    press_scale(tile, true, button_motion::CONTROL_PRESS_SCALE).on_press_tx(on_press)
}

/// `TabCard` (`HoverCard.tsx:82-135`). Nothing shows when the tab is gone.
pub fn tab_card<S: Host>(f: &CardFixture, id: &str, at: HoverCardBox) -> Option<El> {
    let tab = f.tab(id)?;
    let away = away_from_pin(&tab);
    let mut children = summary(&tab, f.full_url_in_card());
    if away && let Some(pinned) = &tab.pinned_url {
        children.push(
            Text::new(format!("Pinned: {}", shown_url(pinned)))
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .lines(1)
                .build()
                .mt(space::XXS),
        );
    }
    children.push(actions::<S>(f, id, &tab, away));
    Some(card::<S>(at, children))
}

/// The caption tiles of the card (`HoverCard.tsx:82-135`), each one for an action that applies to the tab.
fn actions<S: Host>(f: &CardFixture, id: &str, tab: &CardTab, away: bool) -> El {
    let theme = use_theme();
    let tiles = [
        Some(pin_tile::<S>(&theme, tab)),
        bookmark_tile::<S>(&theme, f, tab),
        split_tile::<S>(&theme, f, id, tab),
        pip_tile::<S>(&theme, f, id, tab),
        away.then(|| reset_tile::<S>(&theme, tab)),
    ];
    row()
        .gap(space::XS)
        .mt(space::M)
        .w(CONTENT_WIDTH)
        .children(tiles.into_iter().flatten())
}

/// A press of a tile: it notes the press on the fixture, dismisses the card when `reset` is set, then runs
/// `run` on the tab.
fn press<S: Host, F: Fn(&mut CardFixture, &str) + 'static>(
    tab_id: &str,
    run: F,
    reset: Option<bool>,
) -> impl Fn(&mut S, &mut Tx) + 'static {
    let tab_id = tab_id.to_owned();
    move |s: &mut S, tx: &mut Tx| {
        act(s, tx, |st| {
            st.fixture.note_card_press(reset.unwrap_or(false));
            if reset.is_some() {
                st.store.dismiss_hover();
            }
            run(&mut st.fixture, &tab_id);
        })
    }
}

/// The pin tile: pin the tab, or unpin a pinned tab.
fn pin_tile<S: Host>(theme: &Theme, tab: &CardTab) -> El {
    caption_tile(
        theme,
        if tab.pinned { "pin.slash" } else { "pin" },
        if tab.pinned { "Unpin" } else { "Pin" },
        None,
        press::<S, _>(&tab.id, |f, id| f.toggle_pin(id), None),
    )
}

/// The bookmark tile, when the tab has a page and the sidebar shows bookmarks.
fn bookmark_tile<S: Host>(theme: &Theme, f: &CardFixture, tab: &CardTab) -> Option<El> {
    (!tab.url.is_empty() && f.bookmarks_shown()).then(|| {
        let bookmarked = f.bookmarked(&tab.url);
        caption_tile(
            theme,
            if bookmarked {
                "bookmark.fill"
            } else {
                "bookmark"
            },
            "Bookmark",
            Some(bookmarked),
            press::<S, _>(&tab.id, |f, id| f.toggle_bookmark(WINDOW, id), None),
        )
    })
}

/// The split tile, for a tab that is not shown and not pinned, when a split can open.
fn split_tile<S: Host>(theme: &Theme, f: &CardFixture, id: &str, tab: &CardTab) -> Option<El> {
    (!f.active(WINDOW, id) && !tab.pinned && f.split_available()).then(|| {
        caption_tile(
            theme,
            "rectangle.split.2x1",
            "Split",
            None,
            press::<S, _>(&tab.id, |f, id| f.open_in_split(id), Some(false)),
        )
    })
}

/// The picture in picture tile, for a tab with a video.
fn pip_tile<S: Host>(theme: &Theme, f: &CardFixture, id: &str, tab: &CardTab) -> Option<El> {
    f.video(id).then(|| {
        let pip = f.pip(id);
        caption_tile(
            theme,
            if pip { "pip.exit" } else { "pip.enter" },
            if pip { "Exit PiP" } else { "PiP" },
            None,
            press::<S, _>(&tab.id, |f, id| f.toggle_pip(id), None),
        )
    })
}

/// The reset tile, for a tab that is away from its pin.
fn reset_tile<S: Host>(theme: &Theme, tab: &CardTab) -> El {
    caption_tile(
        theme,
        "arrow.uturn.backward",
        "Reset",
        None,
        press::<S, _>(&tab.id, |f, id| f.return_to_pinned_url(id), Some(true)),
    )
}

/// `FolderPeek` (`HoverCard.tsx:142-161`). Nothing shows while the folder panel is open for the folder, or when
/// the folder has no members.
pub fn folder_peek<S: Host>(f: &CardFixture, id: &str, at: HoverCardBox) -> Option<El> {
    let theme = use_theme();
    let members = f.members(WINDOW, id);
    if f.panel_open(WINDOW, id) || members.is_empty() {
        return None;
    }
    let title = format!("{} · {}", f.label(WINDOW, id), plural(members.len(), "tab"));
    let mut children = vec![section_label(
        &theme,
        &title,
        space::XS,
        0.0,
        space::XS,
        None,
    )];
    children.extend(
        members
            .iter()
            .take(PEEK_ROWS)
            .filter_map(|member| peek_row::<S>(f, &theme, member)),
    );
    if members.len() > PEEK_ROWS {
        children.push(
            Text::new(format!("and {} more", members.len() - PEEK_ROWS))
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .build()
                .mt(space::XS)
                .ml(space::XS),
        );
    }
    Some(card::<S>(at, children))
}

/// `PeekRow` (`HoverCard.tsx:163-183`): a row 28 high with the compact icon and the title, a hover fill, and a
/// press that opens the tab and dismisses the card.
fn peek_row<S: Host>(f: &CardFixture, theme: &Theme, id: &str) -> Option<El> {
    let tab = f.tab(id)?;
    let images = Favicons::themed(theme.dark);
    let icon = tab_icon(
        theme,
        &images,
        &TabIcon {
            url: tab.url.clone(),
            favicon: tab.favicon.clone(),
            icon: tab.custom_icon.clone(),
            profile_id: Some(tab.profile_id.clone()),
            compact: true,
            ..TabIcon::default()
        },
    );
    let label = sidebar_row_label(
        &title_of(&tab),
        theme.text_tab,
        WeightName::Regular,
        true,
        false,
    );
    let tab_id = tab.id.clone();
    Some(
        sidebar_list_row(PEEK_ROW, None, space::XS, [icon, label])
            .w(CONTENT_WIDTH)
            .hover(theme.row_hover)
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                act(s, tx, |st| {
                    st.store.dismiss_hover();
                    st.fixture.click_tab(WINDOW, &tab_id);
                })
            }),
    )
}
