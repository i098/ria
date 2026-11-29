// Ported from ardia apps/browser/src/components/sidebar/pinnedTileOverlays.test.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Tests of the pinned tiles: the grid math of `pinZone.ts`, the style a face picks, the folder actions, and,
//! in a headless Rune runtime, the tile structure that `pinnedTileOverlays.test.mjs` checks in the source and
//! the folder panel opening, closing and activating a member.
//!
//! Changes from Ardia: the Ardia test reads the TSX syntax tree; here the tree is the laid out element tree.

use rune::{Cx, El, Env, Runtime};

use super::folder_panel::{header_title, panel_frame};
use super::folder_tile::mosaic_rows;
use super::pinned_grid::{pin_slot_opacity, pin_slot_pitch};
use super::placeholder::{
    self, FOLDER, FolderPanelState, PinnedSource, TileEntry, TopAppLook, WINDOW,
};
use super::tile_face::{FaceLook, FaceState, FaceStyle, face_style};
use crate::sidebar::drag::pin_zone::{PinGrid, pin_grid, pin_grid_height};
use crate::sidebar::kit::hover::Rect;

#[test]
fn grid_fits_as_many_columns_as_50_point_tiles_allow() {
    // 230 + 6 over 56 fits 4 columns; 3 tiles take 3.
    assert_eq!(
        pin_grid(3, 230.0, false),
        PinGrid {
            columns: 3,
            width: 72.5
        }
    );
    assert_eq!(pin_grid(9, 230.0, false).columns, 4);
    assert_eq!(pin_grid(0, 230.0, false).columns, 1);
    assert_eq!(pin_grid(5, 20.0, false).columns, 1);
}

#[test]
fn balanced_grid_evens_the_rows_with_at_most_4_columns() {
    // 5 tiles in a 400-point sidebar: 2 rows, so 3 columns, not 4 and 1.
    assert_eq!(pin_grid(5, 400.0, true).columns, 3);
    assert_eq!(pin_grid(5, 400.0, false).columns, 5);
    assert_eq!(pin_grid(8, 400.0, true).columns, 4);
}

#[test]
fn grid_height_counts_rows_and_the_gaps_between_them() {
    assert_eq!(pin_grid_height(5, 230.0, 41.0, false), 2.0 * 41.0 + 6.0);
    assert_eq!(pin_grid_height(0, 230.0, 41.0, false), 41.0);
}

#[test]
fn face_style_follows_quiet_glass_and_the_top_app_look() {
    let active = FaceState {
        active: true,
        ..FaceState::default()
    };
    let rest = FaceState::default();
    let look = |quiet, glass, top_app| FaceLook {
        quiet,
        glass,
        top_app,
    };
    assert_eq!(
        face_style(&active, &look(true, true, TopAppLook::Ring)),
        FaceStyle::Letter
    );
    assert_eq!(
        face_style(&active, &look(false, true, TopAppLook::Ring)),
        FaceStyle::Glass
    );
    assert_eq!(
        face_style(&active, &look(false, false, TopAppLook::Fill)),
        FaceStyle::PlainSelected
    );
    assert_eq!(
        face_style(&active, &look(false, false, TopAppLook::Ring)),
        FaceStyle::RimSelected
    );
    assert_eq!(
        face_style(&rest, &look(false, false, TopAppLook::Ring)),
        FaceStyle::Resting
    );
}

#[test]
fn mosaic_shows_4_members_in_2_rows() {
    let ids: Vec<String> = (0..6).map(|i| i.to_string()).collect();
    assert_eq!(
        mosaic_rows(&ids)
            .iter()
            .map(|r| r.len())
            .collect::<Vec<_>>(),
        [2, 2]
    );
    assert_eq!(mosaic_rows(&ids[..2]).len(), 1);
}

#[test]
fn slot_zone_fades_in_with_the_tail_gap_or_shows_while_a_drop_pins() {
    let pitch = pin_slot_pitch();
    assert_eq!(pin_slot_opacity(None, true), 1.0);
    assert_eq!(pin_slot_opacity(None, false), 0.0);
    assert_eq!(pin_slot_opacity(Some(pitch / 2.0), false), 0.5);
    assert_eq!(pin_slot_opacity(Some(pitch * 3.0), false), 1.0);
}

#[test]
fn panel_sits_a_gap_under_its_tile_across_the_sidebar() {
    let root = Rect {
        x: 0.0,
        y: 10.0,
        width: 250.0,
        height: 600.0,
    };
    let anchor = Rect {
        x: 90.0,
        y: 60.0,
        width: 70.0,
        height: 41.0,
    };
    let inset = crate::ui::theme::layout::SIDEBAR_INSET;
    assert_eq!(
        panel_frame(root, anchor),
        [inset, 60.0 + 41.0 + 6.0 - 10.0, 250.0 - inset * 2.0]
    );
    assert_eq!(header_title("Work", 3), "Work · 3 tabs");
}

#[test]
fn removing_a_folder_puts_its_members_in_its_place_and_unpinning_drops_them() {
    let mut f = placeholder::PinnedFixture::default();
    f.dissolve_folder(FOLDER);
    let ids: Vec<String> = f
        .tiles()
        .into_iter()
        .map(|c| match c {
            TileEntry::Tab(id) => id,
            TileEntry::Folder { id } => id,
        })
        .collect();
    assert_eq!(
        ids,
        [
            "mail", "docs", "notes", "music", "github", "linear", "figma"
        ]
    );
    let mut f = placeholder::PinnedFixture::default();
    f.unpin_folder(FOLDER);
    assert_eq!(f.tiles().len(), 4);
}

fn view(_: &u8, _: &mut Cx<u8>) -> El {
    super::screen::<u8>()
}

fn run(rt: &mut Runtime<u8>) {
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
}

fn runtime() -> Runtime<u8> {
    placeholder::reset();
    let mut rt = Runtime::new(0u8, view, (250.0, 600.0), Env::new(true, 1.0));
    run(&mut rt);
    rt
}

#[test]
fn tile_holds_its_face_in_the_press_area_and_the_ring_in_its_slot() {
    let rt = runtime();
    let paths: Vec<String> = rt.elements().into_iter().map(|e| e.path).collect();
    let has = |suffix: &str| paths.iter().any(|p| p.ends_with(suffix));
    // One slot wrapper positions the drop ring and the tile together; the face is inside the press area,
    // and the status marks are an overlay of the tile, not of the face.
    assert!(has("tile-slot-mail/folder-drop-ring"));
    assert!(has(
        "tile-slot-mail/tile-mail/tile-press-mail/tile-face-mail"
    ));
    assert!(has("tile-slot-music/tile-music/tile-overlays-music"));
    assert!(has("tile-folder-f1/folder-drop-ring"));
    assert!(rt.find("tile-folder-f1").is_some());
}

#[test]
fn pressing_the_folder_opens_its_panel_and_a_member_press_activates_it() {
    let mut rt = runtime();
    let (x, y) = rt.find("tile-folder-f1").expect("folder tile");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    run(&mut rt);
    assert_eq!(
        placeholder::fixture().open(WINDOW).map(|p| p.folder),
        Some(FOLDER.to_owned())
    );
    let (mx, my) = rt.find("folder-member-linear").expect("member row");
    rt.pointer_down(mx, my);
    rt.pointer_up(mx, my);
    run(&mut rt);
    let f = placeholder::fixture();
    assert!(f.open(WINDOW).is_none(), "a member press closes the panel");
    assert!(f.tile("linear").unwrap().active);
}

#[test]
fn a_press_outside_the_panel_closes_it() {
    let mut rt = runtime();
    let (x, y) = rt.find("tile-folder-f1").expect("folder tile");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    run(&mut rt);
    assert!(placeholder::fixture().open(WINDOW).is_some());
    rt.pointer_down(125.0, 590.0);
    rt.pointer_up(125.0, 590.0);
    run(&mut rt);
    assert!(placeholder::fixture().open(WINDOW).is_none());
}

#[test]
fn secondary_press_on_the_folder_shows_its_menu() {
    let mut rt = runtime();
    let (x, y) = rt.find("tile-folder-f1").expect("folder tile");
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    run(&mut rt);
    assert!(rt.find("folder-menu").is_some());
}
