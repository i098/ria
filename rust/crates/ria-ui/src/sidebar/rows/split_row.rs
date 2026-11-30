// Ported from ardia apps/browser/src/components/sidebar/TabRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The split row (`SplitRowItem` and `SplitPane`, `TabRow.tsx:278-382`): one row that shows each tab of a split
//! as a pane, with the drop half or the preview of a drag that would add a pane.
//!
//! Changes from Ardia:
//! - The row takes its hover from a kit hover cell, as a pane does. Ardia gives the row `useRowHover(windowId,
//!   null)`; here the cell has the target `split:<first pane>`, so the row and its first pane have two cells.
//! - The fill of a pane is the hover and press track of Rune on its press area, as `controls::button::hover_fill`
//!   draws it. An active pane shows the pressed fill only, with no hover fill.
//! - A Rust view has no component state. The measured width of each pane is in a per-thread map, keyed by its
//!   tab.
//! - `hitSlop` has no equivalent in Rune (see `kit::press`), so the press area of a pane ends at the pane.
//! - `useDragItem` and `useShift` are not here: the row takes its drag side from `RowUi::split_side`, and Ria
//!   has no `EntryMotion` yet.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::sidebar::{Target, TargetKind};
use rune::{Color, El, Tx, el, row};

use super::placeholder::tab_target;
use super::row_parts::{row_close_button, split_drop_half};
use super::split_preview::{preview_fade, split_preview, use_split_preview};
use super::surfaces::profile_surfaces;
use super::tab_row_view::press_actions;
use super::{ACTIVE, ICON_MARKS, RowCx, SLEEPING, STRUCK, store};
use crate::host::Host;
use crate::sidebar::kit::geometry::{SPLIT_PANE, split_pane_shape};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::press::{HeldPress, TabPressArea, tab_press_area};
use crate::sidebar::kit::row::{
    RowSurface, fade_label, row_surface_frame, row_surface_layer, sidebar_style, struck,
};
use crate::sidebar::kit::tokens::{SLEEPING_TITLE_OPACITY, row_glyph};
use crate::ui::controls::button::hover_fill;
use crate::ui::motion::{Align, Reserve, SlotState, Width, slot};
use crate::ui::theme::TypeSize;
use crate::ui::theme::look::sidebar_line_height;
use crate::ui::theme::tokens::space;

// shortcut: one entry per pane that was shown, never removed; a store that removes tabs prunes it.
thread_local! {
    static PANE_WIDTHS: RefCell<HashMap<String, f32>> = RefCell::default();
}

/// The measured width of a pane; infinite before its first layout (`useState(Infinity)`, `TabRow.tsx:343`).
fn pane_width(tab_id: &str) -> f32 {
    PANE_WIDTHS.with(|w| w.borrow().get(tab_id).copied().unwrap_or(f32::INFINITY))
}

/// `iconGivesWay` (`TabRow.tsx:349`): a pane that shows its close button drops its icon when it is too narrow
/// for the icon, the title gap and the close button.
pub fn icon_gives_way(close_shown: bool, width: f32) -> bool {
    let shape = split_pane_shape();
    close_shown
        && width
            < space::S
                + row_glyph::box_size()
                + space::XS
                + shape.close_box
                + SPLIT_PANE.close_inset * 2.0
}

/// The hover cell of the row itself (`useRowHover(windowId, null)`, `TabRow.tsx:301`).
fn row_target(tab_id: &str) -> Target {
    Target {
        kind: TargetKind::Tab,
        id: format!("split:{tab_id}"),
    }
}

/// `SplitRowItem` (`TabRow.tsx:278-322`), keyed `split-row-{id}`: nothing for a split of less than two panes.
pub fn split_row<S: Host>(cx: &RowCx, tab_id: &str) -> El {
    let key = format!("split-row-{tab_id}");
    let panes = cx
        .source
        .row(tab_id)
        .map(|d| d.pane_ids)
        .unwrap_or_default();
    if panes.len() < 2 {
        return el().key(key);
    }
    let side = cx.ui.split_side(tab_id);
    let preview = use_split_preview(tab_id, side, panes.len());
    let active = panes.iter().any(|id| cx.flags.flags(id) & ACTIVE != 0);
    let cell = cx.ui.hover_cell(cx.window_id, &row_target(tab_id));
    let fill = if active {
        cx.theme.tab_selected
    } else if cell.hovered() {
        cx.theme.tab_hover
    } else {
        Color::TRANSPARENT
    };
    let surface = RowSurface {
        fill,
        selected: active,
        border: if active { 1.0 } else { 0.0 },
        ..RowSurface::default()
    };
    let glow = cx.look.selected_glow(&cx.theme);
    let slots = panes.iter().enumerate().map(|(i, id)| {
        let slot = row().grow(1.0).min_w(0.0).items_center().key(id.clone());
        let slot = if i > 0 { slot.ml(SPLIT_PANE.gap) } else { slot };
        slot.children(split_pane::<S>(cx, id, active))
    });
    let content = row().grow(1.0).min_w(0.0).items_center().children(slots);
    let frame = row_surface_frame(SPLIT_PANE.inset, SPLIT_PANE.inset)
        .w_full()
        .child(
            row_surface_layer("row-surface", &cx.theme, &glow, &surface).pin(
                Some(0.0),
                Some(0.0),
                Some(0.0),
                Some(0.0),
            ),
        )
        .child(preview_fade(&preview, content));
    let overlay = split_preview::<S>(cx, tab_id, &preview, &panes, active)
        .or_else(|| split_drop_half(side, cx.tokens.split_drop_fill));
    el().key(key)
        .w_full()
        .on_hover_change(move |_: &mut S, inside, tx: &mut Tx| {
            cell.set(inside);
            tx.instant();
        })
        .child(frame)
        .children(overlay)
}

/// `SplitPane` (`TabRow.tsx:333-382`): the icon and the small title of one tab of the split, its pane tone, and
/// its close button on hover. Nothing when the tab record is missing.
fn split_pane<S: Host>(cx: &RowCx, tab_id: &str, row_active: bool) -> Option<El> {
    let tab = cx.source.row(tab_id)?;
    let flags = cx.flags.flags(tab_id);
    let active = flags & ACTIVE != 0;
    let is_struck = flags & STRUCK != 0;
    let cell = cx.ui.hover_cell(cx.window_id, &tab_target(tab_id));
    let hovered = cell.hovered();
    let close = tab.close_control.clone().filter(|_| hovered);
    let shape = split_pane_shape();
    let surfaces = profile_surfaces(&cx.theme);
    let tones = if row_active {
        surfaces.active_panes
    } else {
        surfaces.idle_panes
    };
    let title = tab
        .custom_title
        .clone()
        .unwrap_or_else(|| tab.title.clone());

    let icon = (!icon_gives_way(close.is_some(), pane_width(tab_id))).then(|| {
        tab_icon(
            &cx.theme,
            cx.images,
            &TabIcon {
                tab_id: Some(tab_id.to_owned()),
                url: tab.url.clone(),
                favicon: tab.favicon.clone(),
                icon: tab.custom_icon.clone(),
                compact: true,
                profile_id: Some(tab.profile_id.clone()),
                marks: flags & ICON_MARKS,
                sleeping: flags & SLEEPING != 0,
                in_sidebar: true,
                ..TabIcon::default()
            },
        )
    });
    let ink = if active {
        cx.theme.row_selected_text
    } else {
        cx.theme.text_tab
    };
    let mut label = fade_label(&title, sidebar_style(TypeSize::Small, None), ink);
    if is_struck {
        label = struck(label, &title).opacity(SLEEPING_TITLE_OPACITY);
    }
    let label = label
        .grow(1.0)
        .h(row_glyph::box_size().max(sidebar_line_height(TypeSize::Small) + 1.0))
        .ml(space::XS);
    let close_button = close.map(|control| {
        let id = tab_id.to_owned();
        row_close_button::<S>(
            &cx.theme,
            control.icon,
            &control.tooltip,
            Some((shape.close_box, shape.close_corner)),
            move |s: &mut S, alt| store(s).close_pane(&id, alt),
        )
    });
    let close_slot = slot(
        &std::rc::Rc::new(RefCell::new(SlotState {
            hovered,
            content_width: 0.0,
        })),
        Width::Fixed(shape.close_box),
        Reserve::Hover,
        Align::End,
        close_button,
        None,
    )
    .map(|frame| frame.ml(SPLIT_PANE.close_inset));
    let face = row()
        .h(shape.height)
        .radius(shape.corner)
        .items_center()
        .pl(space::S)
        .pr(SPLIT_PANE.close_inset)
        .children(icon)
        .child(label)
        .children(close_slot);

    let area = TabPressArea {
        window_id: cx.window_id.to_owned(),
        tab_id: tab_id.to_owned(),
        tooltip: None,
        plain_tooltip: cx.look.plain_tooltip,
        host: ria_core::omnibox::omnibox::host_of(&tab.url).to_owned(),
        title,
    };
    let rest = if active && row_active {
        tones.selected
    } else if row_active {
        tones.rest
    } else {
        Color::TRANSPARENT
    };
    let pressable = tab_press_area(
        &area,
        &HeldPress::default(),
        press_actions::<S>(cx.window_id),
        None,
        face,
    )
    .fill(rest)
    .radius(shape.corner);
    // `HoverSwap` (`TabRow.tsx:367`): an active pane shows the pressed fill only, and at once.
    let pressable = if active {
        pressable.press(tones.pressed)
    } else {
        hover_fill(pressable, tones.hover, tones.pressed)
    };
    let width_id = tab_id.to_owned();
    Some(
        el().grow(1.0)
            .min_w(0.0)
            .on_hover_change(move |_: &mut S, inside, tx: &mut Tx| {
                cell.set(inside);
                tx.instant();
            })
            .on_layout_tx(move |_: &mut S, [_, _, w, _], tx: &mut Tx| {
                let changed = PANE_WIDTHS
                    .with(|widths| widths.borrow_mut().insert(width_id.clone(), w) != Some(w));
                if changed {
                    tx.instant();
                }
            })
            .child(pressable),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_pane_drops_its_icon_only_while_its_close_button_shows() {
        assert!(icon_gives_way(true, 20.0));
        assert!(!icon_gives_way(false, 20.0));
        assert!(!icon_gives_way(true, f32::INFINITY));
    }
}
