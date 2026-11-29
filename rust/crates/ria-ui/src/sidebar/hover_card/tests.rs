// Ported from ardia apps/browser/src/components/sidebar/tabCardAddress.test.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// Cases read from apps/browser/src/components/sidebar/hoverPlacement.test.mjs and
// apps/browser/src/state/sidebar/hover.test.mjs.

use ria_state::browser::SidebarSide;
use ria_state::sidebar::{Hover, HoverKind, Target, TargetKind};

use super::address::tab_card_address;
use super::card::{
    CardState, Content, HandBack, PanelState, card_frame, content_for, hand_back, hover_orphaned,
    switched_off,
};
use super::group_panel::{
    EDGE, PanelRow, chosen, current, field_blurred, group_rows, group_tab_ids, matching_rows,
    panel_height, panel_top, query_changed,
};
use super::placeholder::{CardFixture, CardKind, GroupPanelKeys, WINDOW};
use super::summary::away_title;
use crate::sidebar::kit::hover::{HoverCardBox, hover_card_origin};
use crate::sidebar::kit::placeholder::anchor;

const SEARCH: &str = "https://www.google.com/search?q=ardia+browser&hl=en";

#[test]
fn the_card_shows_a_domain_by_default() {
    assert_eq!(tab_card_address(SEARCH, false), "google.com");
}

#[test]
fn a_full_address_shows_the_path_and_query() {
    assert_eq!(
        tab_card_address(SEARCH, true),
        "google.com/search?q=ardia+browser&hl=en"
    );
}

#[test]
fn a_page_without_a_host_keeps_its_full_address() {
    for url in ["file:///Users/me/notes.html", "about:blank"] {
        assert_eq!(tab_card_address(url, false), tab_card_address(url, true));
        assert!(!tab_card_address(url, false).is_empty(), "{url}");
    }
    assert_eq!(
        tab_card_address("file:///Users/me/notes.html", false),
        "/Users/me/notes.html"
    );
}

#[test]
fn a_tab_without_an_address_shows_no_line() {
    assert_eq!(tab_card_address("", false), "");
    assert_eq!(tab_card_address("", true), "");
}

#[test]
fn a_right_sidebar_card_box_is_inset_from_the_right_edge() {
    let mut fixture = CardFixture::seed();
    fixture.side = SidebarSide::Right;
    let frame = card_frame(&fixture, 1200.0);
    assert_eq!(frame.sidebar_edge, 950.0);
    let row = anchor(959.0, 200.0, 232.0, 34.0);
    let HoverCardBox::Right { right, top } = hover_card_origin(&row, frame) else {
        panic!("a right sidebar opens the card leftward");
    };
    assert_eq!(right, 1200.0 - 942.0);
    assert!(top >= 8.0);
}

fn hover(kind: HoverKind, id: &str) -> Hover {
    Hover {
        kind,
        id: id.into(),
        window_id: WINDOW.into(),
        anchor: anchor(9.0, 52.0, 232.0, 34.0),
    }
}

#[test]
fn a_gone_target_is_an_orphan() {
    let f = CardFixture::seed();
    assert!(!hover_orphaned(&f, &hover(HoverKind::Tab, "t-docs")));
    assert!(hover_orphaned(&f, &hover(HoverKind::Tab, "t-gone")));
    assert!(!hover_orphaned(&f, &hover(HoverKind::Group, "g-trip")));
    assert!(hover_orphaned(&f, &hover(HoverKind::Group, "g-gone")));
    assert!(!hover_orphaned(&f, &hover(HoverKind::Folder, "f-reading")));
    assert!(hover_orphaned(&f, &hover(HoverKind::Folder, "f-gone")));
}

#[test]
fn with_cards_off_a_group_or_a_player_tab_still_opens_a_card() {
    let mut f = CardFixture::seed();
    f.hover_cards = false;
    assert!(switched_off(&f, &hover(HoverKind::Tab, "t-video")));
    assert!(!switched_off(&f, &hover(HoverKind::Group, "g-trip")));
    assert!(switched_off(&f, &hover(HoverKind::Folder, "f-reading")));
    f.players.insert("t-video".into());
    assert!(!switched_off(&f, &hover(HoverKind::Tab, "t-video")));
    f.hover_cards = true;
    assert!(!switched_off(&f, &hover(HoverKind::Folder, "f-reading")));
}

#[test]
fn the_kind_chooses_the_content() {
    let target = |kind, id: &str| Target {
        kind,
        id: id.into(),
    };
    assert_eq!(
        content_for(&target(TargetKind::Tab, "t")),
        Content::Tab("t".into())
    );
    assert_eq!(
        content_for(&target(TargetKind::Folder, "f")),
        Content::Folder("f".into())
    );
    assert_eq!(
        content_for(&target(TargetKind::Group, "g")),
        Content::Group("g".into())
    );
    assert_eq!(
        content_for(&target(TargetKind::Live, "l")),
        Content::Tab("l".into())
    );
}

#[test]
fn the_group_panel_stays_inside_the_window() {
    let height = panel_height(9);
    assert_eq!(panel_top(100.0, 800.0, height), 100.0);
    assert_eq!(panel_top(700.0, 800.0, height), 800.0 - height - EDGE);
    assert_eq!(panel_top(-20.0, 800.0, height), EDGE);
    assert!(panel_height(0) == panel_height(1) && panel_height(7) == panel_height(20));
}

#[test]
fn only_a_tab_away_from_its_pin_has_an_away_title() {
    let f = CardFixture::seed();
    let tab = |id: &str| f.tabs.iter().find(|t| t.id == id).unwrap().clone();
    let away = away_title(&tab("t-away")).expect("the tab left its pinned page");
    assert_eq!(away.pinned.as_deref(), Some("Mail"));
    assert_eq!(away.page, "Quarterly report draft");
    assert!(away_title(&tab("t-docs")).is_none());
}

#[test]
fn the_walk_keeps_nested_groups_and_each_tab_once() {
    let f = CardFixture::seed();
    let ids = group_tab_ids(&f.groups, "g-trip");
    assert_eq!(ids.len(), 9);
    assert_eq!(
        ids[..6],
        (0..6).map(|i| format!("t-trip-{i}")).collect::<Vec<_>>()[..]
    );
    assert_eq!(ids[6..], ["t-trip-6", "t-trip-7", "t-trip-8"]);
    assert!(group_tab_ids(&f.groups, "g-empty").is_empty());
    assert!(group_tab_ids(&f.groups, "g-gone").is_empty());
}

#[test]
fn the_rows_show_the_newest_use_first() {
    let f = CardFixture::seed();
    let used: Vec<f64> = group_rows(&f, "g-trip", WINDOW)
        .iter()
        .map(|r| r.used_at)
        .collect();
    assert_eq!(used.len(), 9);
    assert!(used.windows(2).all(|w| w[0] >= w[1]));
    let first = &group_rows(&f, "g-trip", WINDOW)[0];
    assert_eq!(first.title, "Hiking trails of São Miguel");
}

fn row(id: &str, title: &str, url: &str) -> PanelRow {
    PanelRow {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        used_at: 0.0,
        favicon: None,
        icon: None,
        profile_id: "default".into(),
    }
}

#[test]
fn a_title_match_beats_a_host_match_beats_a_url_match() {
    let rows = vec![
        row("url", "Page", "https://x.example.com/ferry"),
        row("host", "Page", "https://ferry.com/"),
        row("title", "Ferry", "https://x.example.com/"),
    ];
    let ids: Vec<String> = matching_rows("ferry", rows)
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, ["title", "host", "url"]);
}

#[test]
fn equal_scores_keep_their_order_and_misses_drop() {
    let rows = vec![
        row("a", "Notes", "https://a.example.com/"),
        row("b", "Notes", "https://b.example.com/"),
        row("c", "Other", "https://c.example.com/"),
    ];
    let ids: Vec<String> = matching_rows(" Notes ", rows.clone())
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, ["a", "b"]);
    assert_eq!(matching_rows("   ", rows.clone()), rows);
}

#[test]
fn the_selection_shows_inside_the_rows() {
    let mut panel = PanelState::default();
    assert_eq!(current(&panel, 9), 0);
    panel.selected = 3;
    assert_eq!(current(&panel, 9), 3);
    assert_eq!(current(&panel, 2), 1);
    assert_eq!(current(&panel, 0), 0);
}

#[test]
fn a_new_query_selects_the_first_row_again() {
    let mut st = CardState::seeded(CardKind::Group);
    st.panel.selected = 3;
    query_changed(&mut st, "tri");
    assert_eq!(st.panel.selected, 0);
}

#[test]
fn a_press_opens_the_pressed_row_and_enter_the_selected_one() {
    let mut st = CardState::seeded(CardKind::Group);
    st.panel.selected = 4;
    let rows = group_rows(&st.fixture, "g-trip", WINDOW);
    assert_eq!(
        chosen(&st, "g-trip", "", Some(1)).as_deref(),
        Some(rows[1].id.as_str())
    );
    assert_eq!(
        chosen(&st, "g-trip", "", None).as_deref(),
        Some(rows[4].id.as_str())
    );
    let packing = rows
        .iter()
        .find(|r| r.title == "Packing list")
        .unwrap()
        .id
        .clone();
    assert_eq!(chosen(&st, "g-trip", "packing", None), Some(packing));
    assert_eq!(chosen(&st, "g-gone", "", None), None);
}

#[test]
fn a_hand_back_to_the_page_and_a_blur_drop_the_saved_responder() {
    let mut st = CardState::seeded(CardKind::Group);
    st.panel.focused = true;
    st.panel.origin = st.fixture.save_key_responder(WINDOW);
    hand_back(&mut st, HandBack::Page);
    assert!(!st.panel.focused && st.panel.origin.is_none());
    assert_eq!(
        st.fixture.log,
        [
            "save key responder w1",
            "discard key responder 1",
            "return focus to page w1",
        ]
    );

    st.panel.focused = true;
    st.panel.origin = st.fixture.save_key_responder(WINDOW);
    field_blurred(&mut st);
    assert!(!st.panel.focused && st.panel.origin.is_none());
    assert_eq!(
        st.fixture.log[3..],
        ["save key responder w1", "discard key responder 2"]
    );
    hand_back(&mut st, HandBack::Page);
    assert_eq!(st.fixture.log.len(), 5);
}
