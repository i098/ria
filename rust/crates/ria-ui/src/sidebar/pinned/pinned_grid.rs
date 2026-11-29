// Ported from ardia apps/browser/src/components/sidebar/PinnedGrid.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pinned grid (`PinnedGrid.tsx`): the tiles of the top apps and the tile folders in rows of equal tiles,
//! the pin field zone and the pin slot zone that a drag shows.
//!
//! Changes from Ardia:
//! - `GlassGroup` has no port (see `ui/floating/glass.rs`), so the grid is a plain box of the grid height.
//! - The slots, the tail gap, the drop target and the drag regions come from `sidebar-drag` (#228), which is
//!   not on main yet: a tile sits at the slot of its index, the grid does not slide, and the zones take the drop
//!   state as an argument.
//! - The double press that returns the shown tab to its pinned URL (`returnShownTabToPinnedUrl`) and the tab
//!   menu of a tile (`openTabMenu`) belong to stores that are not ported yet.

use std::rc::Rc;

use rune::{El, el};

use super::folder_tile::{TilePlace, folder_tile};
use super::placeholder::{
    self, PinnedFixture, PinnedSettings, PinnedSource, TileEntry, TileUnread, WINDOW,
};
use super::tile_face::{FaceLook, FaceState, folder_drop_ring, slot, slot_spring, tile_face};
use crate::live::next_meeting_badge::next_meeting_badge;
use crate::sidebar::kit::geometry::list_top_gap;
use crate::sidebar::kit::icons::tile_status;
use crate::sidebar::kit::placeholder::IconImages;
use crate::sidebar::kit::press::{HeldPress, TabPressActions, TabPressArea, tab_press_area};
use crate::sidebar::kit::tokens::sidebar_tokens;
use crate::ui::floating::glass::{GlassSurface, use_glass};
use crate::ui::primitives::symbol;
use crate::ui::theme::{RadiusName, Theme, WeightName, layout, radius};
use crate::unread::unread_badge::tile_unread;
use ria_state::shared::url::display_host_of;

// shortcut: the pinZone grid math lives here until `sidebar-drag` (#228) lands its own; then import it from
// there and delete this block.
/// `TILE_GAP` (`pinZone.ts:1`).
pub const TILE_GAP: f32 = 6.0;
/// `MIN_TILE` (`pinZone.ts:2`).
pub const MIN_TILE: f32 = 50.0;
/// `BALANCED_MAX_COLUMNS` (`pinZone.ts:3`).
pub const BALANCED_MAX_COLUMNS: usize = 4;

/// The columns and the tile width of a grid (`pinGrid`, `pinZone.ts:16-20`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub width: f32,
}

/// `gridColumns` (`pinZone.ts:8-14`).
fn grid_columns(count: usize, inner_width: f32, balanced: bool) -> usize {
    let count = count.max(1);
    let fit = (((inner_width + TILE_GAP) / (MIN_TILE + TILE_GAP)).floor() as usize).max(1);
    if !balanced {
        return count.min(fit);
    }
    let rows = count.div_ceil(BALANCED_MAX_COLUMNS.min(fit));
    count.div_ceil(rows)
}

/// `pinGrid` (`pinZone.ts:16-20`).
pub fn pin_grid(count: usize, inner_width: f32, balanced: bool) -> Grid {
    let columns = grid_columns(count, inner_width, balanced);
    let width =
        ((inner_width - TILE_GAP * (columns as f32 - 1.0)) / columns as f32 * 2.0).floor() / 2.0;
    Grid { columns, width }
}

/// `pinGridHeight` (`pinZone.ts:22-25`).
pub fn pin_grid_height(count: usize, inner_width: f32, tile_height: f32, balanced: bool) -> f32 {
    let rows = count
        .div_ceil(pin_grid(count, inner_width, balanced).columns)
        .max(1) as f32;
    rows * tile_height + (rows - 1.0) * TILE_GAP
}

/// `pinSlotPitch` (`dragModel.ts`): a tile and the gap under it.
pub fn pin_slot_pitch() -> f32 {
    layout::pinned_height() + TILE_GAP
}

/// The place of the cell in slot `slot` (`PinnedGrid.tsx:46-47`).
pub fn slot_place(slot: usize, grid: Grid) -> [f32; 2] {
    [
        (slot % grid.columns) as f32 * (grid.width + TILE_GAP),
        (slot / grid.columns) as f32 * pin_slot_pitch(),
    ]
}

/// The look of the faces from the settings and the glass of the controls.
pub fn face_look(settings: &dyn PinnedSettings) -> FaceLook {
    FaceLook {
        quiet: settings.quiet_rows(),
        glass: use_glass(GlassSurface::Controls),
        top_app: settings.top_app_look(),
    }
}

/// What a press on a tile does in the fixture: the middle button closes the page of the top app, a press makes
/// the tab active.
fn tile_actions<S: 'static>() -> Rc<TabPressActions<S>> {
    Rc::new(TabPressActions {
        middle_click: Rc::new(|_: &mut S, id: &str| {
            placeholder::update(|f| {
                if let Some((_, tile)) = f.tabs.iter_mut().find(|(t, _)| t == id) {
                    tile.closed = true;
                    tile.active = false;
                }
            })
        }),
        // The tab menu (`openTabMenu`) has no port yet; the press dismisses the hover, as Ardia's does first.
        context_menu: Rc::new(|_: &mut S, _: &str, _: &str| {
            placeholder::update(|f| f.hovered = None)
        }),
        hold: Rc::new(|_: &mut S, _: &str, _: &str, _, _| None),
        click: Rc::new(|_: &mut S, _: &str, id: &str, _, _| {
            placeholder::update(|f| f.activate(id))
        }),
        press_out: Rc::new(|_: &mut S, _, _| {}),
    })
}

/// `PinnedTile` (`PinnedGrid.tsx:145-182`): the slot wrapper holds the folder drop ring and the tile; the tile
/// holds the press area with the face, and after it the overlays: the next meeting badge and the status marks.
/// The face gets no badge, so the glass tile hosts none beside its ring.
pub fn pinned_tile<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    fixture: &PinnedFixture,
    id: &str,
    place: TilePlace,
    look: FaceLook,
) -> Option<El> {
    let tile = fixture.tile(id)?;
    let hovered = fixture.hovered.as_deref() == Some(id);
    let state = FaceState {
        width: place.width,
        active: tile.active,
        selected: tile.selected,
        hovered,
        pressed: false,
    };
    let face =
        tile_face(theme, images, id, &tile, state, look, None).key(format!("tile-face-{id}"));
    let area = TabPressArea {
        window_id: WINDOW.to_owned(),
        tab_id: id.to_owned(),
        tooltip: None,
        plain_tooltip: false,
        title: tile.title.clone(),
        host: display_host_of(&tile.url),
    };
    let mut press = tab_press_area(
        &area,
        &HeldPress::default(),
        tile_actions::<S>(),
        None,
        face,
    )
    .key(format!("tile-press-{id}"))
    .radius(radius(RadiusName::Pinned));
    if !tile.active {
        press = press.press(theme.tab_pressed);
    }
    let unread = tile_unread(
        &TileUnread {
            fixture,
            dark: theme.dark,
        },
        id,
    );
    let overlays: Vec<El> = next_meeting_badge(Some(&tile.url))
        .into_iter()
        .chain(tile_status(
            theme,
            &tile,
            fixture.show_top_app_badges(),
            unread,
        ))
        .collect();
    let hover_id = id.to_owned();
    let body = el()
        .key(format!("tile-{id}"))
        .on_hover_change(move |_: &mut S, on, _| {
            placeholder::update(|f| f.hovered = on.then(|| hover_id.clone()))
        })
        .child(press)
        .child(
            el().key(format!("tile-overlays-{id}"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .children(overlays),
        );
    // The drop target of a tile comes from `sidebar-drag` (#228).
    let ring = folder_drop_ring(theme, false);
    let spring = slot_spring(place.width, place.width, place.sliding, false);
    Some(slot(
        format!("tile-slot-{id}"),
        place.x,
        place.y,
        spring,
        ring,
        body,
    ))
}

/// `PinnedGrid` (`PinnedGrid.tsx:26-58`): nothing with no tiles, else the tiles at their slots in a box of the
/// grid height, under the top gap of the list unless the grid is `flush`.
pub fn pinned_grid<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    fixture: &PinnedFixture,
    inner_width: f32,
    flush: bool,
    field_on_top: bool,
) -> Option<El> {
    let cells = fixture.tiles();
    if cells.is_empty() {
        return None;
    }
    let balanced = fixture.balanced_top_apps();
    let grid = pin_grid(cells.len(), inner_width, balanced);
    let look = face_look(fixture);
    let tiles = cells.iter().enumerate().filter_map(|(i, cell)| {
        let [x, y] = slot_place(i, grid);
        let place = TilePlace {
            x,
            y,
            width: grid.width,
            sliding: false,
        };
        match cell {
            TileEntry::Tab(id) => pinned_tile::<S>(theme, images, fixture, id, place, look),
            TileEntry::Folder { id } => folder_tile::<S>(theme, images, fixture, id, place, look),
        }
    });
    let height = pin_grid_height(cells.len(), inner_width, layout::pinned_height(), balanced);
    Some(
        el().key("pinned-grid")
            .mt(if flush {
                0.0
            } else {
                list_top_gap(field_on_top)
            })
            .child(el().w(inner_width).h(height).children(tiles)),
    )
}

/// `PinGlyph` (`PinnedGrid.tsx:141-143`).
fn pin_glyph(color: rune::Color) -> El {
    el().size(16.0, 16.0)
        .center()
        .child(symbol("pin", 13.0, WeightName::Regular, color))
}

/// `PinFieldZone` (`PinnedGrid.tsx:61-91`): the dashed box a drag drops on to pin a tab, `sidebarInset` in from
/// each side, with the pin glyph in the middle. While a drag is over it, the border is 1.5 points in the drop
/// mark colour.
pub fn pin_field_zone(theme: &Theme, top: f32, height: f32, active: bool) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let inset = layout::SIDEBAR_INSET;
    el().key("pin-field-zone")
        .pin(Some(inset), Some(top), Some(inset), None)
        .h(height)
        .radius(radius(RadiusName::Chrome))
        .border(
            if active { 1.5 } else { 1.0 },
            if active {
                tokens.drop_mark
            } else {
                tokens.drag_border
            },
        )
        .border_dash(4.0, 3.0)
        .fill(tokens.drag_silhouette)
        .center()
        .inert()
        .child(pin_glyph(if active {
            tokens.drop_mark
        } else {
            theme.text_secondary
        }))
}

/// The opacity of the pin slot zone (`PinnedGrid.tsx:97`): the tail gap over one slot pitch, clamped, or 1
/// while a drop pins with no gap.
pub fn pin_slot_opacity(gap: Option<f32>, active: bool) -> f32 {
    match gap {
        Some(gap) if gap != 0.0 => (gap / pin_slot_pitch()).clamp(0.0, 1.0),
        _ if active => 1.0,
        _ => 0.0,
    }
}

/// `PinSlotZone` (`PinnedGrid.tsx:93-139`): the slot of a new tile, a dashed tile in the drop zone fill at
/// `first_row_top` under `top`, at the opacity of [`pin_slot_opacity`].
pub fn pin_slot_zone(
    theme: &Theme,
    top: f32,
    first_row_top: f32,
    gap: Option<f32>,
    active: bool,
) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let inset = layout::SIDEBAR_INSET;
    el().key("pin-slot-zone")
        .pin(Some(inset), Some(top + first_row_top), Some(inset), None)
        .h(layout::pinned_height())
        .opacity(pin_slot_opacity(gap, active))
        .radius(radius(RadiusName::Pinned))
        .border(1.5, tokens.drop_mark)
        .border_dash(4.0, 3.0)
        .fill(theme.drop_zone_fill)
        .center()
        .inert()
        .child(pin_glyph(tokens.drop_mark))
}
