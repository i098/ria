// Ported from ardia apps/browser/src/components/sidebar/RowHoverParts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The small parts of a row: the hover fill, the close slot, the close button and the drop half of a split,
//! from `RowHoverParts.tsx`, `RowCloseButton.tsx` and `DropMarks.tsx` of the same commit. The hover fill and the
//! close slot are the only parts of a row that read its hover cell, so a hover changes only them.
//!
//! Changes from Ardia:
//! - `RowHoverFill` and `RowCloseSlot` are memo components that read the cell. Here they are functions that read
//!   the cell when the view runs, and return `None` when they draw nothing.
//! - `RowCloseButton` reads the close control of the tab itself. Here [`row_close_slot`] reads it from the row
//!   source, and [`row_close_button`] takes the icon and the tooltip.
//! - The press of the close button gives the handler the Option key (`alt`), which Ardia reads from the event.
//! - The close slot lands every change in it at once, so the button shows and hides with no fade.

use ria_state::drag::SplitDropSide;
use rune::{Anim, Color, El, Transition, Tx, el, row};

use super::{RowCx, close};
use crate::host::Host;
use crate::sidebar::kit::hover::RowHoverCell;
use crate::sidebar::kit::tokens::SPLIT_DROP_GAP;
use crate::ui::controls::button::press_over;
use crate::ui::motion::hover_slot::{Align, HOVER_SLOT_WIDTH, Reserve, SlotState, Width, slot};
use crate::ui::primitives::symbol;
use crate::ui::theme::{RadiusName, Theme, WeightName, icon_button, radius};

/// An element that covers its parent and takes no pointer.
fn cover() -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert()
}

/// `RowHoverFill` (`RowHoverParts.tsx:10`): a plain row shows its fill while hovered or pressed.
pub fn hover_fill_shown(plain: bool, hovered: bool, pressed: bool) -> bool {
    plain && (hovered || pressed)
}

/// `RowCloseSlot` (`RowHoverParts.tsx:15`): the close button shows on hover, but not while the rename field shows.
pub fn close_slot_shown(hovered: bool, renaming: bool) -> bool {
    hovered && !renaming
}

/// `RowHoverFill` (`RowHoverParts.tsx:8-12`): a plain fill at the corner radius of the row, shown and hidden at
/// once with no animation.
pub fn row_hover_fill(cell: &RowHoverCell, pressed: bool, color: Color, radius: f32) -> Option<El> {
    hover_fill_shown(cell.plain(), cell.hovered(), pressed).then(|| {
        cover()
            .radius(radius)
            .fill(color)
            .transition(Transition::none())
    })
}

/// `RowCloseSlot` (`RowHoverParts.tsx:14-17`): a hover slot at the end of the row. On hover, and not while the row
/// renames, it shows the close button of the tab, which closes the tab (`pressTabClose`). `rest` shows when the
/// button does not.
pub fn row_close_slot<S: Host>(
    cx: &RowCx,
    cell: &RowHoverCell,
    tab_id: &str,
    renaming: bool,
    rest: Option<El>,
) -> Option<El> {
    let hovered = close_slot_shown(cell.hovered(), renaming);
    let button = hovered
        .then(|| cx.source.row(tab_id).and_then(|row| row.close_control))
        .flatten()
        .map(|control| {
            let (window, id) = (cx.window_id.to_owned(), tab_id.to_owned());
            row_close_button::<S>(
                &cx.theme,
                control.icon,
                &control.tooltip,
                None,
                move |s, _alt| close(s, &window, &id),
            )
        });
    let state = std::rc::Rc::new(std::cell::RefCell::new(SlotState {
        hovered,
        content_width: 0.0,
    }));
    slot(
        &state,
        Width::Fixed(HOVER_SLOT_WIDTH),
        Reserve::Hover,
        Align::End,
        button,
        rest,
    )
    .map(|frame| frame.instant_changes().transition(Transition::none()))
}

/// `RowCloseButton` (`RowCloseButton.tsx:7-42`): an icon at the small icon button size, with the hover or
/// pressed fill of the toolbar and no press squish. `size` is the box and the corner radius; `None` is the small
/// icon button box at the control radius. `on_press` gets `true` when the Option key is down.
pub fn row_close_button<S: 'static>(
    theme: &Theme,
    icon: &'static str,
    tooltip: &str,
    size: Option<(f32, f32)>,
    on_press: impl Fn(&mut S, bool) + 'static,
) -> El {
    let roles = &theme.roles;
    let (box_, corner) = size.unwrap_or((icon_button::S.box_, radius(RadiusName::Control)));
    let button = el()
        .size(box_, box_)
        .radius(corner)
        .center()
        .hover(roles.toolbar_hover)
        .press(press_over(roles.toolbar_hover, roles.toolbar_pressed))
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .child(symbol(
            icon,
            icon_button::S.glyph,
            WeightName::Semibold,
            roles.icon,
        ))
        .role("button")
        .label(tooltip)
        .focusable(true)
        .on_press_tx(move |s: &mut S, tx: &mut Tx| on_press(s, tx.mods().alt));
    if tooltip.is_empty() {
        button
    } else {
        button.help(tooltip)
    }
}

/// `SplitDropHalf` (`DropMarks.tsx:6-17`): the half of the row where a drag would add a pane, filled at the
/// chrome radius, with the split drop gap between the two halves. `None` when no drag would add a pane.
pub fn split_drop_half(side: Option<SplitDropSide>, fill: Color) -> Option<El> {
    let side = side?;
    let half = |on: bool| {
        let half = el().grow(1.0).radius(radius(RadiusName::Chrome));
        if on { half.fill(fill) } else { half }
    };
    Some(
        cover().child(
            row()
                .w_full()
                .h_full()
                .gap(SPLIT_DROP_GAP)
                .child(half(side == SplitDropSide::Left))
                .child(half(side == SplitDropSide::Right)),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sidebar::kit::hover::row_hover_cell;

    /// The parts of this file, without its tests.
    fn parts_source() -> &'static str {
        let src = include_str!("row_parts.rs");
        &src[..src.find("#[cfg(test)]").unwrap()]
    }

    #[test]
    fn the_hover_fill_shows_only_on_a_plain_row_that_is_hovered_or_pressed() {
        assert!(hover_fill_shown(true, true, false));
        assert!(hover_fill_shown(true, false, true));
        assert!(!hover_fill_shown(true, false, false));
        assert!(!hover_fill_shown(false, true, true));
        let cell = row_hover_cell("w1");
        assert!(row_hover_fill(&cell, false, Color::BLACK, 6.0).is_none());
        cell.set(true);
        assert!(row_hover_fill(&cell, false, Color::BLACK, 6.0).is_some());
        cell.set_plain(false);
        assert!(row_hover_fill(&cell, true, Color::BLACK, 6.0).is_none());
    }

    #[test]
    fn the_close_slot_hides_while_the_row_renames() {
        assert!(close_slot_shown(true, false));
        assert!(!close_slot_shown(true, true));
        assert!(!close_slot_shown(false, false));
    }

    // rowHover.test.mjs:28-44: the hover fill and the close slot are the only hover readers, and show at once.
    #[test]
    fn only_the_fill_and_the_close_slot_read_the_hover_and_neither_animates() {
        let src = parts_source();
        assert_eq!(src.matches("cell.hovered()").count(), 2);
        for animated in [
            "opacity_motion",
            "press_scale",
            "offset_motion",
            "Transition::opacity",
        ] {
            assert!(!src.contains(animated), "the row parts use {animated}");
        }
        assert_eq!(src.matches("Transition::none()").count(), 2);
    }

    #[test]
    fn a_drop_half_shows_only_with_a_side() {
        assert!(split_drop_half(None, Color::BLACK).is_none());
        assert!(split_drop_half(Some(SplitDropSide::Right), Color::BLACK).is_some());
    }
}
