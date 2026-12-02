// Ported from ardia apps/browser/src/components/glyph/CapCenteredLetter.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! One capital letter centered on its cap height (`apps/browser/src/components/glyph/CapCenteredLetter.tsx`).
//!
//! Changes from Ardia:
//! - Ardia measures ascender and cap height per font, weight and size on the first text layout (`useLineMetrics`,
//!   `CapCenteredLetter.tsx:12-22`). Rune reports a text element's frame but no line metrics, so Ria always uses the
//!   system-font ratios. For the system font those are the values the measure returns.

use rune::{El, col, text, tok::TextStyle};

use super::source::{interface_scale, snaps_text_baselines};

/// `LineMetrics` (`CapCenteredLetter.tsx:8`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineMetrics {
    pub ascender: f64,
    pub cap_height: f64,
}

/// `SYSTEM_FONT` (`CapCenteredLetter.tsx:24`): ascender and cap height as a share of the font size.
pub const SYSTEM_FONT: LineMetrics = LineMetrics {
    ascender: 0.9668,
    cap_height: 0.7046,
};

/// `RETINA_PIXELS_PER_POINT` (`CapCenteredLetter.tsx:26`).
const RETINA_PIXELS_PER_POINT: f64 = 2.0;

/// The metrics a letter of `font_size` points uses before (in Ardia, until) the first measure (`:65`).
pub fn metrics_for(font_size: f64) -> LineMetrics {
    LineMetrics {
        ascender: font_size * SYSTEM_FONT.ascender,
        cap_height: font_size * SYSTEM_FONT.cap_height,
    }
}

/// `retinaSnapped` (`CapCenteredLetter.tsx:28`): `points` on the retina grid at the current interface scale.
pub fn retina_snapped(points: f64) -> f64 {
    ria_state::shared::interface_scale::snapped_to_grid(
        points,
        RETINA_PIXELS_PER_POINT * interface_scale(),
    )
}

/// Where the ink of a letter sits inside a `box` square: the offset from the box's top left, and the box's top.
///
/// `inkCentered` (`CapCenteredLetter.tsx:30-39`): the text view's top is the floored
/// `box/2 - ascender + inkRise`, shifted down by the fractional part on the retina grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkPlace {
    /// The text view's top inside its parent (`left` is `-inset`).
    pub top: f64,
    /// The horizontal shift of the ink (`tracking / 2`, on the retina grid).
    pub shift_x: f64,
    /// The vertical shift of the ink (the fraction `inkCentered` puts in `translateY`).
    pub shift_y: f64,
}

/// Port of `inkCentered` (`CapCenteredLetter.tsx:30-39`) without the `inset`, which the caller adds to its frame.
pub fn ink_centered(box_: f64, shift_x: f64, ink_rise: f64, metrics: LineMetrics) -> InkPlace {
    let top = box_ / 2.0 - metrics.ascender.round() + ink_rise;
    InkPlace {
        top: top.floor(),
        shift_x: retina_snapped(shift_x),
        shift_y: retina_snapped(top - top.floor()),
    }
}

/// `CapCenteredLetter` (`CapCenteredLetter.tsx:45-86`): one capital `letter` in a `box` point square.
///
/// On a platform that snaps text baselines the letter is placed so its cap height is centered in the box; elsewhere
/// the text fills the box with a line height equal to the box.
pub fn cap_centered_letter(
    box_: f64,
    font_size: f64,
    weight: f32,
    color: rune::Color,
    tracking: f64,
    inset: f64,
    letter: &str,
) -> El {
    let metrics = metrics_for(font_size);
    let style = TextStyle::new(font_size as f32, weight).tracking(tracking as f32);
    if !snaps_text_baselines() {
        let line = box_ as f32;
        return col()
            .w(box_ as f32)
            .h(line)
            .offset(tracking as f32 / 2.0, 0.0)
            .child(
                text(letter.to_owned())
                    .font(style.lh(line))
                    .align(rune::Align::Center)
                    .w(box_ as f32)
                    .color(color),
            );
    }
    let ink = ink_centered(box_, tracking / 2.0, metrics.cap_height / 2.0, metrics);
    col().w(box_ as f32).h(box_ as f32).child(
        col()
            .absolute((-inset) as f32, (ink.top - inset) as f32)
            .w(box_ as f32)
            .offset(ink.shift_x as f32, ink.shift_y as f32)
            .child(
                text(letter.to_owned())
                    .font(style)
                    .align(rune::Align::Center)
                    .w(box_ as f32)
                    .color(color),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_centered_matches_ardia_for_a_14_point_tile() {
        // tile 14, font round(14 * 0.64) = 9: ascender 8.7012, cap height 6.3414.
        let m = metrics_for(9.0);
        let ink = ink_centered(14.0, 0.0, m.cap_height / 2.0, m);
        // top = 7 - 9 + 3.1707 = 1.1707; floor 1, fraction 0.1707 rounds on the 2 px/pt grid to 0.
        assert_eq!(
            ink,
            InkPlace {
                top: 1.0,
                shift_x: 0.0,
                shift_y: 0.0
            }
        );
        // a 16 point tile, font 10: ascender 9.668 rounds to 10, cap height 7.046: top = 8 - 10 + 3.523 = 1.523.
        let m = metrics_for(10.0);
        assert_eq!(
            ink_centered(16.0, 0.0, m.cap_height / 2.0, m),
            InkPlace {
                top: 1.0,
                shift_x: 0.0,
                shift_y: 0.5
            }
        );
    }

    #[test]
    fn retina_snap_follows_the_interface_scale() {
        assert_eq!(retina_snapped(0.3), 0.5);
        assert_eq!(retina_snapped(1.24), 1.0);
        assert_eq!(retina_snapped(1.26), 1.5);
    }
}
