// Ported from ardia apps/browser/src/components/sidebar/pageLayout.test.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pure tests of the list: `slideSettle.test.mjs`, `listViewport.test.mjs` and `pageLayout.test.mjs`. The
//! source-pin checks of `pageLayout.test.mjs` read `pages.rs` in place of `SidebarPage.tsx`.

use super::page_layout::{
    DOCK_SLACK, PageLayout, PageLayoutInput, clearly_overflows, docked_after, page_layout,
    row_pitch,
};
use super::settle::{ListBand, Slide, seen_sliding, settle_slides, shifted_band, with_overscan};

fn slide(run: bool, landed: bool) -> Slide {
    Slide {
        value: 37.0,
        from: 37.0,
        at: 1000.0,
        until: 1180.0,
        run,
        landed,
    }
}

#[test]
fn a_late_running_slide_is_left_to_land_and_reported() {
    let mut late = slide(true, false);
    assert!(settle_slides([&mut late], 1500.0));
    assert_eq!((late.value, late.until), (37.0, 1180.0));
}

#[test]
fn a_landed_late_slide_is_retired_without_touching_its_value() {
    let mut late = slide(true, false);
    settle_slides([&mut late], 1500.0);
    late.run = false;
    late.landed = true;
    assert!(!settle_slides([&mut late], 1600.0));
    assert_eq!((late.value, late.until), (37.0, 0.0));
}

#[test]
fn a_slide_that_stopped_short_is_put_at_its_place() {
    let mut stopped = slide(false, false);
    assert!(!settle_slides([&mut stopped], 1500.0));
    assert_eq!((stopped.value, stopped.until), (0.0, 0.0));
}

#[test]
fn a_slide_inside_its_deadline_is_left_alone() {
    let mut running = slide(true, false);
    let mut idle = slide(false, false);
    assert!(!settle_slides([&mut running, &mut idle], 1100.0));
    assert_eq!([running.value, idle.value], [37.0, 37.0]);
    assert_eq!([running.until, idle.until], [1180.0, 1180.0]);
}

#[test]
fn one_late_slide_does_not_hold_back_the_others() {
    let mut late = slide(true, false);
    let mut stopped = slide(false, false);
    let mut landed = slide(false, true);
    assert!(settle_slides(
        [&mut late, &mut stopped, &mut landed],
        1500.0
    ));
    assert_eq!([late.value, stopped.value, landed.value], [37.0, 0.0, 37.0]);
    assert_eq!(
        [late.until, stopped.until, landed.until],
        [1180.0, 0.0, 0.0]
    );
}

#[test]
fn a_slide_is_seen_when_its_path_crosses_the_band() {
    let band = Some(ListBand {
        top: 1000.0,
        bottom: 1800.0,
    });
    assert!(seen_sliding(1200.0, 34.0, -37.0, band), "inside");
    assert!(
        !seen_sliding(2400.0, 34.0, -37.0, band),
        "below the band the whole way"
    );
    assert!(
        !seen_sliding(300.0, 34.0, 37.0, band),
        "above the band the whole way"
    );
    assert!(
        seen_sliding(1790.0, 34.0, 37.0, band),
        "leaves through its bottom"
    );
    assert!(
        seen_sliding(1810.0, 34.0, -37.0, band),
        "comes up into the band"
    );
    assert!(
        seen_sliding(980.0, 34.0, -37.0, band),
        "its bottom edge is in the band"
    );
    assert!(
        seen_sliding(5000.0, 34.0, -4000.0, band),
        "passes through the band"
    );
    assert!(
        seen_sliding(5000.0, 34.0, 0.0, None),
        "with no band every slide is seen"
    );
}

#[test]
fn a_band_shifts_and_reaches_one_viewport_past_each_edge() {
    let band = ListBand {
        top: 100.0,
        bottom: 900.0,
    };
    assert_eq!(
        shifted_band(Some(band), 37.0),
        Some(ListBand {
            top: 63.0,
            bottom: 863.0
        })
    );
    assert_eq!(shifted_band(None, 37.0), None);
    assert_eq!(
        with_overscan(1000.0, 800.0),
        ListBand {
            top: 200.0,
            bottom: 2600.0
        }
    );
    assert!(seen_sliding(
        2500.0,
        34.0,
        -37.0,
        Some(with_overscan(1000.0, 800.0))
    ));
    assert!(!seen_sliding(
        2700.0,
        34.0,
        -37.0,
        Some(with_overscan(1000.0, 800.0))
    ));
}

const ROW: f32 = 41.0;

fn grid_height(count: usize) -> f32 {
    count.div_ceil(3) as f32 * ROW
}

fn at(
    tiles: usize,
    previewed: usize,
    dock_room: f32,
    dragging: bool,
    fixed_before_drag: bool,
) -> PageLayout {
    page_layout(PageLayoutInput {
        tiles,
        previewed,
        dock_room,
        grid_height: &grid_height,
        dragging,
        fixed_before_drag,
    })
}

#[test]
fn tiles_that_fit_the_dock_stay_fixed() {
    assert!(at(3, 3, 300.0, false, true).dock_fixed);
    assert!(at(21, 3, 287.0, false, true).dock_fixed);
    assert!(!at(24, 3, 287.0, false, true).dock_fixed);
    assert!(at(0, 3, -10.0, false, true).dock_fixed);
    assert!(at(3, 3, f32::INFINITY, false, true).dock_fixed);
}

#[test]
fn the_dock_choice_is_frozen_for_a_drag() {
    assert!(at(24, 3, 287.0, true, true).dock_fixed);
    assert!(!at(3, 3, 300.0, true, false).dock_fixed);
}

#[test]
fn a_drag_that_previews_more_tiles_than_fit_caps_the_dock() {
    assert!(at(3, 23, 300.0, true, true).capped);
    assert!(!at(3, 21, 300.0, true, true).capped);
    assert!(!at(3, 23, 300.0, false, true).capped);
    assert!(!at(30, 40, 300.0, true, false).capped);
}

#[test]
fn new_tab_docks_under_its_slack_and_undocks_once_room_returns() {
    assert!(docked_after(false, DOCK_SLACK - 1.0, 0.0));
    assert!(!docked_after(false, DOCK_SLACK, 0.0));
    assert!(docked_after(false, 0.0, 0.0));
    assert!(docked_after(true, 0.0, 0.0));
    assert!(docked_after(true, 0.5, 0.0));
    assert!(!docked_after(true, 1.0, 0.0));
    assert!(!docked_after(true, 400.0, 0.0));
}

#[test]
fn a_hidden_growth_counts_as_room() {
    assert!(docked_after(true, 0.0, 54.0));
    assert!(!docked_after(false, 0.0, 54.0));
    assert!(!docked_after(true, 10.0, 54.0));
    assert!(!docked_after(false, 10.0, 54.0));
}

#[test]
fn a_page_starts_docked_only_when_its_rows_clearly_overflow() {
    let height = 600.0;
    let rows_for = |px: f32| (px / row_pitch()).ceil() as usize;
    assert!(clearly_overflows(200, height));
    assert!(clearly_overflows(rows_for(height * 2.0) + 1, height));
    assert!(!clearly_overflows(rows_for(height), height));
    assert!(!clearly_overflows(rows_for(height * 2.0) - 1, height));
    assert!(!clearly_overflows(0, height));
    assert!(!clearly_overflows(500, 0.0));
}

#[test]
fn the_page_guesses_the_dock_once_then_reads_the_free_space_under_the_list() {
    let page = include_str!("pages.rs");
    assert!(page.contains("if !f.dock_guessed {"));
    assert!(page.contains("f.docked = clearly_overflows(content_rows, viewport);"));
    assert!(page.contains("f.docked = docked_after(f.docked, viewport - h, 0.0);"));
    // A reading before the page has a viewport is not applied.
    assert!(page.contains("let Some(viewport) = height else {"));
}
