// Ported from ardia apps/browser/src/components/bookmarks/chipFrame.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The frame of a bar chip (`chipFrame.ts:1-9`): a titled chip pads its sides, an icon-only chip is a square.

use super::tokens::BarSize;

/// The width, minimum width and side padding of a chip. `None` leaves the width to the content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipFrame {
    pub width: Option<f32>,
    pub min_width: Option<f32>,
    pub padding_x: f32,
}

/// `chipFrame(size, { titled, width })`.
pub fn chip_frame(size: &BarSize, titled: bool, width: Option<f32>) -> ChipFrame {
    ChipFrame {
        width,
        min_width: (!titled && width.is_none()).then_some(size.item),
        padding_x: if titled { size.padding } else { 0.0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::bar::tokens::DEFAULT_BAR_SIZE;

    // chipFrame.test.mjs: an untitled chip is square, a titled one pads, a fixed width wins over the square.
    #[test]
    fn an_icon_chip_is_square_and_a_titled_chip_pads() {
        let size = DEFAULT_BAR_SIZE;
        let icon = chip_frame(&size, false, None);
        assert_eq!((icon.min_width, icon.padding_x), (Some(size.item), 0.0));
        let titled = chip_frame(&size, true, None);
        assert_eq!((titled.min_width, titled.padding_x), (None, size.padding));
        let fixed = chip_frame(&size, false, Some(28.0));
        assert_eq!((fixed.width, fixed.min_width), (Some(28.0), None));
    }
}
