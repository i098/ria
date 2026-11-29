// Ported from ardia apps/browser/src/components/profiles/dotReorder.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The geometry of a switcher reorder: where the dragged cell is, which slot it takes and how far its neighbours
//! move (`dotReorder.ts:1-28`).

/// `DotDrag`: the shift of the dragged cell, clamped to the row, and the slot it would drop into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotDrag {
    pub shift: f32,
    pub to: usize,
}

fn lefts(widths: &[f32]) -> Vec<f32> {
    widths
        .iter()
        .scan(0.0, |sum, w| {
            let left = *sum;
            *sum += w;
            Some(left)
        })
        .collect()
}

/// `dotDrag` (`dotReorder.ts:5-15`): the cell `from` dragged `dx` points. A neighbour is passed once the
/// centre of the dragged cell crosses its midpoint.
pub fn dot_drag(widths: &[f32], from: usize, dx: f32) -> DotDrag {
    let starts = lefts(widths);
    let width = widths.get(from).copied().unwrap_or(0.0);
    let start = starts.get(from).copied().unwrap_or(0.0);
    let total: f32 = widths.iter().sum();
    let shift = dx.min(total - start - width).max(-start);
    let center = start + width / 2.0 + shift;
    let passed = |j: usize, w: f32| {
        let mid = starts[j] + w / 2.0;
        if j < from {
            mid < center
        } else {
            mid <= center
        }
    };
    let to = widths
        .iter()
        .enumerate()
        .filter(|&(j, &w)| j != from && passed(j, w))
        .count();
    DotDrag { shift, to }
}

/// `dotShifts` (`dotReorder.ts:17-20`): each cell's shift while `from` hovers over slot `to`. The cells between
/// move one dragged-cell width towards the gap.
pub fn dot_shifts(widths: &[f32], from: usize, to: usize) -> Vec<f32> {
    let gap = widths.get(from).copied().unwrap_or(0.0);
    (0..widths.len())
        .map(|j| {
            if j == from {
                0.0
            } else if from < j && j <= to {
                -gap
            } else if to <= j && j < from {
                gap
            } else {
                0.0
            }
        })
        .collect()
}

/// `movedOrder` (`dotReorder.ts:22-28`): `ids` with the id at `from` moved to `to`.
pub fn moved_order(ids: &[String], from: usize, to: usize) -> Vec<String> {
    if from >= ids.len() || from == to {
        return ids.to_vec();
    }
    let mut rest = ids.to_vec();
    let id = rest.remove(from);
    rest.insert(to.min(rest.len()), id);
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOTS: [f32; 3] = [12.0, 12.0, 12.0];

    #[test]
    fn the_dragged_cell_stays_in_the_row() {
        assert_eq!(dot_drag(&DOTS, 0, -30.0), DotDrag { shift: 0.0, to: 0 });
        assert_eq!(dot_drag(&DOTS, 0, 100.0), DotDrag { shift: 24.0, to: 2 });
        assert_eq!(
            dot_drag(&DOTS, 2, -100.0),
            DotDrag {
                shift: -24.0,
                to: 0
            }
        );
    }

    #[test]
    fn a_slot_changes_at_the_midpoint_of_a_neighbour() {
        // Cell 0 centre at 6; cell 1 midpoint at 18. Rightwards a neighbour is passed at the midpoint itself.
        assert_eq!(dot_drag(&DOTS, 0, 11.9).to, 0);
        assert_eq!(dot_drag(&DOTS, 0, 12.0).to, 1);
        // Leftwards the neighbour's midpoint must be strictly left of the centre (`dotReorder.ts:12`). The clamp stops
        // at one cell, where they are equal, so an equal-width cell dragged exactly one cell left keeps its slot; a
        // cell dragged past the one before, or over a narrower one, still changes slot.
        assert_eq!(dot_drag(&DOTS, 1, -11.9).to, 1);
        assert_eq!(dot_drag(&DOTS, 1, -12.0).to, 0);
        assert_eq!(dot_drag(&DOTS, 2, -12.0).to, 1);
        // Mixed widths: an icon cell (26) passes a dot (12) once its centre, 13 + dx, reaches 26 + 6.
        assert_eq!(dot_drag(&[26.0, 12.0, 12.0], 0, 18.9).to, 0);
        assert_eq!(dot_drag(&[26.0, 12.0, 12.0], 0, 19.0).to, 1);
    }

    #[test]
    fn neighbours_shift_one_dragged_width_towards_the_gap() {
        assert_eq!(dot_shifts(&[26.0, 12.0, 12.0], 0, 2), [0.0, -26.0, -26.0]);
        assert_eq!(dot_shifts(&DOTS, 2, 0), [12.0, 12.0, 0.0]);
        assert_eq!(dot_shifts(&DOTS, 1, 1), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_order_moves_one_id() {
        let ids: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(moved_order(&ids, 0, 2), ["b", "c", "a"]);
        assert_eq!(moved_order(&ids, 2, 0), ["c", "a", "b"]);
        assert_eq!(moved_order(&ids, 1, 1), ids);
        assert_eq!(moved_order(&ids, 9, 0), ids);
    }
}
