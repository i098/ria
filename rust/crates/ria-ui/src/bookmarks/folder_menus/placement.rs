// Ported from ardia apps/browser/src/components/bookmarks/FolderMenu.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Where a folder menu opens (`placeMenu`, `FolderMenu.tsx:26-41`), the folder menu tokens (`tokens.ts:46`) and the
//! y of the drop line between rows (`menuLineY`, `FolderMenu.tsx:181-187`).
//!
//! Changes from Ardia:
//! - Ardia measures the height of a panel after its first layout and places it again. Every row of a menu has the
//!   height `menuRow`, so [`fit_menu`] works the height out before the first frame: the panel opens in place.

use crate::bookmarks::bar::tokens::BarSize;
use crate::ui::floating::popover::panel;
use crate::ui::theme::tokens::space;

/// `folderMenu` (`tokens.ts:46`).
pub mod folder_menu {
    use super::space;

    pub const OFFSET_Y: f32 = space::XS;
    pub const CASCADE_OVERLAP: f32 = space::XS;
    pub const HOVER_OPEN_MS: u64 = 160;
    pub const MARGIN: f32 = space::M;
    pub const FAVICON: f32 = 16.0;
    pub const CHEVRON_BOX: f32 = 12.0;
}

/// `PAD`: the room above the first row and below the last row of a list.
pub const PAD: f32 = panel::ROW_INSET;
/// `FAVICON_LEFT`: the x of the icon slot in a row.
pub const FAVICON_LEFT: f32 = panel::ROW_INSET + panel::ROW_PADDING;
/// `FOOTER_ROWS`: the rows that the footer of a full folder keeps out of the list.
pub const FOOTER_ROWS: f32 = 4.0;

/// The place of a menu in window points (`placeMenu`'s return value).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub max_height: f32,
}

/// `placeMenu` (`FolderMenu.tsx:26-41`). The root menu opens below its chip, its icon in line with the chip's, kept
/// inside the right edge of the layer. A submenu opens on the right of its row, or on the left when the right has no
/// room, and stays inside the layer from top to bottom. `anchor` and `layer` are `[x, y, w, h]` in window points.
pub fn place_menu(
    anchor: [f32; 4],
    level: usize,
    layer: [f32; 4],
    width: f32,
    height: Option<f32>,
    size: &BarSize,
) -> Place {
    let m = folder_menu::MARGIN;
    let [ax, ay, aw, ah] = anchor;
    let [lx, ly, lw, lh] = layer;
    let (x, y) = if level == 0 {
        let x = m.max((ax - FAVICON_LEFT + size.padding).min(lx + lw - width - m));
        (x, ay + ah + folder_menu::OFFSET_Y)
    } else {
        let mut x = ax + aw + panel::ROW_INSET - folder_menu::CASCADE_OVERLAP;
        if x + width > lx + lw - m {
            x = m.max(ax - panel::ROW_INSET - width + folder_menu::CASCADE_OVERLAP);
        }
        let mut y = ay - PAD;
        if let Some(h) = height {
            y = (ly + m).max(y.min(ly + lh - m - h));
        }
        (x, y)
    };
    Place {
        x,
        y,
        width,
        max_height: (size.menu_row * 3.0).max(ly + lh - y - m),
    }
}

/// A placed menu: its place, the height of its list and its whole height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub place: Place,
    pub list: f32,
    pub height: f32,
}

/// The place and the heights of a menu whose list is `content` points tall, with a footer `footer` points tall
/// (`FolderMenu.tsx:60`, `:107`). The list scrolls when the room under the menu cuts it; a footer keeps
/// [`FOOTER_ROWS`] rows out of that room.
pub fn fit_menu(
    anchor: [f32; 4],
    level: usize,
    layer: [f32; 4],
    size: &BarSize,
    content: f32,
    footer: Option<f32>,
) -> Fit {
    let reserve = footer.map_or(0.0, |_| FOOTER_ROWS * size.menu_row + PAD * 2.0);
    let footer = footer.unwrap_or(0.0);
    let list = |place: &Place| content.min(place.max_height - reserve).max(0.0);
    // The first pass gives the height; the second keeps a submenu with that height inside the layer.
    let first = place_menu(anchor, level, layer, size.menu_width, None, size);
    let height = list(&first) + footer;
    let place = place_menu(anchor, level, layer, size.menu_width, Some(height), size);
    let list = list(&place);
    Fit {
        place,
        list,
        height: list + footer,
    }
}

/// `menuLineY` (`FolderMenu.tsx:183-187`): the y of the drop line in the list, in the middle of the room before the
/// first row at or after `slot`, else after the last row before it. The dragged row does not count.
pub fn menu_line_y(
    ids: &[String],
    offsets: &[f32],
    dragged: Option<&str>,
    slot: usize,
    row: f32,
) -> f32 {
    let top = |i: usize| PAD + i as f32 * row + offsets.get(i).copied().unwrap_or(0.0);
    let skip = |i: usize| dragged == Some(ids[i].as_str());
    if let Some(i) = (slot..ids.len()).find(|&i| !skip(i)) {
        return top(i) - row / 2.0;
    }
    if let Some(i) = (0..slot.min(ids.len())).rev().find(|&i| !skip(i)) {
        return top(i) + row + row / 2.0;
    }
    PAD + row / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::bar::tokens::DEFAULT_BAR_SIZE;

    const LAYER: [f32; 4] = [0.0, 0.0, 1000.0, 600.0];

    #[test]
    fn a_root_menu_near_the_right_edge_stays_inside_it() {
        let size = DEFAULT_BAR_SIZE;
        let place = place_menu([950.0, 70.0, 40.0, 24.0], 0, LAYER, 260.0, None, &size);
        assert_eq!(place.x, 1000.0 - 260.0 - folder_menu::MARGIN);
        assert_eq!(place.y, 70.0 + 24.0 + folder_menu::OFFSET_Y);
    }

    #[test]
    fn a_submenu_flips_left_without_room_and_stays_above_the_bottom() {
        let size = DEFAULT_BAR_SIZE;
        let right = place_menu([100.0, 200.0, 248.0, 28.0], 1, LAYER, 260.0, None, &size);
        assert_eq!(
            right.x,
            100.0 + 248.0 + panel::ROW_INSET - folder_menu::CASCADE_OVERLAP
        );
        let flipped = place_menu(
            [700.0, 580.0, 248.0, 28.0],
            1,
            LAYER,
            260.0,
            Some(200.0),
            &size,
        );
        assert_eq!(
            flipped.x,
            700.0 - panel::ROW_INSET - 260.0 + folder_menu::CASCADE_OVERLAP
        );
        assert_eq!(flipped.y, 600.0 - folder_menu::MARGIN - 200.0);
    }

    #[test]
    fn a_long_list_scrolls_inside_the_room_and_keeps_room_for_the_footer() {
        let size = DEFAULT_BAR_SIZE;
        let fit = fit_menu(
            [10.0, 70.0, 40.0, 24.0],
            0,
            LAYER,
            &size,
            40.0 * 28.0,
            Some(130.0),
        );
        let room = 600.0 - fit.place.y - folder_menu::MARGIN;
        assert_eq!(fit.list, room - FOOTER_ROWS * 28.0 - PAD * 2.0);
        assert_eq!(fit.height, fit.list + 130.0);
    }

    #[test]
    fn the_drop_line_sits_in_the_room_before_the_slot() {
        let ids: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        // `a` is dragged to the slot before `c`: `b` closes up and `c` opens the room.
        let offsets = [0.0, -28.0, 0.0];
        assert_eq!(
            menu_line_y(&ids, &offsets, Some("a"), 2, 28.0),
            PAD + 56.0 - 14.0
        );
        assert_eq!(
            menu_line_y(&ids, &[], None, 3, 28.0),
            PAD + 56.0 + 28.0 + 14.0
        );
        assert_eq!(menu_line_y(&[], &[], None, 0, 28.0), PAD + 14.0);
    }
}
