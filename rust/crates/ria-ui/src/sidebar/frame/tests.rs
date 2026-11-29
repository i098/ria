// Ported from ardia apps/browser/src/components/sidebar/resizeDrag.test.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The tests of the sidebar frame, ported from `resizeDrag.test.mjs`, `selectedRow.test.mjs`,
//! `revealScroll.test.mjs` and `sidebarHeader.test.mjs`.
//!
//! Changes from Ardia: the Ardia tests that match the source text of a `.tsx` file (`pageClipStack.test.mjs`
//! and the text checks of `selectedRow.test.mjs`) have no Rust form; the behaviour they guard is tested here
//! through the state it comes from.

use ria_state::shared::window_layout::PAGE_FRAME;

use super::frame::{HeaderMode, SidebarFixture, SidebarGeometrySource, sidebar_fixture};
use super::pill::{PillTab, PillTracker, REVEAL_SETTLE_MS};
use super::resize::{
    Release, ResizeBounds, ResizeGesture, clamp_width, grabbed_width, rubber_band, unstretch,
};
use super::reveal::{RevealTabs, reveal_scroll_for};
use super::selected_row::{Away, RevealSpot, RowSpot, locate_tab, row_away, visible_span};
use crate::sidebar::kit::geometry::{
    ARC_LIGHTS_CENTER, LIGHTS_CENTER, first_row_top_of, list_top_gap, sidebar_header_of,
    sidebar_header_with_field, toolbar_lights_center,
};
use crate::sidebar::list::page_layout::GLOW_ROOM;
use crate::ui::theme::layout;

const BOUNDS: ResizeBounds = ResizeBounds {
    min: 160.0,
    max: 400.0,
};

/// `sidebarDrag` (`resizeDrag.test.mjs:9-28`): a left sidebar saved at 190, with what it showed and committed.
#[derive(Default)]
struct Drag {
    gesture: ResizeGesture,
    shown: Vec<f32>,
    commits: Vec<(f32, bool)>,
}

impl Drag {
    fn press(&mut self, from_edge: f32) {
        let w = self.gesture.press(BOUNDS, 1.0, 190.0, from_edge);
        self.shown.push(w);
    }

    fn move_by(&mut self, dx: f32) {
        let w = self.gesture.move_by(BOUNDS, 1.0, dx);
        self.shown.push(w);
    }

    fn release(&mut self, dx: f32) -> Release {
        let r = self.gesture.release(BOUNDS, 1.0, dx);
        match r {
            Release::Commit { width, dragged } => self.commits.push((width, dragged)),
            Release::Spring { from, .. } => self.shown.push(from),
        }
        r
    }

    fn last(&self) -> f32 {
        *self.shown.last().unwrap()
    }
}

#[test]
fn a_grab_off_the_edge_starts_the_drag_from_where_the_pointer_is() {
    assert_eq!(grabbed_width(190.0, 1.0, -2.0), 188.0);
    assert_eq!(grabbed_width(190.0, 1.0, 3.0), 193.0);
    assert_eq!(grabbed_width(190.0, -1.0, 3.0), 187.0);
    assert_eq!(grabbed_width(190.0, -1.0, -2.0), 192.0);
}

#[test]
fn a_left_sidebar_grabbed_inside_its_edge_ends_with_its_edge_under_the_pointer() {
    let start = unstretch(grabbed_width(190.0, 1.0, -2.0), BOUNDS);
    assert_eq!(rubber_band(start + 72.0, BOUNDS), 188.0 + 72.0);
}

#[test]
fn grabbed_again_while_it_springs_back_the_edge_jumps_to_the_pointer() {
    let mut drag = Drag::default();
    drag.press(0.0);
    drag.move_by(300.0);
    assert!(matches!(
        drag.release(300.0),
        Release::Spring { to: 400.0, .. }
    ));
    let springing = drag.last();
    assert!(springing > 400.0);
    drag.press(-2.0);
    assert!((drag.last() - (springing - 2.0)).abs() < 1e-3);
}

#[test]
fn a_press_and_release_with_no_movement_commits_as_a_click() {
    let mut drag = Drag::default();
    drag.press(-2.0);
    drag.release(0.0);
    drag.press(-2.0);
    drag.release(0.0);
    drag.press(-2.0);
    drag.move_by(30.0);
    drag.move_by(0.0);
    drag.release(0.0);
    drag.press(0.0);
    drag.move_by(40.0);
    drag.release(40.0);
    assert_eq!(
        drag.commits,
        [(190.0, false), (190.0, false), (188.0, true), (230.0, true)]
    );
}

#[test]
fn a_press_off_the_edge_leaves_the_edge_until_the_pointer_moves() {
    let mut drag = Drag::default();
    drag.press(-2.0);
    assert_eq!(drag.last(), 190.0);
    drag.move_by(1.0);
    assert_eq!(drag.last(), 189.0);
}

#[test]
fn past_min_and_max_the_width_stretches_and_settles_back_inside() {
    let over = rubber_band(450.0, BOUNDS);
    assert!(over > 400.0 && over < 450.0);
    let under = rubber_band(100.0, BOUNDS);
    assert!(under < 160.0 && under > 100.0);
    assert!((unstretch(over, BOUNDS) - 450.0).abs() < 1e-2);
    assert_eq!(clamp_width(450.0, BOUNDS), 400.0);
    assert_eq!(clamp_width(100.0, BOUNDS), 160.0);
}

#[test]
fn a_double_click_on_the_handle_restores_the_default_width_and_a_drag_saves_its_width() {
    let mut f = sidebar_fixture(None);
    f.resize(Some(rune::Phase::Down), 0.0, 0.0, 1);
    f.resize(Some(rune::Phase::Move), 0.0, 50.0, 1);
    assert_eq!(
        f.gesture.live(),
        Some(240.0),
        "the width follows the pointer during the drag"
    );
    f.resize(Some(rune::Phase::Up), 0.0, 50.0, 1);
    assert_eq!((f.saved_width, f.gesture.live()), (240.0, None));
    assert_eq!(f.log, ["Resize sidebar to 240"]);
    f.resize(Some(rune::Phase::Down), 0.0, 0.0, 2);
    assert_eq!(f.saved_width, 190.0);
}

#[test]
fn a_release_past_max_saves_the_max() {
    let mut f = sidebar_fixture(None);
    f.resize(Some(rune::Phase::Down), 0.0, 0.0, 1);
    f.resize(Some(rune::Phase::Up), 0.0, 2000.0, 1);
    assert_eq!(f.saved_width, f.gesture.live().unwrap_or(f.saved_width));
    assert!(f.saved_width <= 400.0);
}

fn row(y: f32) -> Option<RowSpot> {
    Some(RowSpot { y, height: 34.0 })
}

#[test]
fn the_pill_points_down_only_once_the_selected_row_is_wholly_below_the_list() {
    assert_eq!(row_away(row(600.0), 0.0, 500.0, 0.0), Some(Away::Below));
    assert_eq!(row_away(row(500.0), 0.0, 500.0, 0.0), Some(Away::Below));
    assert_eq!(row_away(row(480.0), 0.0, 500.0, 0.0), None);
    assert_eq!(row_away(row(200.0), 0.0, 500.0, 0.0), None);
}

#[test]
fn the_pill_points_up_once_the_selected_row_is_wholly_above_the_visible_top() {
    let scrolled = 400.0;
    let top = visible_span(scrolled, 500.0, 0.0).0;
    assert_eq!(top, scrolled + GLOW_ROOM);
    assert_eq!(
        row_away(row(top - 34.0), scrolled, 500.0, 0.0),
        Some(Away::Above)
    );
    assert_eq!(row_away(row(top - 20.0), scrolled, 500.0, 0.0), None);
    assert_eq!(row_away(row(0.0), 0.0, 500.0, 0.0), None);
    let lifted = visible_span(scrolled, 500.0, 3.0).0;
    assert_eq!(lifted, scrolled + GLOW_ROOM - 3.0);
    assert_eq!(
        row_away(row(lifted - 32.0), scrolled, 500.0, 3.0),
        None,
        "a row still peeking under the lifted line shows no pill"
    );
    assert_eq!(
        row_away(row(lifted - 34.0), scrolled, 500.0, 3.0),
        Some(Away::Above)
    );
}

#[test]
fn no_pill_without_a_selected_row_or_before_the_list_is_laid_out() {
    assert_eq!(row_away(None, 0.0, 500.0, 0.0), None);
    assert_eq!(row_away(row(900.0), 0.0, 0.0, 0.0), None);
}

fn tab(id: &str) -> PillTab {
    PillTab {
        id: id.into(),
        ..PillTab::default()
    }
}

#[test]
fn the_tracker_hands_the_pill_the_selected_tab_only_while_its_row_is_out_of_view() {
    let mut tracker = PillTracker::default();
    let a = tab("a");
    assert_eq!(
        tracker.judge(0.0, Some(&a), None),
        None,
        "in view at the top"
    );
    let away = tracker.judge(10.0, Some(&a), Some(Away::Above)).unwrap();
    assert_eq!((away.side, away.tab.id.as_str()), (Away::Above, "a"));
    assert_eq!(tracker.judge(20.0, Some(&a), None), None);
    assert_eq!(
        tracker.judge(30.0, None, Some(Away::Above)),
        None,
        "no selected tab"
    );
}

#[test]
fn the_tracker_keeps_quiet_after_a_switch_so_the_reveal_lands_first() {
    let mut tracker = PillTracker::default();
    let (a, b) = (tab("a"), tab("b"));
    assert!(tracker.judge(0.0, Some(&a), Some(Away::Below)).is_some());
    assert_eq!(tracker.judge(100.0, Some(&b), Some(Away::Below)), None);
    assert_eq!(
        tracker.judge(100.0 + REVEAL_SETTLE_MS - 1.0, Some(&b), Some(Away::Below)),
        None
    );
    assert!(
        tracker
            .judge(100.0 + REVEAL_SETTLE_MS, Some(&b), Some(Away::Below))
            .is_some()
    );
}

/// A geometry source whose rows measure only from `measured` on.
struct Rows {
    spot: Option<RevealSpot>,
    measured: Vec<(&'static str, RowSpot)>,
}

impl SidebarGeometrySource for Rows {
    fn header_frame(&self) -> f32 {
        0.0
    }
    fn footer_frame(&self) -> f32 {
        0.0
    }
    fn indicator_x(&self) -> f32 {
        0.0
    }
    fn profile_dot_frames(&self) -> Vec<[f32; 4]> {
        Vec::new()
    }
    fn reveal_spot(&self, _window: &str, _tab: &str) -> Option<RevealSpot> {
        self.spot.clone()
    }
    fn measure_row(&self, _window: &str, key: &str) -> Option<RowSpot> {
        self.measured
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, r)| *r)
    }
}

#[test]
fn a_tab_is_located_from_its_span_or_the_first_of_its_rows_that_measures() {
    let span = Rows {
        spot: Some(RevealSpot::Span {
            region: 100.0,
            top: 40.0,
            height: 34.0,
        }),
        measured: Vec::new(),
    };
    let at = locate_tab(&span, "w", "t").unwrap();
    assert_eq!(at.height, 34.0);
    assert!(
        at.y > 140.0,
        "the span sits under the glow room and the scroll edge"
    );
    let keys = Rows {
        spot: Some(RevealSpot::Keys(vec!["folded".into(), "row".into()])),
        measured: vec![(
            "row",
            RowSpot {
                y: 300.0,
                height: 34.0,
            },
        )],
    };
    assert_eq!(
        locate_tab(&keys, "w", "t"),
        Some(RowSpot {
            y: 300.0,
            height: 34.0
        })
    );
    let none = Rows {
        spot: Some(RevealSpot::Keys(vec!["folded".into()])),
        measured: Vec::new(),
    };
    assert_eq!(
        locate_tab(&none, "w", "t"),
        None,
        "a row that does not measure gives no pill"
    );
}

fn far(_: &str) -> Option<RowSpot> {
    Some(RowSpot {
        y: 1500.0,
        height: 34.0,
    })
}

#[test]
fn opening_a_tab_whose_row_is_out_of_view_scrolls_once_without_animation() {
    let mut reveal = RevealTabs::default();
    assert!(reveal.target(None, Some("new"), false));
    let scroll = reveal.reveal(300.0, 0.0, 0.0, far, false).unwrap();
    assert!(!scroll.animated);
    assert!(!reveal.pending());
    assert_eq!(
        reveal.reveal(300.0, 0.0, 0.0, far, false),
        None,
        "no glide follows"
    );
}

#[test]
fn switching_to_a_tab_whose_row_is_out_of_view_scrolls_once_without_animation() {
    let mut reveal = RevealTabs::default();
    reveal.target(Some("t45"), None, false);
    let scroll = reveal.reveal(300.0, 0.0, 0.0, far, false).unwrap();
    assert!(!scroll.animated);
    assert_eq!(
        scroll.y,
        1500.0 + 34.0 - 300.0 + super::reveal::REVEAL_ROW_MARGIN
    );
}

#[test]
fn the_pill_press_is_one_animated_scroll_and_reduce_motion_jumps() {
    let mut reveal = RevealTabs::default();
    reveal.target(Some("t45"), None, true);
    assert!(reveal.reveal(300.0, 0.0, 0.0, far, false).unwrap().animated);
    reveal.target(Some("t45"), None, true);
    assert!(!reveal.reveal(300.0, 0.0, 0.0, far, true).unwrap().animated);
}

#[test]
fn a_row_already_in_view_needs_no_scroll() {
    assert_eq!(
        reveal_scroll_for(
            RowSpot {
                y: 120.0,
                height: 32.0
            },
            0.0,
            300.0,
            0.0,
            false
        ),
        None
    );
}

#[test]
fn a_new_target_before_the_frame_asks_for_one_frame_and_reveals_the_selected_tab() {
    let mut reveal = RevealTabs::default();
    assert!(reveal.target(None, Some("opened"), false));
    assert!(
        !reveal.target(Some("switched"), None, false),
        "one frame for both targets"
    );
    let asked = std::cell::RefCell::new(Vec::new());
    reveal.reveal(
        300.0,
        0.0,
        0.0,
        |id| {
            asked.borrow_mut().push(id.to_owned());
            None
        },
        false,
    );
    assert_eq!(*asked.borrow(), ["switched"]);
}

#[test]
fn before_the_page_has_a_viewport_the_targets_wait() {
    let mut reveal = RevealTabs::default();
    reveal.target(Some("t"), None, false);
    assert_eq!(reveal.reveal(0.0, 0.0, 0.0, far, false), None);
    assert!(reveal.schedule(), "the layout asks for the frame again");
    assert!(reveal.reveal(300.0, 0.0, 0.0, far, false).is_some());
}

fn header(case: &str, compact: bool, frame: f32) -> f32 {
    let mut f: SidebarFixture = sidebar_fixture(Some(case));
    f.settings.compact = compact;
    f.settings.page_frame = frame;
    f.header_frame()
}

#[test]
fn with_the_lights_at_their_default_place_the_header_keeps_the_layout_numbers() {
    let lights_y = LIGHTS_CENTER[1];
    assert_eq!(
        sidebar_header_of(false, lights_y, false),
        layout::SIDEBAR_HEADER
    );
    assert_eq!(first_row_top_of(false, lights_y, false), layout::PINNED_TOP);
    assert_eq!(
        header("", false, PAGE_FRAME.default as f32),
        layout::SIDEBAR_HEADER
    );
}

#[test]
fn compact_and_borderless_frames_lift_the_header_with_the_lights() {
    let lift = |compact, frame| layout::SIDEBAR_HEADER - header("", compact, frame);
    assert_eq!(lift(false, PAGE_FRAME.default as f32), 0.0);
    assert_eq!(lift(true, PAGE_FRAME.default as f32), 7.0);
    assert_eq!(lift(false, 0.0), 9.0);
    assert_eq!(lift(true, 0.0), 16.0);
}

#[test]
fn the_first_row_sits_as_far_below_the_lights_for_every_toolbar_and_frame() {
    let gap = |compact, frame| {
        let lights_y = toolbar_lights_center(compact, frame)[1];
        first_row_top_of(false, lights_y, false) - lights_y
    };
    let spacing = gap(false, PAGE_FRAME.default as f32);
    assert_eq!(spacing, layout::PINNED_TOP - LIGHTS_CENTER[1]);
    for compact in [false, true] {
        for frame in PAGE_FRAME.min as i32..=PAGE_FRAME.max as i32 {
            assert_eq!(
                gap(compact, frame as f32),
                spacing,
                "compact {compact}, frame {frame}"
            );
        }
    }
}

#[test]
fn the_list_starts_the_same_gap_under_the_header() {
    for (compact, frame) in [(false, 9.0), (true, 9.0), (false, 0.0), (true, 0.0)] {
        let lights_y = toolbar_lights_center(compact, frame)[1];
        assert_eq!(
            first_row_top_of(false, lights_y, false) - sidebar_header_of(false, lights_y, false),
            list_top_gap(false)
        );
    }
}

#[test]
fn with_the_address_bar_in_the_sidebar_the_header_does_not_follow_the_toolbar() {
    for (compact, frame) in [(false, 9.0), (true, 9.0), (false, 0.0), (true, 0.0)] {
        assert_eq!(
            header("field-top", compact, frame),
            sidebar_header_with_field()
        );
        let lights_y = toolbar_lights_center(compact, frame)[1];
        assert_eq!(
            first_row_top_of(true, lights_y, true),
            sidebar_header_with_field() + 6.0
        );
    }
    assert_eq!(ARC_LIGHTS_CENTER[1], 24.0);
}

#[test]
fn a_collapsed_header_is_as_high_as_the_page_frame_and_at_least_six_points() {
    assert_eq!(header("collapsed", false, 9.0), 9.0);
    assert_eq!(header("collapsed", false, 0.0), 6.0);
    assert_eq!(
        sidebar_fixture(Some("collapsed")).header,
        HeaderMode::Collapsed
    );
}

#[test]
fn the_footer_holds_the_dots_and_the_bottom_field() {
    let plain = sidebar_fixture(None).footer_frame();
    assert!(plain > 0.0, "the dots show by default");
    assert_eq!(sidebar_fixture(Some("no-dots")).footer_frame(), 0.0);
    assert!(sidebar_fixture(Some("field-bottom")).footer_frame() > plain);
}
