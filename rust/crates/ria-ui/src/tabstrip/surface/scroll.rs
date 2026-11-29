// Ported from ardia apps/browser/src/components/tabstrip/stripScroll.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The scroll of the strip as a drag reads it (`stripScroll.ts`).
//!
//! Changes from Ardia:
//! - `StripScroll` is [`super::state::StripScrollState`], which the scroll view writes as it reports its offset;
//!   `scrollTo` is `Tx::scroll_to_x` on [`super::tokens::STRIP_SCROLL_ID`].

/// `autoScrollSpeed`: the points per step that a drag at `pointer` scrolls the strip, faster deeper in the zone.
pub fn auto_scroll_speed(
    pointer: f32,
    [left, right]: [f32; 2],
    offset: f32,
    max: f32,
    zone: f32,
    top: f32,
) -> f32 {
    let into = |depth: f32| top * (depth.max(0.0) / zone).min(1.0);
    if pointer < left + zone && offset > 0.5 {
        return -into(left + zone - pointer).max(1.0);
    }
    if pointer > right - zone && offset < max - 0.5 {
        return into(pointer - (right - zone)).max(1.0);
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_scrolls_toward_the_edge_the_pointer_is_near() {
        assert_eq!(
            auto_scroll_speed(200.0, [0.0, 400.0], 50.0, 300.0, 48.0, 14.0),
            0.0
        );
        assert_eq!(
            auto_scroll_speed(0.0, [0.0, 400.0], 50.0, 300.0, 48.0, 14.0),
            -14.0
        );
        assert_eq!(
            auto_scroll_speed(0.0, [0.0, 400.0], 0.0, 300.0, 48.0, 14.0),
            0.0
        );
        assert_eq!(
            auto_scroll_speed(353.0, [0.0, 400.0], 50.0, 300.0, 48.0, 14.0),
            1.0
        );
        assert_eq!(
            auto_scroll_speed(400.0, [0.0, 400.0], 300.0, 300.0, 48.0, 14.0),
            0.0
        );
    }
}
