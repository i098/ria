// Ported from ardia apps/browser/src/components/window/swipeMotion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The geometry of the swipe capsule (`swipeMotion.ts:1-30`): the swipe unit, the capsule sizes and inset, the
//! rubber band past the limit, the progress of a swipe, the offset of the capsule, and the row that a vertical
//! travel picks in the history list.
//!
//! Changes from Ardia: [`list_selection`] returns a [`ListSelection`] in place of an object, and the index is a
//! `usize`.

/// `SWIPE_UNIT`: the travel of one step, in points.
pub const SWIPE_UNIT: f32 = 75.0;
pub const CAPSULE_SIZE: f32 = 72.0;
pub const CAPSULE_SIZE_CONFIRMED: f32 = 82.0;
/// The capsule stops this far inside the edge of the pane.
pub const CAPSULE_INSET: f32 = 14.0;
const RUBBER_COEFFICIENT: f32 = 0.15;
/// `LIST_ROW`: the height of one history row.
pub const LIST_ROW: f32 = 38.0;
/// Below this progress, an open history list folds back into the capsule.
pub const LIST_FOLD_PROGRESS: f32 = 0.75;

/// `rubberBand` (`swipeMotion.ts:8-11`): `value` up to `limit`, then a travel that slows to `dimension` past it.
pub fn rubber_band(value: f32, limit: f32, dimension: f32) -> f32 {
    if value <= limit {
        return value;
    }
    limit + (1.0 - 1.0 / ((value - limit) * RUBBER_COEFFICIENT / dimension + 1.0)) * dimension
}

/// `swipeProgress` (`swipeMotion.ts:13`): the distance in swipe units, never below 0. 1 confirms the swipe.
pub fn swipe_progress(distance: f32) -> f32 {
    (distance / SWIPE_UNIT).max(0.0)
}

/// `capsuleOffset` (`swipeMotion.ts:15-18`): the edge offset of a capsule `width` wide. At progress 0 the capsule
/// hides behind the edge; at 1 it rests at the inset; past 1 it rubber-bands.
pub fn capsule_offset(progress: f32, width: f32) -> f32 {
    let limit = width + CAPSULE_INSET;
    rubber_band(progress * limit, limit, limit) - width
}

/// The row that a vertical travel picks, and the nudge of the list past its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListSelection {
    pub index: usize,
    pub nudge: f32,
}

/// `listSelection` (`swipeMotion.ts:23-30`): one row per swipe unit of vertical travel since the list showed.
/// Past the first or the last row, the list nudges by up to half a row.
pub fn list_selection(dy_since_shown: f32, count: usize) -> ListSelection {
    let last = count.saturating_sub(1) as f32;
    let rows = dy_since_shown / SWIPE_UNIT;
    // `Math.round` rounds a half up, toward positive infinity.
    let index = (rows + 0.5).floor().clamp(0.0, last) as usize;
    let past = if rows < 0.0 {
        rows
    } else if rows > last {
        rows - last
    } else {
        0.0
    };
    let overshoot = past.abs() * SWIPE_UNIT;
    let nudge = if past == 0.0 {
        0.0
    } else {
        past.signum() * LIST_ROW * (1.0 - 1.0 / (0.1 * overshoot + 1.0)) * 0.5
    };
    ListSelection { index, nudge }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rubber_band_passes_values_under_the_limit_and_slows_past_it() {
        assert_eq!(rubber_band(50.0, 86.0, 86.0), 50.0);
        let past = rubber_band(200.0, 86.0, 86.0);
        assert!(past > 86.0 && past < 200.0);
        // It never travels a full dimension past the limit.
        assert!(rubber_band(1.0e6, 86.0, 86.0) < 172.0);
    }

    #[test]
    fn the_progress_is_the_distance_in_units_and_never_negative() {
        assert_eq!(swipe_progress(150.0), 2.0);
        assert_eq!(swipe_progress(-20.0), 0.0);
    }

    #[test]
    fn the_capsule_hides_at_rest_and_sits_at_the_inset_when_confirmed() {
        assert_eq!(capsule_offset(0.0, CAPSULE_SIZE), -CAPSULE_SIZE);
        assert_eq!(capsule_offset(1.0, CAPSULE_SIZE), CAPSULE_INSET);
        assert!(capsule_offset(3.0, CAPSULE_SIZE) > CAPSULE_INSET);
    }

    #[test]
    fn vertical_travel_picks_a_row_and_nudges_past_the_ends() {
        assert_eq!(
            list_selection(0.0, 4),
            ListSelection {
                index: 0,
                nudge: 0.0
            }
        );
        assert_eq!(list_selection(SWIPE_UNIT * 1.5, 4).index, 2);
        let below = list_selection(SWIPE_UNIT * 5.0, 4);
        assert_eq!(below.index, 3);
        assert!(below.nudge > 0.0 && below.nudge < LIST_ROW / 2.0);
        let above = list_selection(-SWIPE_UNIT, 4);
        assert_eq!(above.index, 0);
        assert!(above.nudge < 0.0 && above.nudge > -LIST_ROW / 2.0);
    }
}
