// Ported from ardia apps/browser/src/components/tabstrip/PinnedDock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The dock box at the strip start (`PinnedDock`, `PinnedDock.tsx:24-62`): the resting plate, which follows the
//! grow value of the cross drags, and a tab cell or a folder cell for each pinned id.
//!
//! Changes from Ardia:
//! - Ardia lays the cells out in a flex row and moves them with `Animated` offsets. Here each cell sits at its
//!   slot and springs to the shift of the drag with [`super::slide_or_step`].
//! - The box reports its window rect, so a folder menu opens under its cell.

use rune::{El, el};

use super::cross::dock_width;
use super::dock_cell::{folder_cell, pinned_cell};
use super::placeholder_dock;
use super::state::{DragKind, PinnedStore};
use super::{
    CHIP_HAIRLINE, ITEM_HEIGHT, ITEM_TOP, PINNED_CELL, STRIP_PAD, slide_or_step, tab_radius,
};
use crate::sidebar::kit::placeholder::IconImages;
use crate::ui::floating::glass::GlassFill;
use crate::ui::theme::Theme;

/// The opacity of the plate for a box width (`PinnedDock.tsx:41`): it fades over the first half cell.
pub fn plate_opacity(width: f32) -> f32 {
    (width / (PINNED_CELL / 2.0)).clamp(0.0, 1.0)
}

/// The resting plate (`PinnedDock.tsx:33-49`): the box width plus the grow value, a hairline border on the
/// pinned resting fill, or a glass plate with no border.
fn resting_plate(theme: &Theme, width: f32, glass: bool) -> El {
    let spring = slide_or_step();
    let plate = el()
        .absolute(0.0, 0.0)
        .size(width.max(0.0), ITEM_HEIGHT)
        .radius(tab_radius())
        .opacity(plate_opacity(width))
        .motion(spring)
        .opacity_motion(spring)
        .inert();
    if glass {
        plate.child(GlassFill::new(tab_radius()).build(theme))
    } else {
        plate
            .border(CHIP_HAIRLINE, theme.pinned_resting_stroke)
            .fill(theme.pinned_resting)
    }
}

/// `PinnedDock`: nothing for an empty dock, else the box of the cells, above the strip chips.
pub fn pinned_dock<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    store: &dyn PinnedStore,
) -> Option<El> {
    let ids = store.pinned_ids();
    if ids.is_empty() {
        return None;
    }
    let width = dock_width(ids.len());
    let shifts = store.shifts();
    let drag = store.drag().filter(|d| d.lifted && d.kind != DragKind::Tab);
    let cells = ids.iter().enumerate().filter_map(|(i, id)| {
        let shift = shifts.dock_at(i);
        match store.folder_of_cell(id) {
            Some(folder) => Some(folder_cell::<S>(
                theme, images, store, &folder, i, drag, shift,
            )),
            None => pinned_cell::<S>(theme, images, store, id, i, drag, shift),
        }
    });
    Some(
        el().key("pinned-dock")
            .absolute(STRIP_PAD, ITEM_TOP)
            .size(width, ITEM_HEIGHT)
            .paint_order(2)
            .on_layout(|_: &mut S, rect| {
                placeholder_dock::update(|f| f.dock_rect = rect);
            })
            .child(resting_plate(
                theme,
                width + store.dock_grow(),
                store.glass(),
            ))
            .children(cells.collect::<Vec<_>>()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plate_fades_out_as_the_last_cell_leaves() {
        assert_eq!(plate_opacity(dock_width(1)), 1.0);
        assert_eq!(plate_opacity(dock_width(1) - PINNED_CELL), 0.0);
        assert_eq!(plate_opacity(PINNED_CELL / 4.0), 0.5);
    }
}
