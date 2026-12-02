// Ria original, no Ardia source.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Tests of the algorithms of the kit: the geometry, the scroll edge, the aim of the pointer, the place of the
//! hover card, the colours of a group and the version of a row surface. They port the Ardia tests of the same
//! names (`sidebarHeader`, `liveFolderHeader`, `ScrollEdge`, `scrollEdgeOnNeed`, `groupColors`, `hoverPlacement`).

use ria_state::browser::SidebarSide;
use ria_state::kernel::Number;
use ria_state::sidebar::Anchor;
use rune::Color;

use super::geometry::{
    ARC_LIGHTS_CENTER, LIVE_FOLDER_BOX_PAD, LIVE_FOLDER_HEADER_MARGIN, first_row_top_of,
    sidebar_header_of, sidebar_header_with_field, toolbar_lights_center,
};
use super::hover::{
    CardReach, HoverCardAt, HoverCardBox, HoverCardFrame, Point, Rect, card_reach, hover_card_at,
    hover_card_box, sidebar_edge_of,
};
use super::placeholder::{Mode, fixture_theme};
use super::press::title_tooltip;
use super::row::{RowSurface, row_surface_version};
use super::scroll_edge::{ScrollEdge, ScrollSpan, hidden_below, scrolled_past_top};
use super::tokens::{GroupColor, group_surface, group_tint, sidebar_tokens};

fn anchor(x: f64, y: f64, width: f64, height: f64) -> Anchor {
    Anchor {
        x: Number(x),
        y: Number(y),
        width: Number(width),
        height: Number(height),
    }
}

#[test]
fn header_and_first_row_lift_with_the_lights() {
    let lift = |compact, frame| {
        46.0 - sidebar_header_of(false, toolbar_lights_center(compact, frame)[1], false)
    };
    assert_eq!(lift(false, 9.0), 0.0);
    assert_eq!(lift(true, 9.0), 7.0);
    assert_eq!(lift(false, 0.0), 9.0);
    assert_eq!(lift(true, 0.0), 16.0);
    assert_eq!(
        first_row_top_of(false, toolbar_lights_center(true, 0.0)[1], false),
        54.0 - 16.0
    );
    assert_eq!(
        first_row_top_of(true, ARC_LIGHTS_CENTER[1], true),
        sidebar_header_with_field() + 6.0
    );
}

#[test]
fn live_folder_header_margin_cancels_the_box_pad() {
    assert_eq!(LIVE_FOLDER_BOX_PAD + LIVE_FOLDER_HEADER_MARGIN, 0.0);
}

#[test]
fn scrolled_past_top_ignores_float_noise() {
    for offset in [0.0, -0.0, 2e-7, -3.0, 0.25, 0.49] {
        assert!(!scrolled_past_top(offset), "{offset}");
    }
    for offset in [0.5, 1.0, 40.0] {
        assert!(scrolled_past_top(offset), "{offset}");
    }
}

#[test]
fn hidden_below_needs_a_laid_out_list_and_more_than_a_point() {
    let span = |offset, viewport, content| ScrollSpan {
        offset,
        viewport,
        content,
    };
    assert!(hidden_below(span(0.0, 500.0, 1200.0)));
    assert!(!hidden_below(span(700.0, 500.0, 1200.0)));
    assert!(!hidden_below(span(699.0, 500.0, 1200.0)));
    assert!(!hidden_below(span(0.0, 500.0, 500.0)));
    assert!(!hidden_below(span(0.0, 0.0, 1200.0)));
}

#[test]
fn scroll_edge_marks_the_first_show_once() {
    let heard = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut edge = ScrollEdge::new();
    let counter = std::rc::Rc::clone(&heard);
    edge.on_seen(move || counter.set(counter.get() + 1));
    edge.follow(0.0);
    assert!(!edge.seen());
    edge.follow(120.0);
    edge.follow(0.0);
    edge.follow(200.0);
    assert!(edge.seen());
    assert_eq!(heard.get(), 1);
    let mut below = ScrollEdge::new();
    below.measure(ScrollSpan {
        offset: 0.0,
        viewport: 600.0,
        content: 400.0,
    });
    assert!(!below.seen());
    below.measure(ScrollSpan {
        offset: 0.0,
        viewport: 600.0,
        content: 2000.0,
    });
    assert!(below.seen());
}

#[test]
fn hover_card_places_beside_the_sidebar_on_both_sides() {
    let left = HoverCardFrame {
        side: SidebarSide::Left,
        window_width: 1200.0,
        sidebar_edge: 250.0,
    };
    let right = HoverCardFrame {
        side: SidebarSide::Right,
        window_width: 1200.0,
        sidebar_edge: 950.0,
    };
    let row = anchor(9.0, 120.0, 232.0, 34.0);
    let at = hover_card_at(&row, left);
    assert_eq!(at.x, 258.0);
    assert_eq!(at.top, 120.0 + 17.0 - 10.0 - 9.0);
    let row = anchor(959.0, 120.0, 232.0, 34.0);
    assert_eq!(hover_card_at(&row, right).x, 942.0);
    assert_eq!(hover_card_at(&anchor(9.0, 0.0, 232.0, 34.0), left).top, 8.0);
    assert_eq!(
        hover_card_box(
            HoverCardAt {
                x: 258.0,
                top: 60.0
            },
            left
        ),
        HoverCardBox::Left {
            left: 258.0,
            top: 60.0
        }
    );
    assert_eq!(
        hover_card_box(
            HoverCardAt {
                x: 900.0,
                top: 60.0
            },
            right
        ),
        HoverCardBox::Right {
            right: 300.0,
            top: 60.0
        }
    );
}

#[test]
fn sidebar_edge_follows_the_floating_panel() {
    assert_eq!(
        sidebar_edge_of(SidebarSide::Left, 1200.0, 250.0, None),
        250.0
    );
    assert_eq!(
        sidebar_edge_of(SidebarSide::Right, 1200.0, 250.0, None),
        950.0
    );
    assert_eq!(
        sidebar_edge_of(SidebarSide::Left, 1200.0, 250.0, Some([0.0, 255.0])),
        255.0
    );
    assert_eq!(
        sidebar_edge_of(SidebarSide::Right, 1200.0, 250.0, Some([945.0, 1200.0])),
        945.0
    );
}

#[test]
fn pointer_aim_is_covered_aiming_or_away() {
    let card = Rect {
        x: 258.0,
        y: 88.0,
        width: 280.0,
        height: 120.0,
    };
    let from = Point { x: 100.0, y: 140.0 };
    assert_eq!(
        card_reach(card, Some(from), Point { x: 300.0, y: 100.0 }),
        CardReach::Covered
    );
    assert_eq!(
        card_reach(card, Some(from), Point { x: 200.0, y: 142.0 }),
        CardReach::Aiming
    );
    assert_eq!(
        card_reach(card, Some(from), Point { x: 200.0, y: 400.0 }),
        CardReach::Away
    );
    assert_eq!(
        card_reach(card, None, Point { x: 200.0, y: 142.0 }),
        CardReach::Away
    );
}

#[test]
fn group_tints_are_set_and_none_has_no_box() {
    let tokens = sidebar_tokens(true, false);
    for color in [
        GroupColor::Grey,
        GroupColor::Blue,
        GroupColor::Red,
        GroupColor::Yellow,
        GroupColor::Green,
        GroupColor::Pink,
        GroupColor::Purple,
        GroupColor::Cyan,
        GroupColor::Orange,
    ] {
        assert!(group_tint(Some(color)).is_some());
        assert_ne!(group_surface(Some(color), &tokens).fill, Color::TRANSPARENT);
    }
    assert!(group_tint(None).is_none());
}

#[test]
fn row_surface_version_changes_with_the_look_only() {
    let theme = fixture_theme(Mode::Dark);
    let glow = super::row_look::SidebarRowLook::default().selected_glow(&theme);
    let base = RowSurface::default();
    let same = row_surface_version(&theme, &glow, &RowSurface::default());
    assert_eq!(row_surface_version(&theme, &glow, &base), same);
    assert_ne!(
        row_surface_version(
            &theme,
            &glow,
            &RowSurface {
                selected: true,
                ..base
            }
        ),
        same
    );
    assert_ne!(
        row_surface_version(
            &theme,
            &glow,
            &RowSurface {
                fill: Color {
                    r: 0.5,
                    g: 0.5,
                    b: 0.5,
                    a: 1.0
                },
                ..base
            }
        ),
        same
    );
}

#[test]
fn tooltip_joins_title_and_host() {
    assert_eq!(title_tooltip("T", "h"), "T\nh");
    assert_eq!(title_tooltip("T", ""), "T");
}
