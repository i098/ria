// Ported from ardia apps/browser/src/components/tabstrip/stripReorder.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The room that the other slots make while a chip is dragged (`stripReorder.ts`).
//!
//! Changes from Ardia:
//! - There is no registry of slot springs: each slot reads its offset from [`room_offset`] when it draws, and Rune
//!   springs the change of an `El::offset` on the slot's motion (`SLIDE`). `settleRoom` is the end of the drag: the
//!   offsets go back to 0 in the same commit as the reorder, so the slots slide into their new places.

use super::layout::{DragGeometry, drag_geometry};

/// `reorderOffsets`: how far each slot moves when slot `from` goes to `to`.
pub fn reorder_offsets(g: &DragGeometry, from: usize, to: usize) -> Vec<f32> {
    let row = &g.slots;
    let lefts = &g.lefts;
    let gap = if row.len() > 1 {
        lefts[1] - lefts[0] - row[0].width - row[0].margin_right - row[1].margin_left
    } else {
        0.0
    };
    let mut order: Vec<usize> = (0..row.len()).filter(|&i| i != from).collect();
    order.insert(to.min(order.len()), from);
    let moved = drag_geometry(order.iter().map(|&i| row[i].clone()).collect(), gap);
    let mut out = vec![0.0; row.len()];
    for (k, &i) in order.iter().enumerate() {
        out[i] = moved.lefts[k] - lefts[i];
    }
    out
}

/// `makeRoom` as the slot `index` reads it: its shift while slot `from` aims at `to`; the dragged slot itself
/// follows the pointer, so it gets none.
pub fn room_offset(g: &DragGeometry, from: usize, to: Option<usize>, index: usize) -> f32 {
    match to {
        Some(to) if index != from && from < g.slots.len() => reorder_offsets(g, from, to)
            .get(index)
            .copied()
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabstrip::surface::layout::DragSlot;

    #[test]
    fn the_slots_between_make_room_for_the_dragged_one() {
        let g = drag_geometry(
            vec![
                DragSlot::new(vec!["a".into()], 100.0),
                DragSlot::new(vec!["b".into()], 50.0),
                DragSlot::new(vec!["c".into()], 80.0),
            ],
            4.0,
        );
        // b and c close up by a's width and gap; a lands after c at 54 + 80 + 4.
        assert_eq!(reorder_offsets(&g, 0, 2), vec![138.0, -104.0, -104.0]);
        assert_eq!(room_offset(&g, 0, Some(2), 1), -104.0);
        assert_eq!(room_offset(&g, 0, Some(2), 0), 0.0);
        assert_eq!(room_offset(&g, 0, None, 1), 0.0);
    }
}
