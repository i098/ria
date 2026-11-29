// Ported from ardia apps/browser/src/components/sidebar/FolderTile.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! A tile folder in the pinned grid (`FolderTile.tsx`): the shown tab of the folder as an active face with the
//! folder glyph, else a resting tile with a mosaic of its members. A press opens and closes the folder panel;
//! a secondary press opens the folder menu.
//!
//! Changes from Ardia:
//! - A press outside the open panel closes it and does not reach the tile (Rune's modal), so the
//!   `closedByPress` timestamp has no port: the press that closed the panel cannot reopen it.
//! - The drag source of the tile (`useDragItem`, `useFolderTarget`) belongs to `sidebar-drag`, which is not on
//!   main yet: the folder drop ring is drawn and stays off until that store gives the target.
//! - The squish uses Rune's press track through `button::press_scale`, as the kit buttons do.

use rune::{El, el, row};

use super::placeholder::{self, FolderSource, PinnedFixture, PinnedSource, WINDOW};
use super::tile_face::{
    FaceLook, FaceState, folder_drop_ring, resting_tile, slot, slot_spring, tile_face,
};
use crate::sidebar::kit::hover::Rect;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::IconImages;
use crate::sidebar::kit::tokens::tile_status;
use crate::ui::controls::button::press_scale;
use crate::ui::motion::press::bounce_press_motion;
use crate::ui::motion::{PressMotion, press_motion};
use crate::ui::primitives::symbol;
use crate::ui::theme::{Theme, WeightName, layout};

/// `ROW_CELL` (`FolderTile.tsx:22`): the side of a member icon in a wide mosaic.
pub const ROW_CELL: f32 = 14.0;
/// `ROW_MAX` (`FolderTile.tsx:23`): the members a mosaic shows.
pub const ROW_MAX: usize = 4;

/// Where a folder tile sits in the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TilePlace {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub sliding: bool,
}

/// The rows of a mosaic (`FolderMosaic`, `FolderTile.tsx:96-99`): up to [`ROW_MAX`] members, in two rows when
/// there are more than two.
pub fn mosaic_rows(members: &[String]) -> Vec<&[String]> {
    let shown = &members[..members.len().min(ROW_MAX)];
    if shown.len() > 2 {
        vec![&shown[..2], &shown[2..]]
    } else {
        vec![shown]
    }
}

/// `FolderMosaic` with a width (`FolderTile.tsx:96-110`): the rows of member icons, spaced evenly over the
/// tile.
fn folder_mosaic(
    theme: &Theme,
    images: &dyn IconImages,
    source: &dyn PinnedSource,
    members: &[String],
    width: f32,
) -> El {
    let rows = mosaic_rows(members).into_iter().map(|ids| {
        row()
            .w_full()
            .items_center()
            .justify_evenly()
            .children(ids.iter().map(|id| {
                let cell = el().size(ROW_CELL, ROW_CELL).center();
                match source.tile(id) {
                    Some(tile) => {
                        let mut icon = TabIcon::from_facts(&tile, true);
                        icon.tab_id = Some(id.clone());
                        icon.size = Some(ROW_CELL);
                        cell.child(tab_icon(theme, images, &icon))
                    }
                    None => cell,
                }
            }))
    });
    rune::col()
        .w(width)
        .h(layout::pinned_height())
        .justify_evenly()
        .children(rows)
}

/// The folder glyph at the bottom right of a folder tile (`FolderTile.tsx:39-43`).
fn folder_glyph(theme: &Theme) -> El {
    let [x, y] = tile_status::INSET;
    let [w, h] = tile_status::BOX;
    el().pin(None, None, Some(x), Some(y))
        .size(w, h)
        .center()
        .inert()
        .child(symbol(
            "folder",
            tile_status::SPEAKER,
            WeightName::Regular,
            theme.text_secondary,
        ))
}

/// `FolderTile` (`FolderTile.tsx:25-94`), or `None` when the folder has no members.
pub fn folder_tile<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    fixture: &PinnedFixture,
    folder: &str,
    place: TilePlace,
    look: FaceLook,
) -> Option<El> {
    let members = fixture.members(WINDOW, folder);
    if members.is_empty() {
        return None;
    }
    let shown = fixture.shown_tab(WINDOW, folder);
    let open = fixture
        .panel
        .as_ref()
        .is_some_and(|p| p.window == WINDOW && p.folder == folder);
    let hovered = fixture.hovered.as_deref() == Some(folder);
    let face = match shown.as_ref().and_then(|id| Some((id, fixture.tile(id)?))) {
        Some((id, tile)) => {
            let state = FaceState {
                width: place.width,
                active: true,
                hovered,
                ..FaceState::default()
            };
            tile_face(
                theme,
                images,
                id,
                &tile,
                state,
                look,
                Some(folder_glyph(theme)),
            )
        }
        None => {
            let state = FaceState {
                width: place.width,
                selected: open,
                hovered,
                ..FaceState::default()
            };
            let mosaic = folder_mosaic(theme, images, fixture, &members, place.width);
            resting_tile(theme, state, look, false, vec![mosaic])
        }
    };
    let squish = press_motion() == PressMotion::Bounce;
    let id = folder.to_owned();
    let pressable = press_scale(face, squish, bounce_press_motion::TILE_PRESS_SCALE)
        .on_layout({
            let id = id.clone();
            move |_: &mut S, [x, y, width, height]| {
                placeholder::update(|f| {
                    f.register_row(
                        &id,
                        Rect {
                            x,
                            y,
                            width,
                            height,
                        },
                    )
                })
            }
        })
        .on_hover_change({
            let id = id.clone();
            move |_: &mut S, on, _| placeholder::update(|f| f.hovered = on.then(|| id.clone()))
        })
        .on_press({
            let id = id.clone();
            move |_: &mut S| placeholder::update(|f| toggle_folder_panel(f, &id))
        })
        .on_secondary_press(move |_: &mut S, at: rune::PointerPress, _| {
            placeholder::update(|f| f.menu = Some((id.clone(), [at.x, at.y])))
        });
    // The drop target of a folder tile comes from `sidebar-drag` (#228).
    let ring = folder_drop_ring(theme, false);
    let spring = slot_spring(place.width, place.width, place.sliding, false);
    Some(slot(
        format!("tile-folder-{folder}"),
        place.x,
        place.y,
        spring,
        ring,
        pressable,
    ))
}

/// `toggleFolderPanel` (`tileFolderUi.ts:44-51`): close the panel of this folder, or open it under its tile.
/// The hover card goes first.
pub fn toggle_folder_panel(fixture: &mut PinnedFixture, folder: &str) {
    use super::placeholder::FolderPanelState;
    if fixture.open(WINDOW).is_some_and(|p| p.folder == folder) {
        return fixture.close();
    }
    fixture.hovered = None;
    if let Some(anchor) = fixture.measure_row(folder) {
        fixture.open_at(WINDOW, folder, anchor);
    }
}
