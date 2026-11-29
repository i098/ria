// Ported from ardia apps/browser/src/components/sidebar/pinZone.test.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::pin_zone::{
    Area, PIN_ZONE_HYSTERESIS, PinGrid, over_pins, pin_grid, pin_grid_height, pin_slot,
};

const TILE: f32 = 41.0;
const GRID: Area = Area {
    x: 6.0,
    y: 54.0,
    w: 178.0,
};

fn grid(columns: usize, width: f32) -> PinGrid {
    PinGrid { columns, width }
}

#[test]
fn the_grid_lays_out_the_count_it_will_have_after_the_drop() {
    assert_eq!(pin_grid(3, 178.0, false), grid(3, 55.0));
    assert_eq!(pin_grid(4, 178.0, false), grid(3, 55.0));
    assert_eq!(pin_grid(2, 178.0, false), grid(2, 86.0));
    assert_eq!(pin_grid(4, 240.0, false), grid(4, 55.5));
    assert_eq!(pin_grid(0, 178.0, false), grid(1, 178.0));
}

#[test]
fn balanced_rows_keep_arcs_layout_at_most_four_across() {
    let columns = |n, w| pin_grid(n, w, true).columns;
    for (n, w, want) in [
        (5, 451.0, 3),
        (5, 295.0, 3),
        (5, 147.0, 2),
        (4, 408.0, 4),
        (4, 261.0, 4),
        (4, 168.0, 2),
        (9, 432.0, 3),
        (9, 290.0, 3),
        (9, 180.0, 3),
        (9, 144.0, 2),
        (7, 400.0, 4),
        (6, 400.0, 3),
        (3, 400.0, 3),
    ] {
        assert_eq!(columns(n, w), want, "{n} tiles in {w}");
    }
    assert_eq!(pin_grid(4, 178.0, true), grid(2, 86.0));
    assert_eq!(pin_grid(9, 400.0, true), grid(3, 129.0));
    assert_eq!(pin_grid(9, 400.0, false), grid(7, 52.0));
}

#[test]
fn balanced_rows_grow_the_tiles_not_the_columns_as_the_sidebar_widens() {
    let at: Vec<_> = [178.0, 240.0, 320.0, 400.0]
        .map(|w| pin_grid(6, w, true))
        .into();
    assert!(at.iter().all(|g| g.columns == 3));
    assert!(at.windows(2).all(|p| p[1].width > p[0].width));
}

#[test]
fn balanced_slots_and_height_follow_the_balanced_grid() {
    assert_eq!(pin_slot(GRID, 4, TILE, 155.0, 74.0, true), 1);
    assert_eq!(pin_slot(GRID, 4, TILE, 30.0, 120.0, true), 2);
    assert_eq!(pin_slot(GRID, 4, TILE, 155.0, 120.0, true), 3);
    assert_eq!(pin_slot(GRID, 5, TILE, 155.0, 74.0, true), 2);
    assert_eq!(pin_slot(GRID, 5, TILE, 155.0, 160.0, true), 4);
    assert_eq!(pin_grid_height(4, 178.0, TILE, true), 88.0);
    assert_eq!(pin_grid_height(9, 400.0, TILE, true), 135.0);
}

#[test]
fn a_full_row_never_overflows_the_grid() {
    for balanced in [false, true] {
        for step in 0..=560 {
            let w = 120.0 + step as f32 * 0.5;
            for n in 1..=12 {
                let PinGrid { columns, width } = pin_grid(n, w, balanced);
                assert!(
                    columns as f32 * width + (columns - 1) as f32 * 6.0 <= w,
                    "{n} tiles in {w}"
                );
                assert!(
                    width >= 50.0 || columns == 1,
                    "{n} tiles in {w} at least 50 pt"
                );
            }
        }
    }
}

#[test]
fn the_slot_under_the_pointer_is_the_tiles_index_after_the_drop() {
    assert_eq!(pin_slot(GRID, 3, TILE, 30.0, 74.0, false), 0);
    assert_eq!(pin_slot(GRID, 3, TILE, 95.0, 74.0, false), 1);
    assert_eq!(pin_slot(GRID, 3, TILE, 155.0, 74.0, false), 2);
    assert_eq!(pin_slot(GRID, 3, TILE, 155.0, 105.0, false), 2);
    assert_eq!(pin_slot(GRID, 4, TILE, 155.0, 74.0, false), 2);
    assert_eq!(pin_slot(GRID, 4, TILE, 30.0, 120.0, false), 3);
    assert_eq!(pin_slot(GRID, 4, TILE, 155.0, 120.0, false), 3);
    assert_eq!(pin_slot(GRID, 4, TILE, -40.0, 10.0, false), 0);
}

#[test]
fn a_sideways_drag_below_the_tiles_stays_on_the_same_rows_slots() {
    let slots = [30.0, 60.0, 95.0, 120.0, 155.0]
        .map(|x| pin_slot(GRID, 3, TILE, x, 54.0 + TILE + 10.0, false));
    assert_eq!(slots, [0, 0, 1, 1, 2]);
}

#[test]
fn the_pin_zone_reaches_the_list_and_the_boundary_does_not_flip_flop() {
    let list = 117.0;
    let over = |y, was| over_pins(y, list, was, PIN_ZONE_HYSTERESIS);
    assert!(over(105.0, false));
    assert!(!over(list - 2.0, false));
    assert!(over(list - 2.0, true));
    assert!(over(list + PIN_ZONE_HYSTERESIS - 1.0, true));
    assert!(!over(list + PIN_ZONE_HYSTERESIS + 1.0, true));
    let mut was = true;
    let mut flips = Vec::new();
    for y in [
        110.0, 116.0, 119.0, 121.0, 118.0, 122.0, 117.0, 115.0, 112.0, 110.0,
    ] {
        let next = over(y, was);
        if next != was {
            flips.push(y);
        }
        was = next;
    }
    assert!(flips.is_empty(), "{flips:?}");
}

#[test]
fn the_grids_height_is_its_row_count_after_the_drop() {
    assert_eq!(pin_grid_height(3, 178.0, TILE, false), 41.0);
    assert_eq!(pin_grid_height(4, 178.0, TILE, false), 88.0);
    assert_eq!(pin_grid_height(2, 178.0, TILE, false), 41.0);
    assert_eq!(pin_grid_height(0, 178.0, TILE, false), 41.0);
    assert_eq!(pin_grid_height(7, 178.0, TILE, false), 135.0);
}
