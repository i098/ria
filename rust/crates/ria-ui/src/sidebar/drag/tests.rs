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

// The drag engine, ported from apps/browser/src/components/sidebar/drag*.test.mjs at 551d3c13c. The store is
// `SampleStore`, so a test asserts the drop that the drag resolves and what it asks the store to do, not the
// browser store after it.
mod engine {
    use std::rc::Rc;

    use ria_state::drag::{Drop, SplitDropSide};
    use ria_state::sidebar::SplitHalfMarkSide;

    use super::super::geometry::Shape;
    use super::super::gesture::{
        DragGesture, DragGestureTarget, TAB_CLICK_SLOP, leaves_click_slop,
    };
    use super::super::items::{DragItems, ItemMap};
    use super::super::model::{
        Applied, DragHome, DragNote, EntryKind, FOLDER_HOLD_MS, Frame, HopBy, Item, ItemSpec, Kind,
        SampleStore, Section, TailPlace, entry_key, tail_key,
    };
    use super::super::profiles::{EDGE_HOLD_MS, Edge, PROFILE_HOLD_MS};
    use super::super::test_scene::*;

    // dragGesture.test.mjs

    #[derive(Default)]
    struct Calls(Vec<String>);

    impl DragGestureTarget for Calls {
        fn begin(&mut self, x: f32, y: f32) {
            self.0.push(format!("begin {x},{y}"));
        }
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push(format!("move {x},{y}"));
        }
        fn end(&mut self, commit: bool) {
            self.0.push(format!("end {commit}"));
        }
    }

    #[test]
    fn a_press_inside_the_click_slop_stays_a_click() {
        let g = DragGesture::new(true);
        for d in 0..=TAB_CLICK_SLOP as i32 {
            assert!(!g.should_set(d as f32, 0.0), "{d} pt across");
            assert!(!g.should_set(0.0, -d as f32), "{d} pt up");
        }
        assert!(
            !g.should_set(7.0, 7.0),
            "7 pt diagonally is under 10 pt of travel"
        );
    }

    #[test]
    fn past_the_click_slop_the_drag_starts_at_the_press_and_ends_on_release() {
        let mut g = DragGesture::new(true);
        let mut calls = Calls::default();
        assert!(g.should_set(TAB_CLICK_SLOP + 1.0, 0.0));
        assert!(g.should_set(8.0, 8.0));
        g.down(40.0, 120.0);
        g.moved(&mut calls, 41.0, 121.0, 1.0, 1.0);
        g.moved(&mut calls, 44.0, 150.0, 4.0, 30.0);
        g.up(&mut calls, false);
        g.down(40.0, 120.0);
        g.moved(&mut calls, 40.0, 140.0, 0.0, 20.0);
        g.up(&mut calls, true);
        g.down(40.0, 120.0);
        g.up(&mut calls, false);
        assert_eq!(
            calls.0,
            [
                "begin 40,120",
                "move 44,150",
                "end true",
                "begin 40,120",
                "move 40,140",
                "end false"
            ]
        );
    }

    #[test]
    fn a_tail_never_starts_a_drag() {
        let mut g = DragGesture::new(false);
        let mut calls = Calls::default();
        assert!(!g.should_set(0.0, 200.0));
        g.down(0.0, 0.0);
        g.moved(&mut calls, 0.0, 200.0, 0.0, 200.0);
        g.up(&mut calls, false);
        assert!(calls.0.is_empty());
    }

    #[test]
    fn the_click_slop_is_the_one_distance() {
        assert!(!leaves_click_slop(TAB_CLICK_SLOP, 0.0));
        assert!(!leaves_click_slop(6.0, 8.0));
        assert!(leaves_click_slop(6.0, 8.1));
    }

    // dragItems.test.mjs and dragPageHook.test.mjs

    fn bare(key: &str) -> Rc<Item> {
        Rc::new(Item::new(
            key,
            ItemSpec::new(Kind::Row, Section::List, &[key]),
            12.0,
        ))
    }

    #[test]
    fn a_page_gives_its_items_only_while_it_is_live() {
        let map = ItemMap::default();
        let mut page = DragItems::new(map.clone(), false);
        let row = bare("row");
        page.add(row.clone());
        assert_eq!(map.len(), 0);
        page.set_live(true);
        assert!(Rc::ptr_eq(&map.get("row").unwrap(), &row));
        page.set_live(false);
        assert_eq!(map.len(), 0);
    }

    #[test]
    fn two_pages_with_one_key_give_the_live_pages_item() {
        let map = ItemMap::default();
        let (mut a, mut b) = (
            DragItems::new(map.clone(), true),
            DragItems::new(map.clone(), false),
        );
        let (tail_a, tail_b) = (bare("tail"), bare("tail"));
        a.add(tail_a.clone());
        b.add(tail_b.clone());
        b.set_live(true);
        a.set_live(false);
        assert!(Rc::ptr_eq(&map.get("tail").unwrap(), &tail_b));
        a.set_live(true);
        b.set_live(false);
        assert!(Rc::ptr_eq(&map.get("tail").unwrap(), &tail_a));
    }

    #[test]
    fn a_removed_item_does_not_come_back() {
        let map = ItemMap::default();
        let mut page = DragItems::new(map.clone(), true);
        let row = bare("row");
        page.add(row.clone());
        page.remove(&row);
        assert_eq!(map.len(), 0);
        page.set_live(false);
        page.set_live(true);
        assert_eq!(map.len(), 0);
    }

    #[test]
    fn a_page_left_during_a_drag_closes_its_gaps() {
        let map = ItemMap::default();
        let mut c = mount(&[], Mount::default());
        c.items = map.clone();
        let mut page = DragItems::new(map.clone(), true);
        let row = bare("row");
        page.add(row.clone());
        // An active drag: a source exists.
        c.begin("row", 10.0, 10.0);
        assert!(map.active());
        page.set_live(false);
        assert_eq!(row.gap.get(0.0), 0.0);
        c.end(false);

        let idle = ItemMap::default();
        let mut other = DragItems::new(idle, true);
        let kept = bare("kept");
        other.add(kept.clone());
        other.set_live(false);
        assert_eq!(kept.gap.get(0.0), 12.0);
    }

    #[test]
    fn a_sidebar_page_provides_its_own_items() {
        let mut c = mount(&[], Mount::default());
        let mut page = DragItems::new(c.items.clone(), false);
        page.add(bare("t:a"));
        assert!(keys(&c).is_empty(), "a page that is not live gives nothing");
        page.set_live(true);
        assert_eq!(keys(&c), ["t:a"]);
        c.begin("t:a", 10.0, 10.0);
        assert!(c.active(), "the controller drags the page's item");
        c.end(false);
    }

    // dragDropMarks.test.mjs

    #[test]
    fn a_single_tab_over_the_middle_half_of_a_row_splits_it_on_that_half() {
        for (fx, side) in [
            (0.2, SplitDropSide::Left),
            (0.49, SplitDropSide::Left),
            (0.51, SplitDropSide::Right),
            (0.9, SplitDropSide::Right),
        ] {
            let m = mixed_scene(false, false);
            let mut c = mount_mixed(&m);
            let b = tab("b");
            let r = drag_over(
                &mut c,
                &m.scene,
                &tab("c"),
                &[at(m.scene.frame(&b), fx, 0.5)],
            );
            assert_eq!(
                r.drop.drop,
                Drop::Split {
                    target_id: "b".into(),
                    side
                },
                "{fx}"
            );
            let mark = r.marks.split.expect("a split mark");
            assert_eq!(mark.key, b);
            assert_eq!(
                mark.side == SplitHalfMarkSide::Left,
                side == SplitDropSide::Left
            );
            assert_ne!(r.gap_key.as_deref(), Some(b.as_str()));
            c.end(false);
        }
    }

    #[test]
    fn the_top_and_bottom_quarters_of_a_row_are_insertion_slots() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let b_key = tab("b");
        let b = m.scene.frame(&b_key);
        let above = drag_over(&mut c, &m.scene, &tab("c"), &[at(b, 0.5, 0.2)]);
        let placement = above.drop.tabs().expect("a tabs drop");
        assert_eq!(
            (placement.pinned, placement.before_id.as_deref()),
            (false, Some("b"))
        );
        assert!(above.marks.split.is_none());
        assert_eq!(above.gap_key.as_deref(), Some(b_key.as_str()));
        assert_eq!(gaps(&c), [(b_key.clone(), pitch())]);
        c.move_to(b.x + 40.0, b.y + pitch() + b.h * 0.8);
        let split = entry_key(EntryKind::Split, "SP");
        assert_eq!(
            read(&c).gap_key.as_deref(),
            Some(split.as_str()),
            "below b, where b now shows"
        );
        assert_eq!(gaps(&c), [(split, pitch())], "and b's gap closes");
        c.end(false);
        assert!(gaps(&c).is_empty(), "every gap closes at the end");
    }

    #[test]
    fn inside_a_group_the_member_opens_the_gap_and_past_the_last_row_the_tail() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let g2 = tab("g2");
        let r = drag_over(
            &mut c,
            &m.scene,
            &tab("c"),
            &[at(m.scene.frame(&g2), 0.5, 0.15)],
        );
        assert_eq!(r.drop.tabs().and_then(|p| p.group_id.as_deref()), Some("G"));
        assert_eq!(r.gap_key.as_deref(), Some(g2.as_str()));
        let tail = m.scene.frame(&tail_key(TailPlace::Section(Section::List)));
        c.move_to(60.0, tail.y + 20.0);
        let list_tail = tail_key(TailPlace::Section(Section::List));
        assert_eq!(read(&c).gap_key.as_deref(), Some(list_tail.as_str()));
        assert_eq!(gaps(&c), [(list_tail, pitch())]);
        c.end(false);
    }

    #[test]
    fn the_dragged_row_collapses_and_only_the_slots_row_opens_a_gap() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let key = tab("c");
        let r = drag_over(
            &mut c,
            &m.scene,
            &key,
            &[(60.0, 300.0), (60.0, 160.0), (60.0, 480.0)],
        );
        assert_eq!(r.marks.sources.iter().collect::<Vec<_>>(), [&key]);
        assert_eq!(
            item(&c, &key).size.target(),
            0.0,
            "the dragged row's slot closes"
        );
        assert!(gaps(&c).len() <= 1);
        c.end(false);
    }

    #[test]
    fn a_selection_never_splits() {
        let m = mixed_scene(false, false);
        let mut store = mixed_store();
        store
            .selections
            .insert("c".into(), vec!["a".into(), "c".into()]);
        let mut c = mount(
            &m.scene.entries,
            Mount {
                regions: m.regions.clone(),
                store,
                ..Mount::default()
            },
        );
        let r = drag_over(
            &mut c,
            &m.scene,
            &tab("c"),
            &[at(m.scene.frame(&tab("b")), 0.3, 0.5)],
        );
        assert_eq!(r.marks.sources.len(), 2, "every selected row is a source");
        assert!(!matches!(r.drop.drop, Drop::Split { .. }));
        assert!(r.marks.split.is_none());
        c.end(false);
    }

    #[test]
    fn a_group_or_a_split_row_never_splits_a_row() {
        for source in [
            entry_key(EntryKind::Group, "G"),
            entry_key(EntryKind::Split, "SP"),
        ] {
            let m = mixed_scene(false, false);
            let mut c = mount_mixed(&m);
            let r = drag_over(
                &mut c,
                &m.scene,
                &source,
                &[at(m.scene.frame(&tab("a")), 0.3, 0.5)],
            );
            assert!(!matches!(r.drop.drop, Drop::Split { .. }), "{source}");
            c.end(false);
        }
    }

    #[test]
    fn beside_a_row_short_of_the_away_zone_the_pointer_gets_a_gap() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let b = m.scene.frame(&tab("b"));
        let r = drag_over(&mut c, &m.scene, &tab("c"), &[(239.0, b.y + b.h / 2.0)]);
        assert!(matches!(r.drop.drop, Drop::Tabs { .. }));
        assert!(r.marks.split.is_none());
        assert!(r.gap_key.is_some());
        c.end(false);
    }

    #[test]
    fn without_split_view_the_middle_of_a_row_reorders() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        c.split_view = false;
        let r = drag_over(
            &mut c,
            &m.scene,
            &tab("c"),
            &[at(m.scene.frame(&tab("b")), 0.3, 0.5)],
        );
        assert!(matches!(r.drop.drop, Drop::Tabs { .. }));
        assert!(r.marks.split.is_none());
        c.end(false);
    }

    #[test]
    fn a_drop_on_a_rows_half_asks_the_store_for_that_split() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        drag_over(
            &mut c,
            &m.scene,
            &tab("c"),
            &[at(m.scene.frame(&tab("b")), 0.8, 0.5)],
        );
        c.end(true);
        assert_eq!(
            c.store.applied,
            [Applied::Split {
                tab_id: "c".into(),
                target_id: "b".into(),
                side: SplitDropSide::Right
            }]
        );
        assert!(c.store.notes.contains(&DragNote::Drop("split_right")));
    }

    #[test]
    fn a_row_over_the_top_apps_takes_the_tile_shape_and_its_row_shape_back() {
        let mut l = Scene::new(60.0);
        let grid = l.tiles(&["t1", "t2", "t3"], false);
        l.skip(20.0);
        let list_top = l.y;
        l.row("a", &Place::default())
            .row("b", &Place::default())
            .tail(Section::List);
        let regions = vec![
            ("tiles", grid),
            ("list", Frame::new(6.0, list_top, 180.0, l.y - list_top)),
        ];
        let mut c = mount(
            &l.entries,
            Mount {
                regions,
                ..Mount::default()
            },
        );
        let r = drag_over(&mut c, &l, &tab("a"), &[centre(grid)]);
        let tile = r.marks.tile.expect("a tile shape over the grid");
        assert!(tile.w > 0.0 && tile.h > 0.0);
        assert!(r.marks.pins);
        // Past the grid that grew by a row while the drag was over it.
        c.move_to(60.0, l.frame(&tab("b")).y + 2.0 + tile_h() + 6.0);
        assert_eq!(
            read(&c).marks.tile,
            None,
            "the row shape back over the list"
        );
        c.end(false);
    }

    #[test]
    fn a_top_apps_tile_over_the_list_takes_the_row_shape() {
        let mut l = Scene::new(60.0);
        let grid = l.tiles(&["t1", "t2", "t3"], false);
        l.skip(20.0);
        let list_top = l.y;
        l.row("a", &Place::default())
            .row("b", &Place::default())
            .tail(Section::List);
        let regions = vec![
            ("tiles", grid),
            ("list", Frame::new(6.0, list_top, 180.0, l.y - list_top)),
        ];
        let mut c = mount(
            &l.entries,
            Mount {
                regions,
                ..Mount::default()
            },
        );
        let r = drag_over(&mut c, &l, &tab("t1"), &[at(l.frame(&tab("b")), 0.5, 0.1)]);
        assert!(
            r.marks.row.is_some_and(|s: Shape| s.h > 0.0),
            "a row shape over the list"
        );
        assert_eq!(
            r.gap_key.as_deref(),
            Some(tab("b").as_str()),
            "the row opens its gap"
        );
        c.move_to(centre(grid).0, centre(grid).1);
        assert_eq!(
            read(&c).marks.row,
            None,
            "its tile shape back over the grid"
        );
        c.end(false);
    }

    // dragRules.test.mjs and dragZones.test.mjs

    #[test]
    fn away_is_40_points_past_either_side_strictly() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let t = Trace::record(
            &mut c,
            &tab("c"),
            (26.0, 450.0),
            &[(240.0, 330.0), (240.5, 330.0), (60.0, 330.0)],
        );
        assert_ne!(t.at("move 240,330").drop.drop, Drop::None);
        assert_eq!(t.at("move 240.5,330").drop.drop, Drop::None);
        assert_ne!(t.at("move 60,330").drop.drop, Drop::None, "back in resumes");
        c.end(false);
        let mut c = mount(
            &m.scene.entries,
            Mount {
                regions: m.regions.clone(),
                root: Frame::new(50.0, 0.0, 200.0, 900.0),
                viewport: Frame::new(50.0, 100.0, 200.0, 700.0),
                store: mixed_store(),
                ..Mount::default()
            },
        );
        let t = Trace::record(
            &mut c,
            &tab("c"),
            (76.0, 450.0),
            &[(10.0, 330.0), (9.5, 330.0)],
        );
        assert_ne!(t.at("move 10,330").drop.drop, Drop::None);
        assert_eq!(t.at("move 9.5,330").drop.drop, Drop::None);
        c.end(false);
    }

    #[test]
    fn a_drag_outside_the_window_has_no_drop() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        // `windowUnder`: the placeholder window ends at y 0, so -3000 is outside it.
        let t = Trace::record(&mut c, &tab("c"), (26.0, 450.0), &[(60.0, -3000.0)]);
        assert_eq!(t.at("move 60,-3000").drop.drop, Drop::None);
        c.end(false);
    }

    #[test]
    fn split_is_strictly_the_middle_half_of_a_row() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let b = m.scene.frame(&tab("b"));
        let (q1, q3) = (b.y + b.h * 0.25, b.y + b.h * 0.75);
        let path = [
            (60.0, b.y + b.h / 2.0),
            (60.0, q1 + 0.1),
            (60.0, q3 - 0.1),
            (60.0, q1 - 0.1),
            (60.0, q3 + 0.1),
        ];
        let t = Trace::record(
            &mut c,
            &tab("c"),
            (26.0, m.scene.frame(&tab("c")).y + 10.0),
            &path,
        );
        let steps: Vec<bool> = t
            .moves()
            .map(|(_, r)| matches!(r.drop.drop, Drop::Split { .. }))
            .collect();
        assert_eq!(steps, [true, true, true, false, false]);
        assert!(
            t.moves().last().unwrap().1.gap_key.is_some(),
            "outside the band: a gap"
        );
        c.end(false);
    }

    #[test]
    fn only_the_slots_row_opens_a_gap_and_none_is_left_after_a_drag() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let c_frame = m.scene.frame(&tab("c"));
        c.begin(&tab("c"), 26.0, c_frame.y + 10.0);
        let mut last_gap = None;
        for y in (150..560).step_by(3) {
            c.move_to(60.0, y as f32);
            let r = read(&c);
            let open = gaps(&c);
            assert!(open.len() <= 1, "{y}: {open:?}");
            if let Some((k, _)) = open.first() {
                assert_eq!(Some(k), r.gap_key.as_ref(), "{y}");
            }
            if matches!(r.drop.drop, Drop::Split { .. }) && last_gap.is_some() {
                assert_eq!(
                    r.gap_key, last_gap,
                    "{y}: the gap stays while a half is lit"
                );
            }
            last_gap = r.gap_key;
        }
        c.end(false);
        assert!(gaps(&c).is_empty());
    }

    #[test]
    fn pinned_rows_keep_6_points_of_hysteresis_over_the_list_edge() {
        let m = mixed_scene(false, false);
        let list_top = m.regions.iter().find(|(n, _)| *n == "list").unwrap().1.y;
        let mut c = mount_mixed(&m);
        let c_frame = m.scene.frame(&tab("c"));
        c.begin(&tab("c"), 26.0, c_frame.y + 10.0);
        let mut pinned = Vec::new();
        for dy in [8.0, 5.0, 1.0, -1.0, -5.0, -7.0, -5.0, 1.0, 5.0, 7.0] {
            c.move_to(10.0, list_top + dy);
            pinned.push(read(&c).drop.tabs().map(|p| p.pinned));
        }
        let want = [
            false, false, false, false, false, true, true, true, true, false,
        ];
        assert_eq!(pinned, want.map(Some));
        c.end(false);
    }

    #[test]
    fn groups_never_go_into_their_own_subtree() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let g = entry_key(EntryKind::Group, "G");
        let t = Trace::record(
            &mut c,
            &g,
            (26.0, m.scene.frame(&g).y + 10.0),
            &(150..560)
                .step_by(4)
                .map(|y| (60.0, y as f32))
                .collect::<Vec<_>>(),
        );
        for (label, r) in t.moves() {
            assert_ne!(r.into.as_deref(), Some("H"), "{label}");
            assert_ne!(r.into.as_deref(), Some("G"), "{label}");
        }
        c.end(false);
    }

    #[test]
    fn a_collapsed_group_takes_rows_through_its_header_only() {
        let m = mixed_scene(true, false);
        let mut c = mount_mixed(&m);
        let h = m.scene.frame(&entry_key(EntryKind::Group, "H"));
        let t = Trace::record(
            &mut c,
            &tab("c"),
            (26.0, m.scene.frame(&tab("c")).y + 10.0),
            &[(60.0, h.y + h.h / 2.0)],
        );
        let r = &t.moves().next().unwrap().1;
        assert_eq!(r.into.as_deref(), Some("H"));
        assert_eq!(r.drop.tabs().and_then(|p| p.group_id.as_deref()), Some("H"));
        c.end(false);
    }

    #[test]
    fn a_split_row_moves_by_one_row_of_pitch_and_never_splits() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let sp = entry_key(EntryKind::Split, "SP");
        let path: Vec<_> = (150..560).step_by(4).map(|y| (60.0, y as f32)).collect();
        let t = Trace::record(&mut c, &sp, (26.0, m.scene.frame(&sp).y + 10.0), &path);
        for (label, r) in t.moves() {
            assert!(!matches!(r.drop.drop, Drop::Split { .. }), "{label}");
            if r.drop.drop != Drop::None {
                assert_eq!(r.pitch, pitch(), "{label}");
            }
        }
        assert!(
            t.moves()
                .any(|(_, r)| r.drop.tabs().is_some_and(|p| p.pinned)),
            "into the pinned rows"
        );
        assert!(
            t.moves()
                .any(|(_, r)| r.drop.tabs().is_some_and(|p| !p.pinned)),
            "and the list"
        );
        c.end(false);
    }

    #[test]
    fn a_committed_list_drop_applies_the_drop_with_its_sequence() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let a = m.scene.frame(&tab("a"));
        let r = drag_over(&mut c, &m.scene, &tab("c"), &[at(a, 0.5, 0.1)]);
        c.end(true);
        let [Applied::Tabs { tab_ids, drop }] = c.store.applied.as_slice() else {
            panic!("{:?}", c.store.applied)
        };
        assert_eq!(tab_ids, &["c"]);
        assert_eq!(drop, &r.drop);
        assert_eq!(drop.tabs().and_then(|p| p.before_id.as_deref()), Some("a"));
        assert!(!c.active());
    }

    #[test]
    fn the_same_path_cancelled_leaves_the_store_as_it_was() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        drag_over(
            &mut c,
            &m.scene,
            &tab("c"),
            &[(60.0, 160.0), at(m.scene.frame(&tab("a")), 0.5, 0.1)],
        );
        c.end(false);
        assert!(c.store.applied.is_empty());
        assert!(c.store.switched.is_empty());
    }

    // dragTiles.test.mjs

    fn tiles_scene(cells: &[&str], balanced: bool) -> (Scene, Frame) {
        let mut l = Scene::new(60.0);
        let grid = l.tiles(cells, balanced);
        l.skip(20.0);
        l.row("a", &Place::default())
            .row("b", &Place::default())
            .tail(Section::List);
        (l, grid)
    }

    fn mount_tiles(l: &Scene, grid: Frame, m: Mount) -> Controller {
        let list = Frame::new(6.0, grid.y + grid.h + 20.0, 180.0, 200.0);
        mount(
            &l.entries,
            Mount {
                regions: vec![("tiles", grid), ("list", list)],
                ..m
            },
        )
    }

    #[test]
    fn a_tile_reorders_along_the_grid_by_its_slot_pitch() {
        let (l, grid) = tiles_scene(&["t1", "t2", "t3"], false);
        let mut c = mount_tiles(&l, grid, Mount::default());
        let t3 = l.frame(&tab("t3"));
        let r = drag_over(&mut c, &l, &tab("t1"), &[at(t3, 0.9, 0.5)]);
        let p = r.drop.tabs().expect("a tabs drop");
        assert_eq!((p.pinned, p.row), (true, Some(false)));
        assert!(
            gaps(&c).iter().all(|(k, _)| !k.starts_with("t:t")),
            "no per-cell gap springs"
        );
        c.end(false);
    }

    #[test]
    fn a_list_row_pinned_into_a_full_row_of_tiles_grows_the_grid_by_a_row() {
        let (l, grid) = tiles_scene(&["t1", "t2", "t3"], false);
        let mut c = mount_tiles(&l, grid, Mount::default());
        let r = drag_over(&mut c, &l, &tab("a"), &[centre(grid)]);
        assert_eq!(r.grid_growth, tile_h() + 6.0);
        c.end(false);
    }

    #[test]
    fn the_grid_grows_only_up_to_the_docks_room() {
        let (l, grid) = tiles_scene(&["t1", "t2", "t3"], false);
        let mut c = mount_tiles(
            &l,
            grid,
            Mount {
                tiles_room: 10.0,
                ..Mount::default()
            },
        );
        let r = drag_over(&mut c, &l, &tab("a"), &[centre(grid)]);
        assert!(r.grid_growth <= 10.0, "{}", r.grid_growth);
        c.end(false);
    }

    #[test]
    fn an_empty_grid_takes_a_row_to_the_tiles() {
        let mut l = Scene::new(60.0);
        let grid = l.tiles(&[], false);
        l.skip(20.0);
        l.row("a", &Place::default()).tail(Section::List);
        let mut c = mount_tiles(&l, grid, Mount::default());
        let r = drag_over(&mut c, &l, &tab("a"), &[centre(grid)]);
        assert!(
            r.drop
                .tabs()
                .is_some_and(|p| p.pinned && p.row == Some(false))
        );
        c.end(false);
    }

    #[test]
    fn a_folder_tile_takes_one_cell() {
        let (l, grid) = tiles_scene(&["t1", "folder:F=f1,f2", "t3"], false);
        let mut c = mount_tiles(&l, grid, Mount::default());
        let folder = entry_key(EntryKind::TileFolder, "F");
        let r = drag_over(&mut c, &l, &folder, &[at(l.frame(&tab("t3")), 0.9, 0.5)]);
        assert!(r.grid_growth <= 0.0);
        c.end(false);
    }

    #[test]
    fn a_tile_held_over_another_for_400_ms_makes_a_folder() {
        let (l, grid) = tiles_scene(&["t1", "t2", "t3"], false);
        let mut c = mount_tiles(&l, grid, Mount::default());
        let t2 = l.frame(&tab("t2"));
        let r = drag_over(&mut c, &l, &tab("t1"), &[centre(t2)]);
        assert!(matches!(r.drop.drop, Drop::Tabs { .. }));
        c.advance(FOLDER_HOLD_MS - 1.0);
        assert!(
            matches!(read(&c).drop.drop, Drop::Tabs { .. }),
            "399 ms: not yet"
        );
        c.advance(FOLDER_HOLD_MS);
        assert!(
            matches!(read(&c).drop.drop, Drop::Folder { .. }),
            "400 ms: a folder"
        );
        assert_eq!(
            read(&c).marks.folder_target.as_deref(),
            Some(tab("t2").as_str())
        );
        c.move_to(centre(l.frame(&tab("t3"))).0, centre(t2).1);
        assert!(
            matches!(read(&c).drop.drop, Drop::Tabs { .. }),
            "another tile cancels it"
        );
        c.end(false);
    }

    #[test]
    fn folders_off_make_no_folder_but_an_existing_folder_takes_a_tile() {
        let (l, grid) = tiles_scene(&["t1", "t2", "folder:F=f1,f2"], false);
        let mut store = SampleStore {
            home: None,
            ..SampleStore::default()
        };
        store.settings.top_app_folders = false;
        let mut c = mount_tiles(
            &l,
            grid,
            Mount {
                store,
                ..Mount::default()
            },
        );
        drag_over(&mut c, &l, &tab("t1"), &[centre(l.frame(&tab("t2")))]);
        c.advance(FOLDER_HOLD_MS * 3.0);
        assert!(!matches!(read(&c).drop.drop, Drop::Folder { .. }));
        c.move_to(
            centre(l.frame(&entry_key(EntryKind::TileFolder, "F"))).0,
            centre(l.frame(&tab("t2"))).1,
        );
        assert!(
            matches!(read(&c).drop.drop, Drop::Folder { .. }),
            "an existing folder takes it at once"
        );
        c.end(false);
    }

    #[test]
    fn a_folder_tile_never_folds_into_another() {
        let (l, grid) = tiles_scene(&["folder:E=e1,e2", "folder:F=f1,f2", "t3"], false);
        let mut c = mount_tiles(&l, grid, Mount::default());
        let f = entry_key(EntryKind::TileFolder, "F");
        drag_over(
            &mut c,
            &l,
            &entry_key(EntryKind::TileFolder, "E"),
            &[centre(l.frame(&f))],
        );
        c.advance(FOLDER_HOLD_MS * 2.0);
        assert!(!matches!(read(&c).drop.drop, Drop::Folder { .. }));
        c.end(false);
    }

    // dragSession.test.mjs

    #[test]
    fn external_drops_are_counted_with_no_ghost_and_place_only_on_commit() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        c.begin_external(2, 60.0, 500.0);
        assert_eq!(read(&c).external, 2);
        assert!(c.ghost.is_none());
        c.begin_external(3, 60.0, 500.0);
        assert_eq!(read(&c).external, 3, "a second entry starts over");
        let cf = m.scene.frame(&tab("c"));
        c.move_to(60.0, cf.y + 2.0);
        assert_eq!(c.finish_external(false), None, "a cancel places nothing");
        c.begin_external(1, 60.0, cf.y + 2.0);
        let placed = c.finish_external(true).expect("a placement on commit");
        assert_eq!(
            (placed.pinned, placed.before_id.as_deref()),
            (false, Some("c"))
        );
        assert!(c.ghost.is_none());
    }

    #[test]
    fn an_external_drag_never_starts_over_an_internal_one() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        drag_over(&mut c, &m.scene, &tab("c"), &[(60.0, 300.0)]);
        c.begin_external(2, 60.0, 300.0);
        assert_eq!(read(&c).external, 0);
        c.end(false);
    }

    #[test]
    fn landing_slides_a_list_drop_or_a_cancel_and_drops_a_split_or_tile_at_once() {
        let case = |to: (f32, f32), commit: bool| {
            let m = mixed_scene(false, false);
            let mut c = mount_mixed(&m);
            drag_over(&mut c, &m.scene, &tab("c"), &[to]);
            c.end(commit);
            (c.landed.is_some(), c.marks.landing.is_some())
        };
        let m = mixed_scene(false, false);
        let a = m.scene.frame(&tab("a"));
        let b = m.scene.frame(&tab("b"));
        assert_eq!(case(at(a, 0.5, 0.1), true), (true, true), "row to the list");
        assert_eq!(
            case(at(b, 0.8, 0.5), true),
            (false, false),
            "row on a row's right half"
        );
        assert_eq!(
            case((60.0, 158.0), true),
            (true, true),
            "row into the pinned rows"
        );
        assert_eq!(case(at(a, 0.5, 0.1), false), (true, true), "row cancelled");
    }

    /// `listScene` (`dragSession.test.mjs:16-29`): two tiles, the pinned row `p1`, and `a` to `d` in the list.
    fn list_scene() -> (Scene, Controller) {
        let mut l = Scene::new(60.0);
        let grid = l.tiles(&["t1", "t2"], false);
        l.skip(20.0);
        let pinned_top = l.y;
        l.row("p1", &Place::section(Section::PinnedRows))
            .tail(Section::PinnedGroups)
            .skip(10.0);
        let list_top = l.y;
        let d = Place::default();
        l.row("a", &d)
            .row("b", &d)
            .row("c", &d)
            .row("d", &d)
            .tail(Section::List);
        let mut regions = vec![("tiles", grid)];
        regions.extend(regions_of(&[
            ("pinnedGroups", pinned_top, list_top),
            ("list", list_top, l.y),
        ]));
        let mut store = SampleStore {
            home: None,
            ..SampleStore::default()
        };
        store.settings.balanced_top_apps = false;
        store.tile_tabs = ["t1".to_owned(), "t2".to_owned()].into();
        let c = mount(
            &l.entries,
            Mount {
                regions,
                store,
                ..Mount::default()
            },
        );
        (l, c)
    }

    /// A landing case: the label, the dragged tab, the pointer, the commit, the drop type and the landed ghost.
    type Landing = (
        &'static str,
        &'static str,
        (f32, f32),
        bool,
        &'static str,
        Option<(&'static str, f32, f32)>,
    );

    #[test]
    fn the_recorded_landing_cases_land_where_ardia_lands() {
        // `landing cases` in `fixtures/dragSession.json`: the drop, the landing row, and where its ghost lands.
        let cases: [Landing; 7] = [
            (
                "row to the list",
                "a",
                (60.0, 272.0),
                true,
                "tabs",
                Some(("t:a", 6.0, 242.0)),
            ),
            (
                "row on a row's right half",
                "a",
                (96.0, 259.0),
                true,
                "split",
                None,
            ),
            (
                "row into the pinned rows",
                "c",
                (60.0, 124.0),
                true,
                "tabs",
                Some(("t:c", 6.0, 84.0)),
            ),
            ("row into the tiles", "c", (139.0, 80.5), true, "tabs", None),
            (
                "tile along the grid",
                "t1",
                (166.0, 80.0),
                true,
                "tabs",
                None,
            ),
            (
                "row to its own place",
                "b",
                (84.0, 222.0),
                true,
                "tabs",
                Some(("t:b", 6.0, 205.0)),
            ),
            (
                "row cancelled",
                "b",
                (60.0, 309.0),
                false,
                "tabs",
                Some(("t:b", 6.0, 205.0)),
            ),
        ];
        for (label, id, to, commit, drop, landed) in cases {
            let (l, mut c) = list_scene();
            let key = tab(id);
            let f = l.frame(&key);
            c.begin(&key, f.x + 20.0, f.y + 10.0);
            c.move_to(to.0, to.1);
            c.move_to(to.0, to.1 + 0.5);
            // Ardia's fake springs finish at once; these come to rest first, short of the folder hold.
            c.advance(FOLDER_HOLD_MS - 50.0);
            assert_eq!(
                super::golden::drop_type(&read(&c).drop.drop),
                drop,
                "{label}"
            );
            c.end(commit);
            assert_eq!(
                c.marks.landing.as_deref(),
                landed.map(|l| l.0),
                "{label}: landing"
            );
            c.advance(10_000.0);
            let got = c.landed.clone();
            assert_eq!(
                got.as_ref().map(|(k, x, y)| (k.as_str(), *x, *y)),
                landed,
                "{label}: landed"
            );
        }
    }

    #[test]
    fn a_cancelled_row_slides_home_and_a_new_drag_keeps_its_own_ghost() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        drag_over(
            &mut c,
            &m.scene,
            &tab("a"),
            &[at(m.scene.frame(&tab("c")), 0.5, 0.1)],
        );
        c.end(false);
        assert!(c.ghost.as_ref().is_some_and(|g| g.landing));
        drag_over(&mut c, &m.scene, &tab("b"), &[(60.0, 300.0)]);
        c.advance(2000.0);
        assert!(c.active());
        assert_eq!(
            c.marks.sources.iter().collect::<Vec<_>>(),
            [&tab("b")],
            "an old landing never ends the new drag"
        );
        assert!(c.ghost.is_some());
        c.end(false);
        c.advance(4000.0);
        assert!(c.ghost.is_none(), "the slide lands and the ghost goes");
        assert!(c.marks.landing.is_none());
    }

    #[test]
    fn a_drag_turns_hover_and_escape_capture_off_and_back_however_it_ends() {
        for commit in [true, false] {
            let m = mixed_scene(false, false);
            let mut c = mount_mixed(&m);
            drag_over(&mut c, &m.scene, &tab("c"), &[(60.0, 300.0)]);
            assert!(!c.store.hover_shows);
            assert_eq!(c.store.escape, [true]);
            c.end(commit);
            assert!(c.store.hover_shows);
            assert_eq!(c.store.escape, [true, false]);
        }
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        c.begin_external(1, 60.0, 300.0);
        assert!(!c.store.hover_shows);
        assert!(
            c.store.escape.is_empty(),
            "an external drag does not capture Escape"
        );
        c.finish_external(false);
        assert!(c.store.hover_shows);
    }

    #[test]
    fn a_drag_with_no_place_to_drop_is_counted() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        drag_over(&mut c, &m.scene, &tab("c"), &[(400.0, 300.0)]);
        c.end(true);
        assert!(c.store.notes.contains(&DragNote::WithoutDrop));
        let mut c = mount_mixed(&m);
        drag_over(&mut c, &m.scene, &tab("c"), &[(400.0, 300.0)]);
        c.end(false);
        assert!(
            !c.store.notes.contains(&DragNote::WithoutDrop),
            "a cancelled drag is not"
        );
    }

    #[test]
    fn auto_scroll_runs_in_the_edge_band_at_a_quarter_of_the_distance() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        c.scroll_y = 100.0;
        drag_over(&mut c, &m.scene, &tab("c"), &[(60.0, 100.0 + 28.0 - 20.0)]);
        c.advance(16.0);
        assert_eq!(
            c.scroll_y, 95.0,
            "20 points into the band: 5 points per tick"
        );
        c.advance(32.0);
        assert_eq!(c.scroll_y, 90.0);
        c.move_to(60.0, 400.0);
        c.advance(100.0);
        assert_eq!(c.scroll_y, 90.0, "out of the band it stops");
        c.end(false);
    }

    // dragSweep.test.mjs

    #[test]
    fn a_half_arms_only_for_a_pointer_at_rest() {
        let m = mixed_scene(false, false);
        let mut c = mount(
            &m.scene.entries,
            Mount {
                regions: m.regions.clone(),
                split_hold_ms: 250.0,
                store: mixed_store(),
                ..Mount::default()
            },
        );
        let b = m.scene.frame(&tab("b"));
        let mid = at(b, 0.3, 0.5);
        drag_over(&mut c, &m.scene, &tab("c"), &[mid]);
        assert!(
            !matches!(read(&c).drop.drop, Drop::Split { .. }),
            "passing over never lights a half"
        );
        c.advance(200.0);
        c.move_to(mid.0 + 6.0, mid.1);
        c.advance(300.0);
        assert!(
            !matches!(read(&c).drop.drop, Drop::Split { .. }),
            "a creeping pointer restarts the hold"
        );
        c.advance(550.0);
        assert!(
            matches!(read(&c).drop.drop, Drop::Split { .. }),
            "at rest for the hold it arms"
        );
        c.move_to(
            at(m.scene.frame(&tab("a")), 0.3, 0.5).0,
            at(m.scene.frame(&tab("a")), 0.3, 0.5).1,
        );
        assert!(
            !matches!(read(&c).drop.drop, Drop::Split { .. }),
            "the next row starts over"
        );
        c.end(false);
    }

    #[test]
    fn collapse_and_gap_add_up_to_one_rows_room() {
        let m = mixed_scene(false, false);
        let mut c = mount_mixed(&m);
        let key = tab("a");
        drag_over(&mut c, &m.scene, &key, &[(60.0, 450.0)]);
        let src = item(&c, &key);
        for ms in [0.0, 16.0, 48.0, 100.0, 400.0] {
            c.advance(ms);
            let open: f32 = c.items.values().iter().map(|i| i.gap.get(ms)).sum();
            let closing = src.size.get(ms);
            assert!(
                (open + closing - pitch()).abs() < 0.5,
                "{ms} ms: {open} + {closing}"
            );
        }
        c.end(false);
    }

    // dragProfiles.test.mjs

    struct Spaces {
        home: Scene,
        away: Scene,
        home_regions: Vec<(&'static str, Frame)>,
        away_regions: Vec<(&'static str, Frame)>,
    }

    fn dot(i: usize) -> Frame {
        Frame::new(20.0 + i as f32 * 30.0, 860.0, 20.0, 20.0)
    }

    fn spaces() -> Spaces {
        let mut home = Scene::new(60.0);
        let grid = home.tiles(&["t1"], false);
        home.skip(20.0);
        let home_list = home.y;
        for id in ["a", "b", "c", "d"] {
            home.row(id, &Place::default());
        }
        home.tail(Section::List);
        let mut away = Scene::new(60.0);
        let away_list = away.y;
        for id in ["x", "y", "z"] {
            away.row(id, &Place::default());
        }
        away.tail(Section::List);
        Spaces {
            home_regions: vec![
                ("tiles", grid),
                (
                    "list",
                    Frame::new(6.0, home_list, 180.0, home.y - home_list),
                ),
            ],
            away_regions: regions_of(&[("list", away_list, away.y)]),
            home,
            away,
        }
    }

    fn profile_setup(profiles: &[&str]) -> (Spaces, Controller) {
        let s = spaces();
        let store = SampleStore {
            profiles: profiles.iter().map(|p| (*p).into()).collect(),
            home: Some(DragHome {
                window_id: "w1".into(),
                profile_id: "default".into(),
            }),
            ..SampleStore::default()
        };
        let mut c = mount(
            &s.home.entries,
            Mount {
                regions: s.home_regions.clone(),
                store,
                ..Mount::default()
            },
        );
        c.world.profiles = profiles
            .iter()
            .enumerate()
            .map(|(i, p)| ((*p).into(), dot(i)))
            .collect();
        c.profile_shown("default");
        (s, c)
    }

    /// `showPage` (`dragProfiles.test.mjs:58-66`): the sidebar shows `page` of `profile`.
    fn show_page(
        c: &mut Controller,
        profile: &str,
        page: &Scene,
        regions: &[(&'static str, Frame)],
    ) {
        for k in keys(c) {
            c.items.delete(&k);
        }
        c.world.items.clear();
        c.world.regions = regions.iter().map(|(n, f)| ((*n).into(), *f)).collect();
        for e in &page.entries {
            c.world.items.insert(e.key.clone(), e.frame);
            let item = c.create(&e.key, e.spec.clone());
            c.items.set(item);
        }
        c.profile_shown(profile);
    }

    #[test]
    fn holding_over_another_profiles_icon_switches_after_the_hold_and_drops_there() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(60.0, 300.0), centre(dot(1))]);
        assert_eq!(c.marks.profile_hold.as_deref(), Some("work"));
        assert_eq!(
            read(&c).gap_key,
            None,
            "no gap opens while over the switcher"
        );
        let ticks = c.store.ticks;
        c.advance(PROFILE_HOLD_MS - 1.0);
        assert!(c.store.switched.is_empty(), "not before the hold");
        c.advance(PROFILE_HOLD_MS);
        assert_eq!(c.marks.profile_hold, None);
        assert_eq!(c.store.switched, [("w1".to_owned(), "work".to_owned())]);
        assert_eq!(c.store.ticks, ticks + 1, "one haptic tick for the switch");
        show_page(&mut c, "work", &s.away, &s.away_regions);
        assert!(
            c.store
                .notes
                .contains(&DragNote::ProfileSwitch(Some(HopBy::Icon)))
        );
        assert!(
            c.ghost.as_ref().is_some_and(|g| !g.landing),
            "the ghost stays up across the switch"
        );
        let z = s.away.frame(&tab("z"));
        c.move_to(60.0, z.y + 2.0);
        let r = read(&c);
        assert_eq!(
            r.drop.tabs().and_then(|p| p.before_id.as_deref()),
            Some("z")
        );
        assert_eq!(
            r.gap_key.as_deref(),
            Some(tab("z").as_str()),
            "the other profile's rows open the gap"
        );
        c.end(true);
        let [
            Applied::InProfile {
                tab_ids,
                profile,
                from,
                icon,
                ..
            },
        ] = c.store.applied.as_slice()
        else {
            panic!("{:?}", c.store.applied)
        };
        assert_eq!(
            (tab_ids.as_slice(), profile.as_str(), from.as_str(), *icon),
            (&["b".to_owned()][..], "work", "default", false)
        );
        assert!(
            c.ghost.is_none(),
            "no landing slide into a page it never left"
        );
    }

    #[test]
    fn escape_after_switching_returns_home_and_moves_nothing() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(60.0, 300.0)]);
        show_page(&mut c, "work", &s.away, &s.away_regions);
        c.move_to(60.0, s.away.frame(&tab("y")).y + 2.0);
        assert!(matches!(read(&c).drop.drop, Drop::Tabs { .. }));
        c.end(false);
        assert!(!c.active());
        assert!(c.ghost.is_none());
        assert!(c.store.applied.is_empty());
        assert_eq!(
            c.store.switched,
            [("w1".to_owned(), "default".to_owned())],
            "the window returns home"
        );
        assert_eq!(c.store.escape, [true, false]);
        c.end(true);
        assert!(
            c.store.applied.is_empty(),
            "the late release finds nothing to drop"
        );
    }

    #[test]
    fn a_cancelled_touch_ends_where_it_is_and_the_switch_stands() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(60.0, 300.0)]);
        show_page(&mut c, "work", &s.away, &s.away_regions);
        c.interrupt();
        assert!(!c.active());
        assert!(c.store.applied.is_empty());
        assert!(c.store.switched.is_empty(), "no switch back home");
    }

    #[test]
    fn a_drop_with_no_slot_in_the_other_profile_cancels_back_home() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(60.0, 300.0)]);
        show_page(&mut c, "work", &s.away, &s.away_regions);
        c.move_to(400.0, 300.0);
        c.end(true);
        assert!(c.store.applied.is_empty());
        assert_eq!(c.store.switched, [("w1".to_owned(), "default".to_owned())]);
    }

    #[test]
    fn dragging_back_home_is_an_ordinary_reorder() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(60.0, 300.0)]);
        show_page(&mut c, "work", &s.away, &s.away_regions);
        show_page(&mut c, "default", &s.home, &s.home_regions);
        c.move_to(60.0, s.home.frame(&tab("d")).y + 2.0);
        c.end(true);
        assert!(
            matches!(c.store.applied.as_slice(), [Applied::Tabs { .. }]),
            "{:?}",
            c.store.applied
        );
    }

    #[test]
    fn let_go_on_another_profiles_icon_before_the_hold_moves_it_there() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(60.0, 300.0), centre(dot(1))]);
        c.end(true);
        let [Applied::InProfile { profile, icon, .. }] = c.store.applied.as_slice() else {
            panic!("{:?}", c.store.applied)
        };
        assert_eq!((profile.as_str(), *icon), ("work", true));
        assert!(c.store.switched.is_empty());
    }

    #[test]
    fn a_group_cannot_change_profile_and_a_switch_ends_its_drag() {
        let mut home = Scene::new(60.0);
        home.group("G", &["g1"], &Place::default(), false, |l, m| {
            l.row("g1", m);
        });
        home.row("a", &Place::default()).tail(Section::List);
        let store = SampleStore {
            profiles: vec!["default".into(), "work".into()],
            home: Some(DragHome {
                window_id: "w1".into(),
                profile_id: "default".into(),
            }),
            ..SampleStore::default()
        };
        let mut c = mount(
            &home.entries,
            Mount {
                store,
                ..Mount::default()
            },
        );
        c.world.profiles = vec![("default".into(), dot(0)), ("work".into(), dot(1))];
        c.profile_shown("default");
        let g = entry_key(EntryKind::Group, "G");
        drag_over(&mut c, &home, &g, &[(60.0, 300.0), centre(dot(1))]);
        assert_eq!(c.marks.profile_hold, None, "a group holds no profile");
        c.profile_shown("work");
        assert!(!c.active(), "the switch ends the group's drag");
        assert!(c.store.applied.is_empty());
    }

    #[test]
    fn with_one_profile_nothing_is_held() {
        let (s, mut c) = profile_setup(&["default"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(60.0, 300.0), centre(dot(0))]);
        assert_eq!(c.marks.profile_hold, None, "its own icon holds nothing");
        c.advance(PROFILE_HOLD_MS * 2.0);
        assert!(c.store.switched.is_empty());
        c.end(false);
    }

    #[test]
    fn holding_at_the_sidebar_edge_pages_to_the_profile_beside() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(
            &mut c,
            &s.home,
            &tab("b"),
            &[(100.0, 400.0), (196.0, 400.0)],
        );
        assert_eq!(c.marks.edge_hold, Some(Edge::Right));
        c.advance(EDGE_HOLD_MS - 1.0);
        assert!(c.store.switched.is_empty(), "not before the hold");
        c.advance(EDGE_HOLD_MS);
        assert_eq!(c.marks.edge_hold, None, "the glow goes once it switched");
        assert_eq!(c.store.switched, [("w1".to_owned(), "work".to_owned())]);
        show_page(&mut c, "work", &s.away, &s.away_regions);
        assert!(
            c.store
                .notes
                .contains(&DragNote::ProfileSwitch(Some(HopBy::Edge)))
        );
        c.move_to(100.0, 400.0);
        c.move_to(3.0, 400.0);
        assert_eq!(c.marks.edge_hold, Some(Edge::Left));
        c.advance(EDGE_HOLD_MS * 2.0 + 10.0);
        assert_eq!(
            c.store.switched.last().unwrap().1,
            "default",
            "the left edge goes to the previous profile"
        );
        c.end(false);
    }

    #[test]
    fn no_profile_on_that_side_holds_nothing_and_never_wraps() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(3.0, 400.0)]);
        assert_eq!(c.session().unwrap().edge, Some(Edge::Left));
        assert_eq!(c.marks.edge_hold, None);
        c.advance(EDGE_HOLD_MS * 4.0);
        assert!(c.store.switched.is_empty());
        c.end(false);
    }

    #[test]
    fn after_an_edge_switch_the_band_must_be_left_first() {
        let (s, mut c) = profile_setup(&["default", "work", "play"]);
        drag_over(&mut c, &s.home, &tab("b"), &[(196.0, 400.0)]);
        c.advance(EDGE_HOLD_MS);
        assert_eq!(c.store.switched.last().unwrap().1, "work");
        c.profile_shown("work");
        c.move_to(195.0, 410.0);
        assert_eq!(c.marks.edge_hold, None, "still in the band: spent");
        c.advance(EDGE_HOLD_MS * 3.0);
        assert_eq!(
            c.store.switched.len(),
            1,
            "no runaway into the next profile"
        );
        c.move_to(120.0, 410.0);
        c.move_to(196.0, 410.0);
        assert_eq!(
            c.marks.edge_hold,
            Some(Edge::Right),
            "re-armed once it left the band"
        );
        c.advance(EDGE_HOLD_MS * 4.0 + 10.0);
        assert_eq!(c.store.switched.last().unwrap().1, "play");
        c.end(false);
    }

    #[test]
    fn a_rows_split_halves_are_not_offered_in_the_edge_band() {
        let (s, mut c) = profile_setup(&["default", "work"]);
        let a = s.home.frame(&tab("a"));
        drag_over(&mut c, &s.home, &tab("b"), &[(197.0, a.y + a.h / 2.0)]);
        assert!(!matches!(read(&c).drop.drop, Drop::Split { .. }));
        assert!(read(&c).marks.split.is_none());
        c.end(false);
    }
}

// The recorded paths of `fixtures/dragZones.json`, ported as data at 551d3c13c. Each step keeps the drop type,
// the gap key and the split mark that the recorder carried forward. Ardia's labels map to the scene's keys:
// `G(G)` is `G`, `S(s1+s2)` is `SP`, `LF(Pull Requests)` is `L1` and `LF(Documents)` is `L2`.
mod golden {
    use ria_state::drag::Drop;
    use ria_state::sidebar::SplitHalfMarkSide;

    use super::super::model::{Frame, SampleStore, Section};
    use super::super::test_scene::*;

    type Built = (Scene, Vec<(&'static str, Frame)>, SampleStore);

    struct Golden {
        title: &'static str,
        scene: fn() -> Built,
        /// The viewport, when the trace measures a sidebar that is not at x 0.
        viewport: Option<Frame>,
        key: &'static str,
        from: (f32, f32),
        path: &'static [(f32, f32)],
        commit: bool,
        steps: &'static [Step],
    }

    type Step = (
        &'static str,
        &'static str,
        Option<&'static str>,
        Option<(&'static str, &'static str)>,
    );

    fn mixed_of(collapsed_h: bool, pinned_group_collapsed: bool) -> Built {
        let m = mixed_scene(collapsed_h, pinned_group_collapsed);
        (m.scene, m.regions, mixed_store())
    }

    fn mixed() -> Built {
        mixed_of(false, false)
    }

    fn mixed_collapsed_h() -> Built {
        mixed_of(true, false)
    }

    fn mixed_collapsed_pinned() -> Built {
        mixed_of(false, true)
    }

    /// `selection sweep`: `a`, `b` and `c` are selected, so a drag of `c` moves all three.
    fn selection() -> Built {
        let (l, regions, mut store) = mixed();
        store
            .selections
            .insert("c".into(), vec!["a".into(), "b".into(), "c".into()]);
        (l, regions, store)
    }

    fn list_regions(l: &Scene) -> Vec<(&'static str, Frame)> {
        regions_of(&[("list", 200.0, l.y)])
    }

    fn plain_store() -> SampleStore {
        SampleStore {
            home: None,
            ..SampleStore::default()
        }
    }

    /// `tie order`: `c` and `d` share one y, `d` to the left.
    fn ties() -> Built {
        let mut l = Scene::new(200.0);
        l.row("a", &Place::default()).row("b", &Place::default());
        let y = l.y;
        l.row("c", &Place::default());
        l.entries.last_mut().expect("c").frame = Frame::new(100.0, y, 86.0, row_h());
        l.skip(-pitch()).row("d", &Place::default());
        l.entries.last_mut().expect("d").frame = Frame::new(6.0, y, 86.0, row_h());
        l.tail(Section::List);
        let regions = list_regions(&l);
        (l, regions, plain_store())
    }

    /// `Outer` holds `Inner`, which holds `tabs`.
    fn nested_of(tabs: &[&str], after: Option<&str>) -> Built {
        let mut l = Scene::new(200.0);
        l.row("a", &Place::default());
        l.group("Outer", tabs, &Place::default(), false, |l, m| {
            let inner = Place {
                depth: 1,
                ..m.clone()
            };
            l.group("Inner", tabs, &inner, false, |l, n| {
                for id in tabs {
                    l.row(id, n);
                }
            });
        });
        if let Some(id) = after {
            l.row(id, &Place::default());
        }
        l.tail(Section::List);
        let regions = list_regions(&l);
        let mut store = plain_store();
        store.groups.insert("Inner".into(), vec!["Outer".into()]);
        for group in ["Outer", "Inner"] {
            store
                .group_tabs
                .insert(group.into(), tabs.iter().map(|t| (*t).to_owned()).collect());
        }
        (l, regions, store)
    }

    fn nested() -> Built {
        nested_of(&["x", "y"], Some("z"))
    }

    /// `equal heights`: `Inner` shows as tall as `Outer`.
    fn nested_equal() -> Built {
        let (mut l, regions, store) = nested();
        let outer = l.frame("g:Outer");
        l.entries
            .iter_mut()
            .find(|e| e.key == "g:Inner")
            .expect("Inner")
            .frame = outer;
        (l, regions, store)
    }

    fn emptied() -> Built {
        nested_of(&["x"], None)
    }

    /// `split overlap`: `b` sits 4 points under `a`.
    fn overlap() -> Built {
        let mut l = Scene::new(200.0);
        l.row("a", &Place::default()).row("b", &Place::default());
        let a = l.frame("t:a");
        l.entries.last_mut().expect("b").frame = Frame { y: a.y + 4.0, ..a };
        l.row("c", &Place::default()).tail(Section::List);
        let regions = list_regions(&l);
        (l, regions, plain_store())
    }

    /// `liveScene`: the live folders `L1` (Pull Requests) and `L2` (Documents) among the pinned rows.
    fn live() -> Built {
        let mut l = Scene::new(150.0);
        let pinned = Place::section(Section::PinnedRows);
        l.row("p1", &pinned)
            .live("L1", true, 2)
            .row("p2", &pinned)
            .live("L2", true, 0);
        l.tail(Section::PinnedGroups).skip(10.0);
        let list_top = l.y;
        l.row("a", &Place::default())
            .row("b", &Place::default())
            .tail(Section::List);
        let regions = regions_of(&[("pinnedGroups", 150.0, list_top), ("list", list_top, l.y)]);
        (l, regions, plain_store())
    }

    /// `tilesScene` (`dragTiles.test.mjs:16-44`): five or six tiles over the rows `a`, `b` and `c`.
    #[derive(Default)]
    struct Tiles {
        tiles: usize,
        balanced: bool,
        /// The first `folder` tiles make the folder `TF9` when there are two or more.
        folder: usize,
        panel: bool,
        empty_panel: bool,
        room: Option<f32>,
        scrolls: bool,
    }

    fn tiles_of(o: Tiles) -> (Scene, Mount) {
        let names: Vec<String> = (1..=o.tiles).map(|i| format!("t{i}")).collect();
        let folder = format!("folder:TF9={}", names[..o.folder].join(","));
        let loose = if o.folder > 1 { o.folder } else { 0 };
        let cells: Vec<&str> = (o.folder > 1)
            .then_some(folder.as_str())
            .into_iter()
            .chain(names[loose..].iter().map(String::as_str))
            .collect();
        let mut l = Scene::new(60.0);
        let grid = l.tiles(&cells, o.balanced);
        l.skip(20.0);
        let list_top = l.y;
        let d = Place::default();
        l.row("a", &d).row("b", &d).row("c", &d).tail(Section::List);
        let mut regions = vec![("tiles", grid)];
        regions.extend(regions_of(&[("list", list_top, l.y)]));
        let mut store = plain_store();
        store.settings.balanced_top_apps = o.balanced;
        store.tile_tabs = names.iter().cloned().collect();
        if o.panel {
            store.panel_open = true;
            let mut p = Scene::new(120.0);
            p.x = 26.0;
            p.width = 150.0;
            if !o.empty_panel {
                p.folder_members(&names[..o.folder]);
            }
            let h = if o.empty_panel { 120.0 } else { p.y - 100.0 };
            l.entries.extend(p.entries);
            regions.push(("folder", Frame::new(20.0, 110.0, 162.0, h)));
        }
        let m = Mount {
            regions,
            store,
            viewport: Frame::new(0.0, list_top - 4.0, 200.0, 600.0),
            tiles_room: o.room.unwrap_or(f32::INFINITY),
            tiles_fixed: !o.scrolls,
            ..Mount::default()
        };
        (l, m)
    }

    fn tiles5() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 5,
            ..Tiles::default()
        })
    }

    fn balanced5() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 5,
            balanced: true,
            ..Tiles::default()
        })
    }

    fn tiles6() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 6,
            ..Tiles::default()
        })
    }

    fn room_clip() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 3,
            room: Some(tile_h() + 10.0),
            ..Tiles::default()
        })
    }

    fn scrolling() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 5,
            scrolls: true,
            ..Tiles::default()
        })
    }

    fn empty_grid() -> (Scene, Mount) {
        tiles_of(Tiles::default())
    }

    fn folder6_3() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 6,
            folder: 3,
            ..Tiles::default()
        })
    }

    fn folder6_2() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 6,
            folder: 2,
            ..Tiles::default()
        })
    }

    fn panel() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 5,
            folder: 3,
            panel: true,
            ..Tiles::default()
        })
    }

    fn empty_panel() -> (Scene, Mount) {
        tiles_of(Tiles {
            tiles: 5,
            folder: 3,
            panel: true,
            empty_panel: true,
            ..Tiles::default()
        })
    }

    /// A step of a recorded tile path: a move, a tick of the clock in milliseconds, or a scroll of the list.
    enum Pt {
        Move(f32, f32),
        Tick(f64),
        Scroll(f32),
    }

    struct TileGolden {
        title: &'static str,
        scene: fn() -> (Scene, Mount),
        key: &'static str,
        from: (f32, f32),
        path: &'static [Pt],
        commit: bool,
        /// The label, the drop type, the gap key and the folder target after each step.
        steps: &'static [(
            &'static str,
            &'static str,
            Option<&'static str>,
            Option<&'static str>,
        )],
    }

    #[test]
    fn the_recorded_tile_paths_resolve_the_same_drops() {
        let mut failed = Vec::new();
        for g in TILES {
            let (l, m) = (g.scene)();
            let mut c = mount(&l.entries, m);
            let step = |label: String, c: &Controller| {
                let r = read(c);
                (
                    label,
                    drop_type(&r.drop.drop),
                    r.gap_key.clone(),
                    r.marks.folder_target.clone(),
                )
            };
            c.begin(g.key, g.from.0, g.from.1);
            let mut got = vec![step("begin".into(), &c)];
            let mut now = 0.0;
            for p in g.path {
                match *p {
                    Pt::Move(x, y) => {
                        c.move_to(x, y);
                        got.push(step(format!("move {x},{y}"), &c));
                    }
                    Pt::Tick(ms) => {
                        now += ms;
                        c.advance(now);
                    }
                    Pt::Scroll(y) => c.scroll_y = y,
                }
            }
            c.end(g.commit);
            assert_eq!(got.len(), g.steps.len(), "{}", g.title);
            let want = g.steps.iter().map(|w| {
                (
                    w.0.to_owned(),
                    w.1.to_owned(),
                    w.2.map(str::to_owned),
                    w.3.map(str::to_owned),
                )
            });
            if let Some((got, want)) = got.into_iter().zip(want).find(|(a, b)| a != b) {
                failed.push(format!("{}: {:?} != {:?}", g.title, got, want));
            }
        }
        assert!(
            failed.is_empty(),
            "{} traces differ:\n{}",
            failed.len(),
            failed.join("\n")
        );
    }

    /// The recorded paths of `fixtures/dragTiles.json` at 551d3c13c. Ardia names the folder `TF9`.
    const TILES: &[TileGolden] = &[
        TileGolden {
            title: "tile reorder",
            scene: tiles5,
            key: "t:t1",
            from: (26.0, 70.0),
            path: &[
                Pt::Move(178.0, 80.5),
                Pt::Move(76.0, 127.5),
                Pt::Move(54.0, 127.5),
                Pt::Move(24.0, 80.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t2"), None),
                ("move 178,80.5", "tabs", Some("t:t4"), None),
                ("move 76,127.5", "tabs", Some("t:t5"), None),
                ("move 54,127.5", "tabs", Some("t:t5"), None),
                ("move 24,80.5", "tabs", Some("t:t5"), None),
            ],
        },
        TileGolden {
            title: "tile sweep",
            scene: tiles5,
            key: "t:t3",
            from: (150.0, 70.0),
            path: &[
                Pt::Move(14.0, 80.5),
                Pt::Move(54.0, 80.5),
                Pt::Move(76.0, 80.5),
                Pt::Move(116.0, 80.5),
                Pt::Move(138.0, 80.5),
                Pt::Move(178.0, 80.5),
                Pt::Move(14.0, 127.5),
                Pt::Move(54.0, 127.5),
                Pt::Move(76.0, 127.5),
                Pt::Move(116.0, 127.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t4"), None),
                ("move 14,80.5", "tabs", Some("t:t1"), None),
                ("move 54,80.5", "tabs", Some("t:t1"), None),
                ("move 76,80.5", "tabs", Some("t:t1"), None),
                ("move 116,80.5", "tabs", Some("t:t2"), None),
                ("move 138,80.5", "tabs", Some("t:t2"), None),
                ("move 178,80.5", "tabs", Some("t:t4"), None),
                ("move 14,127.5", "tabs", Some("t:t4"), None),
                ("move 54,127.5", "tabs", Some("t:t5"), None),
                ("move 76,127.5", "tabs", Some("t:t5"), None),
                ("move 116,127.5", "tabs", Some("tail:tiles"), None),
            ],
        },
        TileGolden {
            title: "balanced sweep",
            scene: balanced5,
            key: "t:t3",
            from: (150.0, 70.0),
            path: &[
                Pt::Move(14.0, 80.5),
                Pt::Move(54.0, 80.5),
                Pt::Move(76.0, 80.5),
                Pt::Move(116.0, 80.5),
                Pt::Move(138.0, 80.5),
                Pt::Move(178.0, 80.5),
                Pt::Move(14.0, 127.5),
                Pt::Move(54.0, 127.5),
                Pt::Move(76.0, 127.5),
                Pt::Move(116.0, 127.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t4"), None),
                ("move 14,80.5", "tabs", Some("t:t1"), None),
                ("move 54,80.5", "tabs", Some("t:t1"), None),
                ("move 76,80.5", "tabs", Some("t:t1"), None),
                ("move 116,80.5", "tabs", Some("t:t2"), None),
                ("move 138,80.5", "tabs", Some("t:t2"), None),
                ("move 178,80.5", "tabs", Some("t:t4"), None),
                ("move 14,127.5", "tabs", Some("t:t4"), None),
                ("move 54,127.5", "tabs", Some("t:t5"), None),
                ("move 76,127.5", "tabs", Some("t:t5"), None),
                ("move 116,127.5", "tabs", Some("tail:tiles"), None),
            ],
        },
        TileGolden {
            title: "row into tiles",
            scene: tiles6,
            key: "t:c",
            from: (26.0, 252.0),
            path: &[
                Pt::Move(60.0, 260.0),
                Pt::Move(60.0, 200.0),
                Pt::Move(14.0, 80.5),
                Pt::Move(54.0, 80.5),
                Pt::Move(138.0, 80.5),
                Pt::Move(178.0, 80.5),
                Pt::Move(138.0, 127.5),
                Pt::Move(178.0, 127.5),
                Pt::Move(150.0, 130.0),
                Pt::Move(60.0, 200.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,260", "tabs", Some("tail:list"), None),
                ("move 60,200", "tabs", Some("t:b"), None),
                ("move 14,80.5", "tabs", Some("t:t1"), None),
                ("move 54,80.5", "tabs", Some("t:t1"), None),
                ("move 138,80.5", "tabs", Some("t:t2"), None),
                ("move 178,80.5", "tabs", Some("t:t3"), None),
                ("move 138,127.5", "tabs", Some("t:t5"), None),
                ("move 178,127.5", "tabs", Some("t:t6"), None),
                ("move 150,130", "tabs", Some("t:t6"), None),
                ("move 60,200", "tabs", Some("tail:tiles"), None),
            ],
        },
        TileGolden {
            title: "room clip",
            scene: room_clip,
            key: "t:c",
            from: (26.0, 205.0),
            path: &[
                Pt::Move(14.0, 80.5),
                Pt::Move(178.0, 80.5),
                Pt::Move(60.0, 300.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 14,80.5", "tabs", Some("t:t1"), None),
                ("move 178,80.5", "tabs", Some("t:t3"), None),
                ("move 60,300", "tabs", Some("tail:list"), None),
            ],
        },
        TileGolden {
            title: "scrolling grid",
            scene: scrolling,
            key: "t:t1",
            from: (26.0, 70.0),
            path: &[
                Pt::Move(178.0, 80.5),
                Pt::Scroll(30.0),
                Pt::Move(178.0, 80.5),
                Pt::Move(178.0, 50.5),
                Pt::Move(60.0, 300.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t2"), None),
                ("move 178,80.5", "tabs", Some("t:t4"), None),
                ("move 178,80.5", "tabs", Some("tail:tiles"), None),
                ("move 178,50.5", "tabs", Some("t:t5"), None),
                ("move 60,300", "tabs", Some("tail:list"), None),
            ],
        },
        TileGolden {
            title: "empty grid",
            scene: empty_grid,
            key: "t:c",
            from: (26.0, 205.0),
            path: &[
                Pt::Move(60.0, 200.0),
                Pt::Move(60.0, 120.0),
                Pt::Move(60.0, 80.0),
                Pt::Move(60.0, 61.0),
                Pt::Move(60.0, 200.0),
                Pt::Move(60.0, 70.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,200", "tabs", Some("tail:list"), None),
                ("move 60,120", "tabs", Some("t:a"), None),
                ("move 60,80", "tabs", Some("tail:tiles"), None),
                ("move 60,61", "tabs", Some("tail:tiles"), None),
                ("move 60,200", "tabs", Some("t:b"), None),
                ("move 60,70", "tabs", Some("tail:tiles"), None),
            ],
        },
        TileGolden {
            title: "folder tile reorder",
            scene: folder6_3,
            key: "tf:TF9",
            from: (26.0, 70.0),
            path: &[
                Pt::Move(76.0, 80.5),
                Pt::Move(54.0, 127.5),
                Pt::Move(158.0, 80.5),
                Pt::Move(60.0, 300.0),
                Pt::Move(14.0, 127.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t4"), None),
                ("move 76,80.5", "tabs", Some("t:t4"), None),
                ("move 54,127.5", "tabs", Some("tail:tiles"), None),
                ("move 158,80.5", "tabs", Some("tail:tiles"), None),
                ("move 60,300", "tabs", Some("tail:list"), None),
                ("move 14,127.5", "tabs", Some("t:a"), None),
            ],
        },
        TileGolden {
            title: "hold to fold",
            scene: tiles5,
            key: "t:t1",
            from: (26.0, 70.0),
            path: &[
                Pt::Move(158.0, 80.5),
                Pt::Tick(399.0),
                Pt::Move(159.0, 80.5),
                Pt::Tick(1.0),
                Pt::Move(160.0, 80.5),
                Pt::Move(180.4, 80.5),
                Pt::Move(34.0, 127.5),
                Pt::Tick(200.0),
                Pt::Move(96.0, 127.5),
                Pt::Tick(399.0),
                Pt::Move(97.0, 127.5),
                Pt::Tick(1.0),
                Pt::Move(97.0, 127.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t2"), None),
                ("move 158,80.5", "tabs", Some("t:t2"), None),
                ("move 159,80.5", "tabs", Some("t:t2"), None),
                ("move 160,80.5", "folder", Some("t:t2"), Some("t:t3")),
                ("move 180.4,80.5", "folder", Some("t:t2"), Some("t:t3")),
                ("move 34,127.5", "tabs", Some("t:t2"), None),
                ("move 96,127.5", "tabs", Some("t:t2"), None),
                ("move 97,127.5", "tabs", Some("t:t2"), None),
                ("move 97,127.5", "folder", Some("t:t2"), Some("t:t5")),
            ],
        },
        TileGolden {
            title: "hold reach",
            scene: tiles5,
            key: "t:t1",
            from: (26.0, 70.0),
            path: &[
                Pt::Move(141.76, 80.5),
                Pt::Move(140.64, 80.5),
                Pt::Move(152.4, 80.5),
                Pt::Tick(400.0),
                Pt::Move(152.4, 80.5),
                Pt::Move(135.6, 80.5),
                Pt::Move(133.36, 80.5),
                Pt::Move(132.24, 80.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t2"), None),
                ("move 141.76,80.5", "tabs", Some("t:t2"), None),
                ("move 140.64,80.5", "tabs", Some("t:t3"), None),
                ("move 152.4,80.5", "tabs", Some("t:t3"), None),
                ("move 152.4,80.5", "folder", Some("t:t3"), Some("t:t3")),
                ("move 135.6,80.5", "folder", Some("t:t3"), Some("t:t3")),
                ("move 133.36,80.5", "folder", Some("t:t3"), Some("t:t3")),
                ("move 132.24,80.5", "tabs", Some("t:t3"), None),
            ],
        },
        TileGolden {
            title: "tile onto folder",
            scene: folder6_2,
            key: "t:t4",
            from: (150.0, 70.0),
            path: &[Pt::Move(34.0, 80.5), Pt::Move(36.0, 80.5)],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t5"), None),
                ("move 34,80.5", "folder", Some("t:t5"), Some("tf:TF9")),
                ("move 36,80.5", "folder", Some("t:t5"), Some("tf:TF9")),
            ],
        },
        TileGolden {
            title: "row onto folder",
            scene: folder6_2,
            key: "t:a",
            from: (26.0, 178.0),
            path: &[Pt::Move(34.0, 80.5), Pt::Move(36.0, 80.5)],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:b"), None),
                ("move 34,80.5", "folder", Some("t:b"), Some("tf:TF9")),
                ("move 36,80.5", "folder", Some("t:b"), Some("tf:TF9")),
            ],
        },
        TileGolden {
            title: "folder over tile",
            scene: folder6_2,
            key: "tf:TF9",
            from: (26.0, 70.0),
            path: &[
                Pt::Move(158.0, 80.5),
                Pt::Tick(500.0),
                Pt::Move(159.0, 80.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:t3"), None),
                ("move 158,80.5", "tabs", Some("t:t5"), None),
                ("move 159,80.5", "tabs", Some("t:t5"), None),
            ],
        },
        TileGolden {
            title: "panel reorder",
            scene: panel,
            key: "fm:t1",
            from: (46.0, 130.0),
            path: &[
                Pt::Move(101.0, 184.0),
                Pt::Move(101.0, 221.0),
                Pt::Move(101.0, 241.0),
            ],
            commit: true,
            steps: &[
                ("begin", "folder", Some("fm:t2"), None),
                ("move 101,184", "folder", Some("fm:t3"), None),
                ("move 101,221", "folder", Some("tail:folder"), None),
                ("move 101,241", "folder", Some("tail:folder"), None),
            ],
        },
        TileGolden {
            title: "panel leave",
            scene: panel,
            key: "fm:t1",
            from: (46.0, 130.0),
            path: &[
                Pt::Move(101.0, 184.0),
                Pt::Move(60.0, 330.0),
                Pt::Move(101.0, 184.0),
                Pt::Move(101.0, 241.0),
                Pt::Move(60.0, 300.0),
            ],
            commit: true,
            steps: &[
                ("begin", "folder", Some("fm:t2"), None),
                ("move 101,184", "folder", Some("fm:t3"), None),
                ("move 60,330", "tabs", Some("tail:list"), None),
                ("move 101,184", "tabs", Some("t:c"), None),
                ("move 101,241", "tabs", Some("t:c"), None),
                ("move 60,300", "tabs", Some("tail:list"), None),
            ],
        },
        TileGolden {
            title: "panel cancel",
            scene: panel,
            key: "fm:t2",
            from: (46.0, 167.0),
            path: &[Pt::Move(60.0, 300.0), Pt::Move(101.0, 137.0)],
            commit: false,
            steps: &[
                ("begin", "folder", Some("fm:t3"), None),
                ("move 60,300", "tabs", Some("tail:list"), None),
                ("move 101,137", "tabs", Some("t:a"), None),
            ],
        },
        TileGolden {
            title: "empty panel",
            scene: empty_panel,
            key: "t:c",
            from: (26.0, 205.0),
            path: &[
                Pt::Move(60.0, 300.0),
                Pt::Move(100.0, 150.0),
                Pt::Move(100.0, 220.0),
                Pt::Move(100.0, 290.0),
            ],
            commit: true,
            steps: &[
                ("begin", "none", None, None),
                ("move 60,300", "tabs", Some("tail:list"), None),
                ("move 100,150", "none", None, None),
                ("move 100,220", "none", None, None),
                ("move 100,290", "tabs", Some("tail:list"), None),
            ],
        },
        TileGolden {
            title: "row into panel",
            scene: panel,
            key: "t:c",
            from: (26.0, 205.0),
            path: &[
                Pt::Move(60.0, 300.0),
                Pt::Move(100.0, 125.0),
                Pt::Move(100.0, 175.0),
                Pt::Move(100.0, 222.0),
                Pt::Move(100.0, 300.0),
            ],
            commit: true,
            steps: &[
                ("begin", "folder", Some("fm:t3"), None),
                ("move 60,300", "tabs", Some("tail:list"), None),
                ("move 100,125", "folder", Some("fm:t1"), None),
                ("move 100,175", "folder", Some("fm:t2"), None),
                ("move 100,222", "folder", Some("fm:t3"), None),
                ("move 100,300", "tabs", Some("tail:list"), None),
            ],
        },
    ];

    /// The `type` of a drop, as Ardia names it.
    pub(super) fn drop_type(drop: &Drop) -> String {
        let debug = format!("{drop:?}");
        let name = debug.split([' ', '{', '(']).next().unwrap_or_default();
        let mut chars = name.chars();
        chars.next().map_or_else(String::new, |c| {
            c.to_ascii_lowercase().to_string() + chars.as_str()
        })
    }

    fn step_of(
        label: &str,
        r: &Read,
    ) -> (String, String, Option<String>, Option<(String, String)>) {
        let split = r.marks.split.as_ref().map(|s| {
            let side = if s.side == SplitHalfMarkSide::Left {
                "left"
            } else {
                "right"
            };
            (s.key.clone(), side.to_owned())
        });
        (
            label.to_owned(),
            drop_type(&r.drop.drop),
            r.gap_key.clone(),
            split,
        )
    }

    #[test]
    fn the_recorded_zone_paths_resolve_the_same_drops() {
        let mut failed = Vec::new();
        for g in GOLDEN {
            let (l, regions, store) = (g.scene)();
            let mut c = mount(
                &l.entries,
                Mount {
                    regions,
                    store,
                    viewport: g.viewport.unwrap_or(Mount::default().viewport),
                    ..Mount::default()
                },
            );
            let t = Trace::record(&mut c, g.key, g.from, g.path);
            c.end(g.commit);
            assert_eq!(t.steps.len(), g.steps.len(), "{}", g.title);
            for (i, ((label, r), want)) in t.steps.iter().zip(g.steps).enumerate() {
                let label = if i == 0 { "begin" } else { label.as_str() };
                let got = step_of(label, r);
                let want = (
                    want.0.to_owned(),
                    want.1.to_owned(),
                    want.2.map(str::to_owned),
                    want.3.map(|(k, s)| (k.to_owned(), s.to_owned())),
                );
                if got != want {
                    failed.push(format!("{}: {:?} != {:?}", g.title, got, want));
                    break;
                }
            }
        }
        assert!(
            failed.is_empty(),
            "{} traces differ:\n{}",
            failed.len(),
            failed.join("\n")
        );
    }

    const GOLDEN: &[Golden] = &[
        Golden {
            title: "list row sweep",
            scene: mixed,
            viewport: None,
            key: "t:c",
            from: (26.0, 614.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                (
                    "move 60,590",
                    "split",
                    Some("tail:list"),
                    Some(("s:SP", "left")),
                ),
                ("move 60,560", "tabs", Some("s:SP"), None),
                ("move 60,530", "tabs", Some("t:b"), None),
                ("move 60,500", "tabs", Some("t:g2"), None),
                ("move 60,480", "split", Some("t:g2"), Some(("t:h1", "left"))),
                ("move 60,460", "tabs", Some("t:h1"), None),
                ("move 60,440", "tabs", Some("t:h1"), None),
                ("move 60,420", "tabs", Some("g:H"), None),
                ("move 60,405", "split", Some("g:H"), Some(("t:g1", "left"))),
                ("move 60,390", "tabs", Some("t:g1"), None),
                ("move 60,375", "tabs", Some("t:g1"), None),
                ("move 60,360", "tabs", Some("g:G"), None),
                ("move 60,345", "tabs", Some("g:G"), None),
                ("move 60,330", "split", Some("g:G"), Some(("t:a", "left"))),
                ("move 60,315", "tabs", Some("t:a"), None),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                (
                    "move 60,285",
                    "split",
                    Some("tail:pinnedGroups"),
                    Some(("t:pg1", "left")),
                ),
                (
                    "move 60,270",
                    "split",
                    Some("tail:pinnedGroups"),
                    Some(("t:pg1", "left")),
                ),
                ("move 60,255", "tabs", Some("t:pg1"), None),
                ("move 60,240", "tabs", Some("g:PG"), None),
                ("move 60,215", "tabs", Some("g:PG"), None),
                ("move 60,200", "split", Some("g:PG"), Some(("t:p2", "left"))),
                ("move 60,185", "tabs", Some("t:p2"), None),
                ("move 60,160", "split", Some("t:p2"), Some(("t:p1", "left"))),
                ("move 60,140", "tabs", Some("t:p1"), None),
                ("move 60,140", "tabs", Some("t:p1"), None),
                ("move 60,160", "tabs", Some("t:p1"), None),
                ("move 60,185", "tabs", Some("t:p1"), None),
                ("move 60,200", "split", Some("t:p1"), Some(("t:p1", "left"))),
                ("move 60,215", "tabs", Some("t:p2"), None),
                ("move 60,240", "split", Some("t:p2"), Some(("t:p2", "left"))),
                ("move 60,255", "tabs", Some("g:PG"), None),
                ("move 60,270", "tabs", Some("g:PG"), None),
                ("move 60,285", "tabs", Some("t:pg1"), None),
                ("move 60,300", "tabs", Some("t:pg1"), None),
                (
                    "move 60,315",
                    "split",
                    Some("t:pg1"),
                    Some(("t:pg1", "left")),
                ),
                ("move 60,330", "tabs", Some("tail:group:PG"), None),
            ],
        },
        Golden {
            title: "list row cancelled",
            scene: mixed,
            viewport: None,
            key: "t:c",
            from: (26.0, 614.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
            ],
            commit: false,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                (
                    "move 60,590",
                    "split",
                    Some("tail:list"),
                    Some(("s:SP", "left")),
                ),
                ("move 60,560", "tabs", Some("s:SP"), None),
                ("move 60,530", "tabs", Some("t:b"), None),
                ("move 60,500", "tabs", Some("t:g2"), None),
                ("move 60,480", "split", Some("t:g2"), Some(("t:h1", "left"))),
                ("move 60,460", "tabs", Some("t:h1"), None),
                ("move 60,440", "tabs", Some("t:h1"), None),
                ("move 60,420", "tabs", Some("g:H"), None),
                ("move 60,405", "split", Some("g:H"), Some(("t:g1", "left"))),
                ("move 60,390", "tabs", Some("t:g1"), None),
                ("move 60,375", "tabs", Some("t:g1"), None),
                ("move 60,360", "tabs", Some("g:G"), None),
                ("move 60,345", "tabs", Some("g:G"), None),
            ],
        },
        Golden {
            title: "group sweep",
            scene: mixed,
            viewport: None,
            key: "g:G",
            from: (26.0, 355.0),
            path: &[
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
                (60.0, 405.0),
                (60.0, 420.0),
                (60.0, 440.0),
                (60.0, 460.0),
                (60.0, 480.0),
                (60.0, 500.0),
                (60.0, 530.0),
                (60.0, 560.0),
                (60.0, 590.0),
                (60.0, 620.0),
                (60.0, 650.0),
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "group", Some("t:b"), None),
                ("move 60,140", "group", Some("t:p1"), None),
                ("move 60,160", "group", Some("t:p1"), None),
                ("move 60,185", "group", Some("t:p1"), None),
                ("move 60,200", "group", Some("t:p1"), None),
                ("move 60,215", "group", Some("t:p2"), None),
                ("move 60,240", "group", Some("t:p2"), None),
                ("move 60,255", "group", Some("g:PG"), None),
                ("move 60,270", "group", None, None),
                ("move 60,285", "group", Some("tail:group:PG"), None),
                ("move 60,300", "group", Some("tail:pinnedGroups"), None),
                ("move 60,315", "group", Some("t:a"), None),
                ("move 60,330", "group", Some("t:a"), None),
                ("move 60,345", "group", Some("t:a"), None),
                ("move 60,360", "group", Some("t:a"), None),
                ("move 60,375", "group", Some("t:b"), None),
                ("move 60,390", "group", Some("t:b"), None),
                ("move 60,405", "group", Some("s:SP"), None),
                ("move 60,420", "group", Some("s:SP"), None),
                ("move 60,440", "group", Some("t:c"), None),
                ("move 60,460", "group", Some("t:c"), None),
                ("move 60,480", "group", Some("tail:list"), None),
                ("move 60,500", "group", Some("tail:list"), None),
                ("move 60,530", "group", Some("tail:list"), None),
                ("move 60,560", "group", Some("tail:list"), None),
                ("move 60,590", "group", Some("tail:list"), None),
                ("move 60,620", "group", Some("tail:list"), None),
                ("move 60,650", "group", Some("tail:list"), None),
                ("move 60,650", "group", Some("tail:list"), None),
                ("move 60,620", "group", Some("tail:list"), None),
                ("move 60,590", "group", Some("tail:list"), None),
                ("move 60,560", "group", Some("tail:list"), None),
                ("move 60,530", "group", Some("tail:list"), None),
                ("move 60,500", "group", Some("tail:list"), None),
                ("move 60,480", "group", Some("tail:list"), None),
                ("move 60,460", "group", Some("tail:list"), None),
                ("move 60,440", "group", Some("tail:list"), None),
                ("move 60,420", "group", Some("t:c"), None),
                ("move 60,405", "group", Some("t:c"), None),
                ("move 60,390", "group", Some("s:SP"), None),
                ("move 60,375", "group", Some("s:SP"), None),
                ("move 60,360", "group", Some("t:b"), None),
                ("move 60,345", "group", Some("t:b"), None),
                ("move 60,330", "group", Some("t:b"), None),
                ("move 60,315", "group", Some("t:a"), None),
                ("move 60,300", "group", Some("tail:pinnedGroups"), None),
                ("move 60,285", "group", Some("tail:group:PG"), None),
                ("move 60,270", "group", Some("t:pg1"), None),
                ("move 60,255", "group", Some("t:pg1"), None),
                ("move 60,240", "group", None, None),
                ("move 60,215", "group", Some("g:PG"), None),
                ("move 60,200", "group", Some("t:p2"), None),
                ("move 60,185", "group", Some("t:p2"), None),
                ("move 60,160", "group", Some("t:p1"), None),
                ("move 60,140", "group", Some("t:p1"), None),
            ],
        },
        Golden {
            title: "nested group sweep",
            scene: mixed,
            viewport: None,
            key: "g:H",
            from: (42.0, 429.0),
            path: &[
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
                (60.0, 405.0),
                (60.0, 420.0),
                (60.0, 440.0),
                (60.0, 460.0),
                (60.0, 480.0),
                (60.0, 500.0),
                (60.0, 530.0),
                (60.0, 560.0),
                (60.0, 590.0),
                (60.0, 620.0),
                (60.0, 650.0),
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
            ],
            commit: true,
            steps: &[
                ("begin", "group", Some("t:g2"), None),
                ("move 60,140", "group", Some("t:p1"), None),
                ("move 60,160", "group", Some("t:p1"), None),
                ("move 60,185", "group", Some("t:p1"), None),
                ("move 60,200", "group", Some("t:p1"), None),
                ("move 60,215", "group", Some("t:p2"), None),
                ("move 60,240", "group", Some("t:p2"), None),
                ("move 60,255", "group", Some("g:PG"), None),
                ("move 60,270", "group", None, None),
                ("move 60,285", "group", Some("tail:group:PG"), None),
                ("move 60,300", "group", Some("tail:pinnedGroups"), None),
                ("move 60,315", "group", Some("t:a"), None),
                ("move 60,330", "group", Some("t:a"), None),
                ("move 60,345", "group", Some("t:a"), None),
                ("move 60,360", "group", Some("t:a"), None),
                ("move 60,375", "group", Some("g:G"), None),
                ("move 60,390", "group", None, None),
                ("move 60,405", "group", Some("t:g2"), None),
                ("move 60,420", "group", Some("t:g2"), None),
                ("move 60,440", "group", Some("t:g2"), None),
                ("move 60,460", "group", Some("t:g2"), None),
                ("move 60,480", "group", Some("tail:group:G"), None),
                ("move 60,500", "group", Some("t:b"), None),
                ("move 60,530", "group", Some("s:SP"), None),
                ("move 60,560", "group", Some("t:c"), None),
                ("move 60,590", "group", Some("tail:list"), None),
                ("move 60,620", "group", Some("tail:list"), None),
                ("move 60,650", "group", Some("tail:list"), None),
                ("move 60,650", "group", Some("tail:list"), None),
                ("move 60,620", "group", Some("tail:list"), None),
                ("move 60,590", "group", Some("tail:list"), None),
                ("move 60,560", "group", Some("tail:list"), None),
                ("move 60,530", "group", Some("t:c"), None),
                ("move 60,500", "group", Some("s:SP"), None),
                ("move 60,480", "group", Some("s:SP"), None),
                ("move 60,460", "group", Some("t:b"), None),
                ("move 60,440", "group", Some("tail:group:G"), None),
                ("move 60,420", "group", Some("t:g2"), None),
                ("move 60,405", "group", Some("t:g2"), None),
                ("move 60,390", "group", Some("t:g1"), None),
                ("move 60,375", "group", Some("t:g1"), None),
                ("move 60,360", "group", None, None),
                ("move 60,345", "group", Some("g:G"), None),
                ("move 60,330", "group", Some("g:G"), None),
                ("move 60,315", "group", Some("t:a"), None),
                ("move 60,300", "group", Some("tail:pinnedGroups"), None),
            ],
        },
        Golden {
            title: "split sweep",
            scene: mixed,
            viewport: None,
            key: "s:SP",
            from: (26.0, 577.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:c"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                ("move 60,590", "tabs", Some("tail:list"), None),
                ("move 60,560", "tabs", Some("t:c"), None),
                ("move 60,530", "tabs", Some("t:b"), None),
                ("move 60,500", "tabs", Some("t:g2"), None),
                ("move 60,480", "tabs", Some("tail:group:H"), None),
                ("move 60,460", "tabs", Some("t:h1"), None),
                ("move 60,440", "tabs", Some("t:h1"), None),
                ("move 60,420", "tabs", Some("g:H"), None),
                ("move 60,405", "tabs", Some("g:H"), None),
                ("move 60,390", "tabs", Some("t:g1"), None),
                ("move 60,375", "tabs", Some("t:g1"), None),
                ("move 60,360", "tabs", Some("g:G"), None),
                ("move 60,345", "tabs", Some("g:G"), None),
                ("move 60,330", "tabs", Some("g:G"), None),
                ("move 60,315", "tabs", Some("t:a"), None),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,285", "tabs", Some("tail:group:PG"), None),
                ("move 60,270", "tabs", Some("t:pg1"), None),
                ("move 60,255", "tabs", Some("t:pg1"), None),
                ("move 60,240", "tabs", Some("g:PG"), None),
                ("move 60,215", "tabs", Some("g:PG"), None),
                ("move 60,200", "tabs", Some("t:p2"), None),
                ("move 60,185", "tabs", Some("t:p2"), None),
                ("move 60,160", "tabs", Some("t:p1"), None),
                ("move 60,140", "tabs", Some("t:p1"), None),
                ("move 60,140", "tabs", Some("t:p1"), None),
                ("move 60,160", "tabs", Some("t:p1"), None),
                ("move 60,185", "tabs", Some("t:p1"), None),
                ("move 60,200", "tabs", Some("t:p1"), None),
                ("move 60,215", "tabs", Some("t:p2"), None),
                ("move 60,240", "tabs", Some("t:p2"), None),
                ("move 60,255", "tabs", Some("g:PG"), None),
                ("move 60,270", "tabs", Some("g:PG"), None),
                ("move 60,285", "tabs", Some("t:pg1"), None),
                ("move 60,300", "tabs", Some("t:pg1"), None),
                ("move 60,315", "tabs", Some("tail:group:PG"), None),
                ("move 60,330", "tabs", Some("t:a"), None),
                ("move 60,345", "tabs", Some("t:a"), None),
                ("move 60,360", "tabs", Some("t:a"), None),
                ("move 60,375", "tabs", Some("g:G"), None),
                ("move 60,390", "tabs", Some("g:G"), None),
            ],
        },
        Golden {
            title: "pinned row sweep",
            scene: mixed,
            viewport: None,
            key: "t:p1",
            from: (26.0, 160.0),
            path: &[
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
                (60.0, 405.0),
                (60.0, 420.0),
                (60.0, 440.0),
                (60.0, 460.0),
                (60.0, 480.0),
                (60.0, 500.0),
                (60.0, 530.0),
                (60.0, 560.0),
                (60.0, 590.0),
                (60.0, 620.0),
                (60.0, 650.0),
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:p2"), None),
                ("move 60,140", "tabs", Some("t:p2"), None),
                ("move 60,160", "tabs", Some("t:p2"), None),
                ("move 60,185", "tabs", Some("t:p2"), None),
                ("move 60,200", "split", Some("t:p2"), Some(("t:p2", "left"))),
                ("move 60,215", "tabs", Some("g:PG"), None),
                ("move 60,240", "tabs", Some("g:PG"), None),
                ("move 60,255", "tabs", Some("t:pg1"), None),
                (
                    "move 60,270",
                    "split",
                    Some("t:pg1"),
                    Some(("t:pg1", "left")),
                ),
                (
                    "move 60,285",
                    "split",
                    Some("t:pg1"),
                    Some(("t:pg1", "left")),
                ),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,315", "tabs", Some("t:a"), None),
                ("move 60,330", "split", Some("t:a"), Some(("t:a", "left"))),
                ("move 60,345", "tabs", Some("g:G"), None),
                ("move 60,360", "tabs", Some("g:G"), None),
                ("move 60,375", "tabs", Some("t:g1"), None),
                ("move 60,390", "tabs", Some("t:g1"), None),
                ("move 60,405", "split", Some("t:g1"), Some(("t:g1", "left"))),
                ("move 60,420", "tabs", Some("g:H"), None),
                ("move 60,440", "tabs", Some("t:h1"), None),
                ("move 60,460", "tabs", Some("t:h1"), None),
                ("move 60,480", "split", Some("t:h1"), Some(("t:h1", "left"))),
                ("move 60,500", "tabs", Some("t:g2"), None),
                ("move 60,530", "tabs", Some("t:b"), None),
                ("move 60,560", "tabs", Some("s:SP"), None),
                ("move 60,590", "split", Some("s:SP"), Some(("s:SP", "left"))),
                ("move 60,620", "split", Some("s:SP"), Some(("t:c", "left"))),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                (
                    "move 60,590",
                    "split",
                    Some("tail:list"),
                    Some(("t:c", "left")),
                ),
                ("move 60,560", "tabs", Some("t:c"), None),
                ("move 60,530", "tabs", Some("s:SP"), None),
                ("move 60,500", "tabs", Some("t:b"), None),
                ("move 60,480", "split", Some("t:b"), Some(("t:g2", "left"))),
                ("move 60,460", "tabs", Some("t:g2"), None),
                ("move 60,440", "split", Some("t:g2"), Some(("t:h1", "left"))),
                ("move 60,420", "tabs", Some("t:h1"), None),
                ("move 60,405", "tabs", Some("t:h1"), None),
                ("move 60,390", "tabs", Some("g:H"), None),
                ("move 60,375", "tabs", Some("g:H"), None),
                ("move 60,360", "split", Some("g:H"), Some(("t:g1", "left"))),
                ("move 60,345", "tabs", Some("t:g1"), None),
                ("move 60,330", "tabs", Some("t:g1"), None),
                ("move 60,315", "tabs", Some("g:G"), None),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,285", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,270", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,255", "tabs", Some("tail:group:PG"), None),
                (
                    "move 60,240",
                    "split",
                    Some("tail:group:PG"),
                    Some(("t:pg1", "left")),
                ),
                ("move 60,215", "tabs", Some("t:pg1"), None),
                ("move 60,200", "tabs", Some("g:PG"), None),
                ("move 60,185", "tabs", Some("g:PG"), None),
                ("move 60,160", "split", Some("g:PG"), Some(("t:p2", "left"))),
                ("move 60,140", "tabs", Some("t:p2"), None),
            ],
        },
        Golden {
            title: "member sweep",
            scene: mixed,
            viewport: None,
            key: "t:h1",
            from: (58.0, 466.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
                (60.0, 405.0),
                (60.0, 420.0),
                (60.0, 440.0),
                (60.0, 460.0),
                (60.0, 480.0),
                (60.0, 500.0),
                (60.0, 530.0),
                (60.0, 560.0),
                (60.0, 590.0),
                (60.0, 620.0),
                (60.0, 650.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:group:H"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                (
                    "move 60,590",
                    "split",
                    Some("tail:list"),
                    Some(("t:c", "left")),
                ),
                ("move 60,560", "tabs", Some("t:c"), None),
                ("move 60,530", "tabs", Some("s:SP"), None),
                ("move 60,500", "tabs", Some("t:b"), None),
                ("move 60,480", "split", Some("t:b"), Some(("t:g2", "left"))),
                ("move 60,460", "tabs", Some("t:g2"), None),
                ("move 60,440", "tabs", Some("tail:group:H"), None),
                ("move 60,420", "tabs", Some("g:H"), None),
                ("move 60,405", "split", Some("g:H"), Some(("t:g1", "left"))),
                ("move 60,390", "tabs", Some("t:g1"), None),
                ("move 60,375", "tabs", Some("t:g1"), None),
                ("move 60,360", "tabs", Some("g:G"), None),
                ("move 60,345", "tabs", Some("g:G"), None),
                ("move 60,330", "split", Some("g:G"), Some(("t:a", "left"))),
                ("move 60,315", "tabs", Some("t:a"), None),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                (
                    "move 60,285",
                    "split",
                    Some("tail:pinnedGroups"),
                    Some(("t:pg1", "left")),
                ),
                (
                    "move 60,270",
                    "split",
                    Some("tail:pinnedGroups"),
                    Some(("t:pg1", "left")),
                ),
                ("move 60,255", "tabs", Some("t:pg1"), None),
                ("move 60,240", "tabs", Some("g:PG"), None),
                ("move 60,215", "tabs", Some("g:PG"), None),
                ("move 60,200", "split", Some("g:PG"), Some(("t:p2", "left"))),
                ("move 60,185", "tabs", Some("t:p2"), None),
                ("move 60,160", "split", Some("t:p2"), Some(("t:p1", "left"))),
                ("move 60,140", "tabs", Some("t:p1"), None),
                ("move 60,140", "tabs", Some("t:p1"), None),
                ("move 60,160", "tabs", Some("t:p1"), None),
                ("move 60,185", "tabs", Some("t:p1"), None),
                ("move 60,200", "split", Some("t:p1"), Some(("t:p1", "left"))),
                ("move 60,215", "tabs", Some("t:p2"), None),
                ("move 60,240", "split", Some("t:p2"), Some(("t:p2", "left"))),
                ("move 60,255", "tabs", Some("g:PG"), None),
                ("move 60,270", "tabs", Some("g:PG"), None),
                ("move 60,285", "tabs", Some("t:pg1"), None),
                ("move 60,300", "tabs", Some("t:pg1"), None),
                (
                    "move 60,315",
                    "split",
                    Some("t:pg1"),
                    Some(("t:pg1", "left")),
                ),
                ("move 60,330", "tabs", Some("tail:group:PG"), None),
                ("move 60,345", "tabs", Some("t:a"), None),
                ("move 60,360", "split", Some("t:a"), Some(("t:a", "left"))),
                ("move 60,375", "tabs", Some("g:G"), None),
                ("move 60,390", "tabs", Some("g:G"), None),
                ("move 60,405", "tabs", Some("t:g1"), None),
                ("move 60,420", "tabs", Some("t:g1"), None),
                ("move 60,440", "split", Some("t:g1"), Some(("t:g1", "left"))),
                ("move 60,460", "tabs", Some("g:H"), None),
                ("move 60,480", "tabs", Some("tail:group:H"), None),
                ("move 60,500", "tabs", Some("t:g2"), None),
                ("move 60,530", "tabs", Some("t:b"), None),
                ("move 60,560", "tabs", Some("s:SP"), None),
                ("move 60,590", "split", Some("s:SP"), Some(("s:SP", "left"))),
                ("move 60,620", "split", Some("s:SP"), Some(("t:c", "left"))),
                ("move 60,650", "tabs", Some("tail:list"), None),
            ],
        },
        Golden {
            title: "collapsed header",
            scene: mixed_collapsed_h,
            viewport: None,
            key: "t:c",
            from: (26.0, 577.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                ("move 60,590", "tabs", Some("tail:list"), None),
                ("move 60,560", "tabs", Some("tail:list"), None),
                ("move 60,530", "tabs", Some("s:SP"), None),
                ("move 60,500", "tabs", Some("t:b"), None),
                ("move 60,480", "split", Some("t:b"), Some(("t:g2", "left"))),
                ("move 60,460", "tabs", Some("t:g2"), None),
                ("move 60,440", "tabs", None, None),
                ("move 60,420", "tabs", Some("g:H"), None),
                ("move 60,405", "split", Some("g:H"), Some(("t:g1", "left"))),
                ("move 60,390", "tabs", Some("t:g1"), None),
                ("move 60,375", "tabs", Some("t:g1"), None),
                ("move 60,360", "tabs", Some("g:G"), None),
                ("move 60,345", "tabs", Some("g:G"), None),
                ("move 60,330", "split", Some("g:G"), Some(("t:a", "left"))),
                ("move 60,315", "tabs", Some("t:a"), None),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                (
                    "move 60,285",
                    "split",
                    Some("tail:pinnedGroups"),
                    Some(("t:pg1", "left")),
                ),
                (
                    "move 60,270",
                    "split",
                    Some("tail:pinnedGroups"),
                    Some(("t:pg1", "left")),
                ),
                ("move 60,255", "tabs", Some("t:pg1"), None),
                ("move 60,240", "tabs", Some("g:PG"), None),
                ("move 60,215", "tabs", Some("g:PG"), None),
                ("move 60,200", "split", Some("g:PG"), Some(("t:p2", "left"))),
                ("move 60,185", "tabs", Some("t:p2"), None),
                ("move 60,160", "split", Some("t:p2"), Some(("t:p1", "left"))),
                ("move 60,140", "tabs", Some("t:p1"), None),
            ],
        },
        Golden {
            title: "collapsed pinned header",
            scene: mixed_collapsed_pinned,
            viewport: None,
            key: "g:G",
            from: (26.0, 318.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
                (60.0, 405.0),
                (60.0, 420.0),
                (60.0, 440.0),
                (60.0, 460.0),
                (60.0, 480.0),
                (60.0, 500.0),
                (60.0, 530.0),
                (60.0, 560.0),
                (60.0, 590.0),
                (60.0, 620.0),
                (60.0, 650.0),
            ],
            commit: true,
            steps: &[
                ("begin", "group", Some("t:b"), None),
                ("move 60,650", "group", Some("tail:list"), None),
                ("move 60,620", "group", Some("tail:list"), None),
                ("move 60,590", "group", Some("tail:list"), None),
                ("move 60,560", "group", Some("tail:list"), None),
                ("move 60,530", "group", Some("tail:list"), None),
                ("move 60,500", "group", Some("tail:list"), None),
                ("move 60,480", "group", Some("tail:list"), None),
                ("move 60,460", "group", Some("tail:list"), None),
                ("move 60,440", "group", Some("tail:list"), None),
                ("move 60,420", "group", Some("tail:list"), None),
                ("move 60,405", "group", Some("tail:list"), None),
                ("move 60,390", "group", Some("t:c"), None),
                ("move 60,375", "group", Some("t:c"), None),
                ("move 60,360", "group", Some("s:SP"), None),
                ("move 60,345", "group", Some("s:SP"), None),
                ("move 60,330", "group", Some("s:SP"), None),
                ("move 60,315", "group", Some("t:b"), None),
                ("move 60,300", "group", Some("t:b"), None),
                ("move 60,285", "group", Some("t:a"), None),
                ("move 60,270", "group", Some("tail:pinnedGroups"), None),
                ("move 60,255", "group", Some("tail:pinnedGroups"), None),
                ("move 60,240", "group", None, None),
                ("move 60,215", "group", Some("g:PG"), None),
                ("move 60,200", "group", Some("t:p2"), None),
                ("move 60,185", "group", Some("t:p2"), None),
                ("move 60,160", "group", Some("t:p1"), None),
                ("move 60,140", "group", Some("t:p1"), None),
                ("move 60,140", "group", Some("t:p1"), None),
                ("move 60,160", "group", Some("t:p1"), None),
                ("move 60,185", "group", Some("t:p1"), None),
                ("move 60,200", "group", Some("t:p1"), None),
                ("move 60,215", "group", Some("t:p2"), None),
                ("move 60,240", "group", Some("t:p2"), None),
                ("move 60,255", "group", Some("g:PG"), None),
                ("move 60,270", "group", None, None),
                ("move 60,285", "group", Some("t:a"), None),
                ("move 60,300", "group", Some("t:a"), None),
                ("move 60,315", "group", Some("t:a"), None),
                ("move 60,330", "group", Some("t:b"), None),
                ("move 60,345", "group", Some("t:b"), None),
                ("move 60,360", "group", Some("t:b"), None),
                ("move 60,375", "group", Some("s:SP"), None),
                ("move 60,390", "group", Some("s:SP"), None),
                ("move 60,405", "group", Some("t:c"), None),
                ("move 60,420", "group", Some("t:c"), None),
                ("move 60,440", "group", Some("tail:list"), None),
                ("move 60,460", "group", Some("tail:list"), None),
                ("move 60,480", "group", Some("tail:list"), None),
                ("move 60,500", "group", Some("tail:list"), None),
                ("move 60,530", "group", Some("tail:list"), None),
                ("move 60,560", "group", Some("tail:list"), None),
                ("move 60,590", "group", Some("tail:list"), None),
                ("move 60,620", "group", Some("tail:list"), None),
                ("move 60,650", "group", Some("tail:list"), None),
            ],
        },
        Golden {
            title: "split bounds",
            scene: mixed,
            viewport: None,
            key: "t:c",
            from: (26.0, 614.0),
            path: &[
                (60.0, 325.0),
                (5.0, 325.0),
                (239.0, 325.0),
                (60.0, 316.6),
                (60.0, 333.4),
                (60.0, 333.5),
                (60.0, 325.0),
                (60.0, 316.5),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                (
                    "move 60,325",
                    "split",
                    Some("tail:list"),
                    Some(("t:a", "left")),
                ),
                ("move 5,325", "tabs", Some("g:G"), None),
                ("move 239,325", "tabs", Some("g:G"), None),
                ("move 60,316.6", "split", Some("g:G"), Some(("t:a", "left"))),
                ("move 60,333.4", "split", Some("g:G"), Some(("t:a", "left"))),
                ("move 60,333.5", "tabs", Some("g:G"), None),
                ("move 60,325", "split", Some("g:G"), Some(("t:a", "left"))),
                ("move 60,316.5", "tabs", Some("t:a"), None),
            ],
        },
        Golden {
            title: "away bounds",
            scene: mixed,
            viewport: None,
            key: "t:c",
            from: (26.0, 614.0),
            path: &[
                (240.0, 330.0),
                (240.5, 330.0),
                (60.0, 330.0),
                (241.0, 220.0),
                (60.0, 220.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 240,330", "tabs", Some("g:G"), None),
                ("move 240.5,330", "none", None, None),
                ("move 60,330", "split", None, Some(("t:a", "left"))),
                ("move 241,220", "none", None, None),
                ("move 60,220", "tabs", Some("g:PG"), None),
            ],
        },
        Golden {
            title: "away left bound",
            scene: mixed,
            viewport: Some(Frame {
                x: 50.0,
                y: 100.0,
                w: 200.0,
                h: 700.0,
            }),
            key: "t:c",
            from: (26.0, 614.0),
            path: &[(60.0, 330.0), (10.0, 330.0), (9.5, 330.0), (60.0, 330.0)],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                (
                    "move 60,330",
                    "split",
                    Some("tail:list"),
                    Some(("t:a", "left")),
                ),
                (
                    "move 10,330",
                    "split",
                    Some("tail:list"),
                    Some(("t:a", "left")),
                ),
                ("move 9.5,330", "none", None, None),
                ("move 60,330", "split", None, Some(("t:a", "left"))),
            ],
        },
        Golden {
            title: "away outside window",
            scene: mixed,
            viewport: None,
            key: "t:c",
            from: (26.0, 614.0),
            path: &[(60.0, 330.0), (60.0, -3000.0), (60.0, 330.0)],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                (
                    "move 60,330",
                    "split",
                    Some("tail:list"),
                    Some(("t:a", "left")),
                ),
                ("move 60,-3000", "none", None, None),
                ("move 60,330", "split", None, Some(("t:a", "left"))),
            ],
        },
        Golden {
            title: "row hysteresis",
            scene: mixed,
            viewport: None,
            key: "t:c",
            from: (26.0, 614.0),
            path: &[
                (60.0, 316.0),
                (60.0, 313.0),
                (60.0, 309.0),
                (60.0, 307.0),
                (60.0, 303.0),
                (60.0, 301.0),
                (60.0, 303.0),
                (60.0, 309.0),
                (60.0, 313.0),
                (60.0, 315.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,316", "tabs", Some("t:a"), None),
                ("move 60,313", "tabs", Some("t:a"), None),
                ("move 60,309", "tabs", Some("t:a"), None),
                ("move 60,307", "tabs", Some("t:a"), None),
                ("move 60,303", "tabs", Some("t:a"), None),
                ("move 60,301", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,303", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,309", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,313", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,315", "tabs", Some("t:a"), None),
            ],
        },
        Golden {
            title: "group edge",
            scene: mixed,
            viewport: None,
            key: "g:G",
            from: (26.0, 355.0),
            path: &[
                (60.0, 316.0),
                (60.0, 313.0),
                (60.0, 309.0),
                (60.0, 307.0),
                (60.0, 303.0),
                (60.0, 301.0),
                (60.0, 303.0),
                (60.0, 309.0),
                (60.0, 313.0),
                (60.0, 315.0),
            ],
            commit: true,
            steps: &[
                ("begin", "group", Some("t:b"), None),
                ("move 60,316", "group", Some("t:a"), None),
                ("move 60,313", "group", Some("t:a"), None),
                ("move 60,309", "group", Some("t:a"), None),
                ("move 60,307", "group", Some("tail:pinnedGroups"), None),
                ("move 60,303", "group", Some("tail:pinnedGroups"), None),
                ("move 60,301", "group", Some("tail:pinnedGroups"), None),
                ("move 60,303", "group", Some("tail:pinnedGroups"), None),
                ("move 60,309", "group", Some("t:a"), None),
                ("move 60,313", "group", Some("t:a"), None),
                ("move 60,315", "group", Some("t:a"), None),
            ],
        },
        Golden {
            title: "tie order",
            scene: ties,
            viewport: None,
            key: "t:a",
            from: (26.0, 210.0),
            path: &[(60.0, 291.0), (60.0, 291.01), (60.0, 300.0), (60.0, 320.0)],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:b"), None),
                ("move 60,291", "split", Some("t:b"), Some(("t:d", "right"))),
                (
                    "move 60,291.01",
                    "split",
                    Some("t:b"),
                    Some(("t:d", "right")),
                ),
                ("move 60,300", "tabs", Some("tail:list"), None),
                ("move 60,320", "tabs", Some("tail:list"), None),
            ],
        },
        Golden {
            title: "nested smallest",
            scene: nested,
            viewport: None,
            key: "t:z",
            from: (26.0, 395.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                ("move 60,590", "tabs", Some("tail:list"), None),
                ("move 60,560", "tabs", Some("tail:list"), None),
                ("move 60,530", "tabs", Some("tail:list"), None),
                ("move 60,500", "tabs", Some("tail:list"), None),
                ("move 60,480", "tabs", Some("tail:list"), None),
                ("move 60,460", "tabs", Some("tail:list"), None),
                ("move 60,440", "tabs", Some("tail:list"), None),
                ("move 60,420", "tabs", Some("tail:list"), None),
                ("move 60,405", "tabs", Some("tail:list"), None),
                ("move 60,390", "tabs", Some("tail:list"), None),
                ("move 60,375", "tabs", Some("tail:group:Inner"), None),
                (
                    "move 60,360",
                    "split",
                    Some("tail:group:Inner"),
                    Some(("t:y", "left")),
                ),
                ("move 60,345", "tabs", Some("t:y"), None),
                ("move 60,330", "split", Some("t:y"), Some(("t:x", "left"))),
                ("move 60,315", "tabs", Some("t:x"), None),
                ("move 60,300", "tabs", Some("t:x"), None),
                ("move 60,285", "tabs", Some("g:Inner"), None),
                ("move 60,270", "tabs", Some("g:Inner"), None),
                ("move 60,255", "tabs", Some("g:Inner"), None),
                ("move 60,240", "tabs", Some("g:Outer"), None),
                (
                    "move 60,215",
                    "split",
                    Some("g:Outer"),
                    Some(("t:a", "left")),
                ),
                ("move 60,200", "tabs", Some("t:a"), None),
                ("move 60,185", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,160", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,140", "tabs", Some("tail:pinnedGroups"), None),
            ],
        },
        Golden {
            title: "equal heights",
            scene: nested_equal,
            viewport: None,
            key: "t:z",
            from: (26.0, 395.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                ("move 60,590", "tabs", Some("tail:list"), None),
                ("move 60,560", "tabs", Some("tail:list"), None),
                ("move 60,530", "tabs", Some("tail:list"), None),
                ("move 60,500", "tabs", Some("tail:list"), None),
                ("move 60,480", "tabs", Some("tail:list"), None),
                ("move 60,460", "tabs", Some("tail:list"), None),
                ("move 60,440", "tabs", Some("tail:list"), None),
                ("move 60,420", "tabs", Some("tail:list"), None),
                ("move 60,405", "tabs", Some("tail:list"), None),
                ("move 60,390", "tabs", Some("tail:list"), None),
                ("move 60,375", "tabs", Some("tail:group:Inner"), None),
                (
                    "move 60,360",
                    "split",
                    Some("tail:group:Inner"),
                    Some(("t:y", "left")),
                ),
                ("move 60,345", "tabs", Some("t:y"), None),
                ("move 60,330", "split", Some("t:y"), Some(("t:x", "left"))),
                ("move 60,315", "tabs", Some("t:x"), None),
                ("move 60,300", "tabs", Some("t:x"), None),
                ("move 60,285", "tabs", Some("tail:group:Outer"), None),
                ("move 60,270", "tabs", Some("tail:group:Outer"), None),
                ("move 60,255", "tabs", Some("tail:group:Outer"), None),
                ("move 60,240", "tabs", Some("g:Outer"), None),
                (
                    "move 60,215",
                    "split",
                    Some("g:Outer"),
                    Some(("t:a", "left")),
                ),
                ("move 60,200", "tabs", Some("t:a"), None),
                ("move 60,185", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,160", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,140", "tabs", Some("tail:pinnedGroups"), None),
            ],
        },
        Golden {
            title: "split overlap",
            scene: overlap,
            viewport: None,
            key: "t:c",
            from: (26.0, 284.0),
            path: &[(60.0, 218.0), (60.0, 222.0), (60.0, 226.0)],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                (
                    "move 60,218",
                    "split",
                    Some("tail:list"),
                    Some(("t:a", "left")),
                ),
                (
                    "move 60,222",
                    "split",
                    Some("tail:list"),
                    Some(("t:a", "left")),
                ),
                (
                    "move 60,226",
                    "split",
                    Some("tail:list"),
                    Some(("t:b", "left")),
                ),
            ],
        },
        Golden {
            title: "selection sweep",
            scene: selection,
            viewport: None,
            key: "t:c",
            from: (26.0, 614.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("tail:list"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                ("move 60,590", "tabs", Some("tail:list"), None),
                ("move 60,560", "tabs", Some("tail:list"), None),
                ("move 60,530", "tabs", Some("tail:list"), None),
                ("move 60,500", "tabs", Some("s:SP"), None),
                ("move 60,480", "tabs", Some("tail:group:G"), None),
                ("move 60,460", "tabs", Some("t:g2"), None),
                ("move 60,440", "tabs", Some("tail:group:H"), None),
                ("move 60,420", "tabs", Some("t:h1"), None),
                ("move 60,405", "tabs", Some("t:h1"), None),
                ("move 60,390", "tabs", Some("g:H"), None),
                ("move 60,375", "tabs", Some("g:H"), None),
                ("move 60,360", "tabs", Some("t:g1"), None),
                ("move 60,345", "tabs", Some("t:g1"), None),
                ("move 60,330", "tabs", Some("t:g1"), None),
                ("move 60,315", "tabs", Some("g:G"), None),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,285", "tabs", Some("tail:group:PG"), None),
                ("move 60,270", "tabs", Some("t:pg1"), None),
                ("move 60,255", "tabs", Some("t:pg1"), None),
                ("move 60,240", "tabs", Some("g:PG"), None),
                ("move 60,215", "tabs", Some("g:PG"), None),
                ("move 60,200", "tabs", Some("t:p2"), None),
                ("move 60,185", "tabs", Some("t:p2"), None),
                ("move 60,160", "tabs", Some("t:p1"), None),
                ("move 60,140", "tabs", Some("t:p1"), None),
            ],
        },
        Golden {
            title: "emptied ancestor",
            scene: emptied,
            viewport: None,
            key: "g:Inner",
            from: (42.0, 284.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
                (60.0, 405.0),
                (60.0, 420.0),
                (60.0, 440.0),
                (60.0, 460.0),
                (60.0, 480.0),
                (60.0, 500.0),
                (60.0, 530.0),
                (60.0, 560.0),
                (60.0, 590.0),
                (60.0, 620.0),
                (60.0, 650.0),
            ],
            commit: true,
            steps: &[
                ("begin", "group", Some("tail:group:Outer"), None),
                ("move 60,650", "none", None, None),
                ("move 60,620", "none", None, None),
                ("move 60,590", "none", None, None),
                ("move 60,560", "none", None, None),
                ("move 60,530", "none", None, None),
                ("move 60,500", "none", None, None),
                ("move 60,480", "none", None, None),
                ("move 60,460", "none", None, None),
                ("move 60,440", "none", None, None),
                ("move 60,420", "none", None, None),
                ("move 60,405", "none", None, None),
                ("move 60,390", "none", None, None),
                ("move 60,375", "none", None, None),
                ("move 60,360", "none", None, None),
                ("move 60,345", "none", None, None),
                ("move 60,330", "none", None, None),
                ("move 60,315", "none", None, None),
                ("move 60,300", "none", None, None),
                ("move 60,285", "none", None, None),
                ("move 60,270", "group", Some("tail:group:Outer"), None),
                ("move 60,255", "group", None, None),
                ("move 60,240", "none", None, None),
                ("move 60,215", "none", None, None),
                ("move 60,200", "none", None, None),
                ("move 60,185", "none", None, None),
                ("move 60,160", "none", None, None),
                ("move 60,140", "none", None, None),
                ("move 60,140", "none", None, None),
                ("move 60,160", "none", None, None),
                ("move 60,185", "none", None, None),
                ("move 60,200", "none", None, None),
                ("move 60,215", "none", None, None),
                ("move 60,240", "none", None, None),
                ("move 60,255", "group", None, None),
                ("move 60,270", "group", Some("tail:group:Outer"), None),
                ("move 60,285", "none", None, None),
                ("move 60,300", "none", None, None),
                ("move 60,315", "none", None, None),
                ("move 60,330", "none", None, None),
                ("move 60,345", "none", None, None),
                ("move 60,360", "none", None, None),
                ("move 60,375", "none", None, None),
                ("move 60,390", "none", None, None),
                ("move 60,405", "none", None, None),
                ("move 60,420", "none", None, None),
                ("move 60,440", "none", None, None),
                ("move 60,460", "none", None, None),
                ("move 60,480", "none", None, None),
                ("move 60,500", "none", None, None),
                ("move 60,530", "none", None, None),
                ("move 60,560", "none", None, None),
                ("move 60,590", "none", None, None),
                ("move 60,620", "none", None, None),
                ("move 60,650", "none", None, None),
            ],
        },
        Golden {
            title: "live sweep",
            scene: live,
            viewport: None,
            key: "lf:L1",
            from: (26.0, 197.0),
            path: &[
                (60.0, 140.0),
                (60.0, 160.0),
                (60.0, 185.0),
                (60.0, 200.0),
                (60.0, 215.0),
                (60.0, 240.0),
                (60.0, 255.0),
                (60.0, 270.0),
                (60.0, 285.0),
                (60.0, 300.0),
                (60.0, 315.0),
                (60.0, 330.0),
                (60.0, 345.0),
                (60.0, 360.0),
                (60.0, 375.0),
                (60.0, 390.0),
                (60.0, 405.0),
                (60.0, 420.0),
                (60.0, 440.0),
                (60.0, 460.0),
                (60.0, 480.0),
                (60.0, 500.0),
                (60.0, 530.0),
                (60.0, 560.0),
                (60.0, 590.0),
                (60.0, 620.0),
                (60.0, 650.0),
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "live", Some("t:p2"), None),
                ("move 60,140", "live", Some("t:p1"), None),
                ("move 60,160", "live", Some("t:p1"), None),
                ("move 60,185", "live", Some("t:p1"), None),
                ("move 60,200", "live", Some("t:p1"), None),
                ("move 60,215", "live", Some("t:p2"), None),
                ("move 60,240", "live", Some("t:p2"), None),
                ("move 60,255", "live", Some("lf:L2"), None),
                ("move 60,270", "live", Some("lf:L2"), None),
                ("move 60,285", "live", Some("tail:pinnedGroups"), None),
                ("move 60,300", "live", Some("tail:pinnedGroups"), None),
                ("move 60,315", "none", None, None),
                ("move 60,330", "none", None, None),
                ("move 60,345", "none", None, None),
                ("move 60,360", "none", None, None),
                ("move 60,375", "none", None, None),
                ("move 60,390", "none", None, None),
                ("move 60,405", "none", None, None),
                ("move 60,420", "none", None, None),
                ("move 60,440", "none", None, None),
                ("move 60,460", "none", None, None),
                ("move 60,480", "none", None, None),
                ("move 60,500", "none", None, None),
                ("move 60,530", "none", None, None),
                ("move 60,560", "none", None, None),
                ("move 60,590", "none", None, None),
                ("move 60,620", "none", None, None),
                ("move 60,650", "none", None, None),
                ("move 60,650", "none", None, None),
                ("move 60,620", "none", None, None),
                ("move 60,590", "none", None, None),
                ("move 60,560", "none", None, None),
                ("move 60,530", "none", None, None),
                ("move 60,500", "none", None, None),
                ("move 60,480", "none", None, None),
                ("move 60,460", "none", None, None),
                ("move 60,440", "none", None, None),
                ("move 60,420", "none", None, None),
                ("move 60,405", "none", None, None),
                ("move 60,390", "none", None, None),
                ("move 60,375", "none", None, None),
                ("move 60,360", "none", None, None),
                ("move 60,345", "none", None, None),
                ("move 60,330", "none", None, None),
                ("move 60,315", "none", None, None),
                ("move 60,300", "live", Some("tail:pinnedGroups"), None),
                ("move 60,285", "live", Some("tail:pinnedGroups"), None),
                ("move 60,270", "live", Some("tail:pinnedGroups"), None),
                ("move 60,255", "live", Some("tail:pinnedGroups"), None),
                ("move 60,240", "live", Some("lf:L2"), None),
                ("move 60,215", "live", Some("lf:L2"), None),
                ("move 60,200", "live", Some("t:p2"), None),
                ("move 60,185", "live", Some("t:p2"), None),
                ("move 60,160", "live", Some("t:p1"), None),
                ("move 60,140", "live", Some("t:p1"), None),
            ],
        },
        Golden {
            title: "row past live",
            scene: live,
            viewport: None,
            key: "t:a",
            from: (26.0, 318.0),
            path: &[
                (60.0, 650.0),
                (60.0, 620.0),
                (60.0, 590.0),
                (60.0, 560.0),
                (60.0, 530.0),
                (60.0, 500.0),
                (60.0, 480.0),
                (60.0, 460.0),
                (60.0, 440.0),
                (60.0, 420.0),
                (60.0, 405.0),
                (60.0, 390.0),
                (60.0, 375.0),
                (60.0, 360.0),
                (60.0, 345.0),
                (60.0, 330.0),
                (60.0, 315.0),
                (60.0, 300.0),
                (60.0, 285.0),
                (60.0, 270.0),
                (60.0, 255.0),
                (60.0, 240.0),
                (60.0, 215.0),
                (60.0, 200.0),
                (60.0, 185.0),
                (60.0, 160.0),
                (60.0, 140.0),
            ],
            commit: true,
            steps: &[
                ("begin", "tabs", Some("t:b"), None),
                ("move 60,650", "tabs", Some("tail:list"), None),
                ("move 60,620", "tabs", Some("tail:list"), None),
                ("move 60,590", "tabs", Some("tail:list"), None),
                ("move 60,560", "tabs", Some("tail:list"), None),
                ("move 60,530", "tabs", Some("tail:list"), None),
                ("move 60,500", "tabs", Some("tail:list"), None),
                ("move 60,480", "tabs", Some("tail:list"), None),
                ("move 60,460", "tabs", Some("tail:list"), None),
                ("move 60,440", "tabs", Some("tail:list"), None),
                ("move 60,420", "tabs", Some("tail:list"), None),
                ("move 60,405", "tabs", Some("tail:list"), None),
                ("move 60,390", "tabs", Some("tail:list"), None),
                ("move 60,375", "tabs", Some("tail:list"), None),
                ("move 60,360", "tabs", Some("tail:list"), None),
                ("move 60,345", "tabs", Some("tail:list"), None),
                (
                    "move 60,330",
                    "split",
                    Some("tail:list"),
                    Some(("t:b", "left")),
                ),
                ("move 60,315", "tabs", Some("t:b"), None),
                ("move 60,300", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,285", "tabs", Some("tail:pinnedGroups"), None),
                ("move 60,270", "tabs", Some("lf:L2"), None),
                ("move 60,255", "tabs", Some("lf:L2"), None),
                (
                    "move 60,240",
                    "split",
                    Some("lf:L2"),
                    Some(("t:p2", "left")),
                ),
                ("move 60,215", "tabs", Some("t:p2"), None),
                ("move 60,200", "tabs", Some("lf:L1"), None),
                ("move 60,185", "tabs", Some("lf:L1"), None),
                (
                    "move 60,160",
                    "split",
                    Some("lf:L1"),
                    Some(("t:p1", "left")),
                ),
                ("move 60,140", "tabs", Some("t:p1"), None),
            ],
        },
    ];
}
