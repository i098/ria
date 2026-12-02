// Ported from ardia apps/browser/src/components/sidebar/TabSwitcher.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! A card of the tab switcher (`SwitcherCard`, `TabSwitcher.tsx:126-205`): the page picture or the tab icon on its
//! backdrop, the ring, and the label row.
//!
//! Changes from Ardia:
//! - The tab icon stays under the picture: a decoded picture covers it, so the icon shows until the picture
//!   exists and is decoded, with no decoded state.
//! - A click commits on release, as every Rune press does; Ardia commits on press-in.
//! - `onMouseEnter` selects on the first real pointer move (`placeholder::pointer_moved`), not through a poll.

use rune::{El, SurfaceFit, Transition, col, el, row, text};

use super::placeholder::{self, SwitcherImages, SwitcherTab};
use super::preview::preview_backdrop;
use crate::host::Host;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::tokens::{TabSwitcherColors, tab_switcher as t};
use crate::ui::primitives::symbol;
use crate::ui::theme::{Theme, TypeSize, WeightName, font, weight};

/// The height of a page shot (`SHOT`, `TabSwitcher.tsx:16`).
pub const SHOT: f32 = 105.0; // Math.round(168 / 1.6)
/// `SHOT_WIDTH` (`TabSwitcher.tsx:17`).
pub const SHOT_WIDTH: f32 = t::CARD - 2.0 * t::CARD_INSET;
/// `ROW_HEIGHT` (`TabSwitcher.tsx:18`): the height of a card, and so of the row.
pub const ROW_HEIGHT: f32 = SHOT + t::LABEL + 2.0 * t::CARD_INSET;

/// What one card draws.
pub struct Card<'a> {
    pub tab: &'a SwitcherTab,
    pub index: usize,
    pub focused: bool,
    /// The tab is the active tab of the window.
    pub current: bool,
}

/// `SwitcherCard`.
pub fn view<S: Host>(card: Card<'_>, theme: &Theme, colors: &TabSwitcherColors) -> El {
    let Card {
        tab,
        index,
        focused,
        current,
    } = card;
    let title = tab.display_title();
    let label = row()
        .h(t::LABEL)
        .items_center()
        .gap(t::LABEL_GAP)
        .px(t::LABEL_INSET)
        .child(label_icon(tab, theme, colors))
        .child(
            text(title.clone())
                .font({
                    let mut style = font(TypeSize::Small);
                    style.size = t::title_size();
                    style.weight = weight(WeightName::Semibold);
                    style
                })
                .color(colors.title)
                .truncate()
                .grow(1.0),
        );
    let mut card = col()
        .key(format!("switcher-card-{}", tab.id))
        .w(t::CARD)
        .h(ROW_HEIGHT)
        .padding(t::CARD_INSET)
        .radius(t::card_radius())
        .transition(Transition::none())
        .child(preview(tab, focused, theme, colors))
        .child(label)
        .role("button")
        .label(title)
        .focus_selected(focused)
        .on_press_tx(move |state: &mut S, tx| {
            // A hidden panel takes no press (`pointerEvents="none"`, `TabSwitcher.tsx:42`).
            if placeholder::with_model(|m| {
                m.switcher.as_ref().is_some_and(|s| s.visible(tx.clock()))
            }) {
                placeholder::commit(state, Some(index), tx);
            }
        })
        .on_hover_change(move |_: &mut S, inside, _| placeholder::hover_row(index, inside))
        .on_pointer_move_local(move |_: &mut S, _, tx| placeholder::pointer_moved(index, tx));
    if focused {
        card = card.fill(colors.focus_fill);
    }
    if current {
        card = card.description("Current tab");
    }
    card
}

/// The preview: the backdrop and the tab icon, the picture over them, and the ring (`TabSwitcher.tsx:159-190`).
fn preview(tab: &SwitcherTab, focused: bool, theme: &Theme, colors: &TabSwitcherColors) -> El {
    let radius = t::preview_radius();
    let backdrop = preview_backdrop(
        tab.theme_color.as_deref().filter(|_| !tab.url.is_empty()),
        colors,
    );
    let icon = TabIcon {
        size: Some(t::ICON[0]),
        color: Some(backdrop.icon),
        ..icon_of(tab)
    };
    let mut shot = el()
        .size(SHOT_WIDTH, SHOT)
        .radius(radius)
        .clip_rounded(radius)
        .fill(backdrop.fill)
        .center()
        .child(tab_icon(theme, &SwitcherImages(theme.dark), &icon));
    if let Some(picture) = &tab.picture {
        shot = shot.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(radius)
                .pixels_fit(picture, SurfaceFit::Fill)
                .inert(),
        );
    }
    let (width, ring) = if focused {
        (t::RING[0], theme.accent)
    } else {
        (t::RING[1], colors.rest_ring)
    };
    shot.child(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(radius)
            .border(width, ring)
            .inert(),
    )
}

/// The icon of the label row: the tab icon, or a globe for a blank tab with no custom icon
/// (`TabSwitcher.tsx:192-196`).
fn label_icon(tab: &SwitcherTab, theme: &Theme, colors: &TabSwitcherColors) -> El {
    if !tab.url.is_empty() || tab.custom_icon.is_some() {
        let icon = TabIcon {
            size: Some(t::ICON[1]),
            color: Some(colors.on_panel),
            ..icon_of(tab)
        };
        tab_icon(theme, &SwitcherImages(theme.dark), &icon)
    } else {
        el().size(t::ICON[1], t::ICON[1]).center().child(symbol(
            "globe",
            t::ICON[2],
            WeightName::Regular,
            colors.on_panel,
        ))
    }
}

fn icon_of(tab: &SwitcherTab) -> TabIcon {
    TabIcon {
        tab_id: Some(tab.id.clone()),
        url: tab.url.clone(),
        favicon: tab.favicon.clone(),
        icon: tab.custom_icon.clone(),
        profile_id: tab.profile_id.clone(),
        ..TabIcon::default()
    }
}
