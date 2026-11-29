// Ported from ardia apps/browser/src/components/tabstrip/SplitChip.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `SplitChip` and `SplitPart` (`SplitChip.tsx`): the chip of a split view in the strip, one part per pane.
//!
//! - The chip draws its parts at its width, each at its own pane width, or evenly when the widths are equal or
//!   do not add up to the chip (`:39-44`).
//! - When a pane of the split is the shown tab, the chip takes the surface theme and draws the selected plate,
//!   and the focused pane's title takes the selected ink (`:31-38`, `:45-70`, `:111`).
//! - The first part leads with the `rectangle.split.2x1` glyph at 11 points; the others with a 16 point divider
//!   (`:99-114`).
//! - A press on a pane shows that pane; a press on the divider between two panes shows the split ([`pane_at`]).
//!
//! Changes from Ardia:
//! - `useWebsiteBand` (the band and ink of a site with a theme colour) reads the page theme, which the placeholder
//!   group store does not carry; the chip draws the plain selected plate.
//! - The press and the drag of the chip are the member gesture of [`super::member`], which reads [`pane_at`].

use rune::{El, el, row};

use super::state::{GroupStore, GroupTab};
use crate::sidebar::hover_card::card::Favicons;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::tabstrip::surface::tokens::{
    CHIP_HAIRLINE, CHIP_LABEL_GAP, CHIP_PAD, ITEM_HEIGHT, ITEM_TOP, TOP_STRIP_HEIGHT, tab_radius,
};
use crate::ui::primitives::{Divider, Text, symbol};
use crate::ui::theme::theme::surface_theme;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, TypeSize, WeightName, use_theme};

const SPLIT_DIVIDER_LENGTH: f32 = 16.0;

/// The widths of the parts: the given pane widths, or `None` for even parts (`SplitChip.tsx:40-42`).
pub fn part_widths(width: f32, panes: &[f32], count: usize) -> Option<Vec<f32>> {
    let shown = &panes[..panes.len().min(count)];
    let first = *shown.first()?;
    let even = shown.len() < count
        || shown.iter().all(|w| (w - first).abs() < 0.5)
        || (shown.iter().sum::<f32>() - width).abs() > 1.0;
    (!even).then(|| shown.to_vec())
}

/// The pane under `x` (in chip points), or `None` on the divider area between two panes.
pub fn pane_at(x: f32, width: f32, panes: &[f32], count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let widths =
        part_widths(width, panes, count).unwrap_or_else(|| vec![width / count as f32; count]);
    let mut right = 0.0;
    for (i, w) in widths.iter().enumerate() {
        let left = right;
        right += w;
        let near = |edge: f32| i > 0 && (x - edge).abs() <= space::S;
        if near(left) {
            return None;
        }
        if x < right || i == count - 1 {
            return Some(i);
        }
    }
    None
}

/// The chip of the split member `id`, `width` points wide.
pub fn split_chip(store: &impl GroupStore, id: &str, width: f32) -> El {
    let on_tint = use_theme();
    let tab_ids = store.split_tab_ids(id);
    let focused = store.active_tab();
    let active = tab_ids.contains(&focused);
    let theme = if active {
        surface_theme(&on_tint)
    } else {
        on_tint
    };
    let widths = part_widths(width, &store.pane_widths(id), tab_ids.len());
    let last = tab_ids.len().saturating_sub(1);
    let parts = tab_ids.iter().enumerate().filter_map(|(i, tab)| {
        let tab = store.tab(tab)?;
        let part = split_part(&theme, &tab, i == 0, i == last, tab.id == focused);
        Some(match &widths {
            Some(w) => part.w(w[i]),
            None => part.grow(1.0).shrink(),
        })
    });
    let mut plate = row()
        .absolute(0.0, ITEM_TOP)
        .w(width)
        .h(ITEM_HEIGHT)
        .items_center()
        .radius(tab_radius())
        .clip_rounded(tab_radius());
    if active {
        plate = plate
            .fill(theme.tab_selected)
            .border(CHIP_HAIRLINE, theme.tab_selected_border[0]);
    } else {
        plate = plate.hover(theme.tab_hover);
    }
    el().w(width)
        .h(TOP_STRIP_HEIGHT)
        .no_window_drag()
        .child(plate.children(parts))
}

/// `SplitPart` (`SplitChip.tsx:75-109`).
fn split_part(theme: &Theme, tab: &GroupTab, first: bool, last: bool, focused: bool) -> El {
    let lead = if first {
        el().size(14.0, 16.0).mr(space::XS).center().child(symbol(
            "rectangle.split.2x1",
            11.0,
            WeightName::Regular,
            theme.text_secondary,
        ))
    } else {
        el().mx(space::S).child(
            Divider::new()
                .vertical()
                .length(SPLIT_DIVIDER_LENGTH)
                .color(theme.text_tertiary)
                .build(),
        )
    };
    let ink = if focused {
        theme.tab_selected_text
    } else {
        theme.text_tab
    };
    row()
        .h(ITEM_HEIGHT)
        .items_center()
        .pl(if first { CHIP_PAD[0] } else { 0.0 })
        .pr(if last { CHIP_PAD[1] } else { 0.0 })
        .child(lead)
        .child(tab_icon(
            theme,
            &Favicons::themed(theme.dark),
            &TabIcon {
                tab_id: Some(tab.id.clone()),
                url: tab.url.clone(),
                compact: true,
                ..TabIcon::default()
            },
        ))
        .child(
            el().grow(1.0).shrink().h(16.0).ml(CHIP_LABEL_GAP).child(
                Text::new(tab.title.clone())
                    .size(TypeSize::Small)
                    .color(ink)
                    .lines(1)
                    .build_fading(),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_or_mismatched_panes_draw_even_parts() {
        assert_eq!(part_widths(200.0, &[100.0, 100.0], 2), None);
        assert_eq!(part_widths(200.0, &[50.0, 60.0], 2), None);
        assert_eq!(
            part_widths(210.0, &[120.0, 90.0], 2),
            Some(vec![120.0, 90.0])
        );
    }

    #[test]
    fn a_press_picks_its_pane_and_the_divider_picks_none() {
        assert_eq!(pane_at(10.0, 210.0, &[120.0, 90.0], 2), Some(0));
        assert_eq!(pane_at(150.0, 210.0, &[120.0, 90.0], 2), Some(1));
        assert_eq!(pane_at(121.0, 210.0, &[120.0, 90.0], 2), None);
        assert_eq!(pane_at(250.0, 200.0, &[], 2), Some(1));
    }
}
