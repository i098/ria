// Ported from ardia packages/shell/ios/MenusModule.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The size of a menu and where it opens. `NSMenu` sizes and places its menus itself; Rune draws them, so the root
//! opens at the pointer and a submenu beside its row, each moved and cut to stay inside the room.
//!
//! Changes from Ardia:
//! - The width comes from the length of the longest title and key hint, as a text measure would give it.

use super::source::{MenuItem, shown};

/// The height of a row: the title line of a kit `MenuRow` with its padding above and below.
pub const ROW: f32 = 28.0;
/// The height of a separator: a 1 point line with 5 points above and below.
pub const SEPARATOR: f32 = 11.0;
/// The space above the first row and below the last.
pub const PAD: f32 = 5.0;
/// The space a menu keeps from each edge of the room.
pub const MARGIN: f32 = 8.0;
/// A submenu overlaps its parent by this much, as `NSMenu` does.
pub const OVERLAP: f32 = 4.0;
pub const MIN_WIDTH: f32 = 180.0;
pub const MAX_WIDTH: f32 = 360.0;
/// The width of one character of a title, at the body size.
const CHAR: f32 = 7.2;
/// The width of one character of a key hint.
const KEY_CHAR: f32 = 9.0;
/// The leading space of a row: its inset, the icon slot and the gap after it.
const LEAD: f32 = 44.0;
/// The trailing space of a row: its inset and the submenu chevron.
const TRAIL: f32 = 36.0;

/// The size of a menu of `items` with Option held or not: `[width, height]` before the room cuts it.
pub fn menu_size(items: &[MenuItem], alt: bool) -> [f32; 2] {
    let mut width: f32 = 0.0;
    let mut height = 2.0 * PAD;
    for i in shown(items, alt) {
        let item = &items[i];
        if item.separator {
            height += SEPARATOR;
            continue;
        }
        height += ROW;
        let key = item.key.as_deref().map_or(0, |k| k.chars().count() + 2) as f32 * KEY_CHAR;
        width = width.max(LEAD + item.title.chars().count() as f32 * CHAR + key + TRAIL);
    }
    [width.clamp(MIN_WIDTH, MAX_WIDTH), height]
}

/// The top of each shown row from the top of its menu, separators included.
pub fn row_tops(items: &[MenuItem], alt: bool) -> Vec<(usize, f32)> {
    let mut y = PAD;
    shown(items, alt)
        .into_iter()
        .map(|i| {
            let top = y;
            y += if items[i].separator { SEPARATOR } else { ROW };
            (i, top)
        })
        .collect()
}

/// The rectangle `[x, y, width, height]` of a menu of `size`. The root opens with its top left at `at`; it moves
/// left of the point when the room ends at its right, and up when it ends below. It is never taller than the room;
/// the rows that do not fit scroll.
pub fn place_root(at: [f32; 2], size: [f32; 2], room: [f32; 2]) -> [f32; 4] {
    let w = size[0].min(room[0] - 2.0 * MARGIN).max(0.0);
    let h = size[1].min(room[1] - 2.0 * MARGIN).max(0.0);
    let x = if at[0] + w > room[0] - MARGIN {
        at[0] - w
    } else {
        at[0]
    };
    let y = if at[1] + h > room[1] - MARGIN {
        room[1] - MARGIN - h
    } else {
        at[1]
    };
    [clamp(x, room[0], w), clamp(y, room[1], h), w, h]
}

/// The rectangle of a submenu of `size` beside the row at `row_top` of the menu at `parent`. It opens at the right
/// of its parent, or at the left when the room ends there, with its first row level with the parent's row.
pub fn place_child(parent: [f32; 4], row_top: f32, size: [f32; 2], room: [f32; 2]) -> [f32; 4] {
    let w = size[0].min(room[0] - 2.0 * MARGIN).max(0.0);
    let h = size[1].min(room[1] - 2.0 * MARGIN).max(0.0);
    let right = parent[0] + parent[2] - OVERLAP;
    let x = if right + w > room[0] - MARGIN {
        parent[0] - w + OVERLAP
    } else {
        right
    };
    let y = parent[1] + row_top - PAD;
    [clamp(x, room[0], w), clamp(y, room[1], h), w, h]
}

fn clamp(v: f32, room: f32, size: f32) -> f32 {
    v.min(room - MARGIN - size).max(MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_moves_inside_the_room() {
        let room = [800.0, 600.0];
        assert_eq!(
            place_root([100.0, 100.0], [200.0, 300.0], room),
            [100.0, 100.0, 200.0, 300.0]
        );
        // At the right edge it opens to the left of the point; at the bottom it moves up.
        assert_eq!(
            place_root([700.0, 500.0], [200.0, 300.0], room),
            [500.0, 292.0, 200.0, 300.0]
        );
        // A menu taller than the room is cut to the room.
        assert_eq!(
            place_root([10.0, 10.0], [200.0, 900.0], room),
            [10.0, 8.0, 200.0, 584.0]
        );
    }

    #[test]
    fn a_child_flips_left_when_the_right_is_full() {
        let room = [800.0, 600.0];
        let child = place_child([100.0, 100.0, 200.0, 300.0], 29.0, [200.0, 100.0], room);
        assert_eq!(child, [296.0, 124.0, 200.0, 100.0]);
        let child = place_child([500.0, 100.0, 200.0, 300.0], 29.0, [200.0, 100.0], room);
        assert_eq!(child, [304.0, 124.0, 200.0, 100.0]);
        // Near the bottom it moves up to stay in the room.
        let child = place_child([100.0, 400.0, 200.0, 190.0], 170.0, [200.0, 100.0], room);
        assert_eq!(child[1], 492.0);
    }

    #[test]
    fn size_counts_rows_and_separators_that_show() {
        let items = vec![
            MenuItem::new("a", "A"),
            MenuItem::separator(),
            MenuItem::new("b", "B"),
            MenuItem::new("c", "C").alternate(),
        ];
        assert_eq!(
            menu_size(&items, false)[1],
            2.0 * PAD + 2.0 * ROW + SEPARATOR
        );
        assert_eq!(menu_size(&items, false)[0], MIN_WIDTH);
        let tops = row_tops(&items, true);
        assert_eq!(tops, [(0, PAD), (1, PAD + ROW), (3, PAD + ROW + SEPARATOR)]);
    }
}
