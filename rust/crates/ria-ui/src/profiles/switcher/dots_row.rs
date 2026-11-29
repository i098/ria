// Ported from ardia apps/browser/src/components/profiles/dotsRow.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The left inset of the switcher row beside the Downloads button (`dotsRow.ts:1-3`).

/// `dotsRowLeftInset`: the least left padding that keeps a centred row of `row_width` clear of `side_room` at
/// each edge of a footer `width` points wide.
pub fn dots_row_left_inset(width: f32, row_width: f32, side_room: f32) -> f32 {
    (row_width + 2.0 * side_room - width)
        .min(side_room)
        .max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inset_grows_only_as_far_as_the_row_needs() {
        // Ample room: centred, no inset.
        assert_eq!(dots_row_left_inset(190.0, 36.0, 47.0), 0.0);
        // A row that reaches the Downloads button moves right by the overlap.
        assert_eq!(dots_row_left_inset(120.0, 36.0, 47.0), 10.0);
        // Never more than the side room.
        assert_eq!(dots_row_left_inset(60.0, 36.0, 47.0), 47.0);
    }
}
