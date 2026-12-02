// Ported from ardia apps/browser/src/components/tabstrip/PinnedDock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The cells of the dock (`PinnedCell`, `PinnedDock.tsx:64-118`; `FolderCell`, `:120-177`) and the two folder
//! menus they open (`openTileFolderStripMenu`, `openTileFolderMenu`).
//!
//! Changes from Ardia:
//! - `NSMenu` draws the folder menus; here a [`Popover`] of menu rows does, under the folder cell or at the
//!   pointer.
//! - A pinned cell has no strip hover card: that card belongs to the chips (#318).
//! - The press area of a pinned cell is the sidebar one (`TabPressArea`); its middle click opens the tab in the
//!   background, as the issue asks.

use std::rc::Rc;

use ria_state::shared::url::display_host_of;
use rune::{El, PointerPress, Transition, col, el, row};

use super::cross::CELL_STEP;
use super::face::{FaceFlags, pinned_face};
use super::placeholder_dock::{self, DockMenu, MenuKind, slot_offset, strip_chip, take_press};
use super::state::{DockDrag, DragKind, PinnedStore, folder_cell as cell_of_folder};
use super::{FACE_HEIGHT, FACE_WIDTH, ITEM_HEIGHT, PINNED_CELL, PINNED_FACE_INSET, face_radius};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::IconImages;
use crate::sidebar::kit::press::{HeldPress, TabPressActions, TabPressArea, tab_press_area};
use crate::sidebar::pinned::placeholder::WINDOW;
use crate::ui::floating::glass::{GlassFill, GlassState};
use crate::ui::floating::menu::{MenuRow, menu_separator};
use crate::ui::floating::popover::{Popover, PopoverWidth};
use crate::ui::theme::{Theme, space};

/// `MOSAICS.strip` (`FolderTile.tsx:20`): the icon side, the gap and the padding of a strip mosaic.
const MOSAIC_CELL: f32 = 7.0;
const MOSAIC_GAP: f32 = space::XXS;
const MOSAIC_PAD: f32 = space::XXS;
/// The space between a folder cell and its strip menu.
const MENU_GAP: f32 = space::XS;

/// The box of a cell at slot `from` of the dock, at its shift (`PinnedDock.tsx:92`, `:142`): the dragged cell
/// lifts to drag level 2 and follows the pointer.
fn cell_box(key: String, from: usize, dragged: Option<DockDrag>, shift: f32) -> El {
    let (offset, anim) = slot_offset(dragged.is_some(), dragged.map_or(0.0, |d| d.dx), shift);
    el().key(key)
        .absolute(from as f32 * CELL_STEP, 0.5)
        .size(PINNED_CELL, ITEM_HEIGHT - 1.0)
        .offset(offset, 0.0)
        .offset_motion(anim)
        .paint_order(if dragged.is_some() { 2 } else { 0 })
}

/// The face box inside a cell (`PinnedDock.tsx:97-104`).
fn face_box() -> El {
    el().absolute(PINNED_FACE_INSET, PINNED_FACE_INSET)
        .size(FACE_WIDTH, FACE_HEIGHT)
}

/// What a press on a pinned cell does: a press activates the tab unless it ended a drag, and the middle
/// button opens it in the background.
fn cell_actions<S: 'static>() -> Rc<TabPressActions<S>> {
    Rc::new(TabPressActions {
        middle_click: Rc::new(|_: &mut S, id: &str| placeholder_dock::update(|f| f.wake(id))),
        // The tab menu (`openTabMenu`) belongs to the chips; the press dismisses the hover first, as Ardia's does.
        context_menu: Rc::new(|_: &mut S, _: &str, _: &str, _| {
            placeholder_dock::update(|f| f.hovered = None)
        }),
        hold: Rc::new(|_: &mut S, _: &str, _: &str, _, _| None),
        click: Rc::new(|_: &mut S, _: &str, id: &str, _, _| {
            if take_press() {
                placeholder_dock::update(|f| f.activate(id));
            }
        }),
        press_out: Rc::new(|_: &mut S, _, _| {}),
    })
}

/// `PinnedCell` (`PinnedDock.tsx:64-118`): the face in its press area, which drags in the dock and out to the
/// strip. Over the strip the face hides and the full chip fades in at the pointer. Nothing when the store has
/// no such tab.
pub fn pinned_cell<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    store: &dyn PinnedStore,
    id: &str,
    from: usize,
    drag: Option<DockDrag>,
    shift: f32,
) -> Option<El> {
    let tab = store.tab(id)?;
    let mine = drag.filter(|d| d.kind == DragKind::Tile && d.from == from);
    let crossed = mine.is_some_and(|d| d.crossed);
    let active = store.is_active(id);
    let flags = FaceFlags {
        active,
        hovered: store.hovered(id),
        pressed: store.pressed(id),
    };
    let face = pinned_face(theme, images, store, id, flags, true)?;
    let area = TabPressArea {
        window_id: WINDOW.to_owned(),
        tab_id: id.to_owned(),
        tooltip: None,
        plain_tooltip: false,
        title: tab.title.clone(),
        host: display_host_of(&tab.url),
    };
    let (hover_id, drag_id) = (id.to_owned(), id.to_owned());
    let press = tab_press_area(
        &area,
        &HeldPress::default(),
        cell_actions::<S>(),
        None,
        face,
    )
    .on_hover_change(move |_: &mut S, on, _| placeholder_dock::hover(&hover_id, on))
    .on_drag(move |_: &mut S, d, _| placeholder_dock::drag(DragKind::Tile, from, &drag_id, d));
    let chip = crossed.then(|| {
        el().absolute(0.0, -0.5)
            .transition(Transition::opacity())
            .inert()
            .child(strip_chip(
                theme,
                images,
                id,
                &tab,
                store.chip(),
                active,
                false,
            ))
    });
    Some(
        cell_box(format!("dock-cell-{id}"), from, mine, shift)
            .child(
                face_box()
                    .opacity(if crossed { 0.0 } else { 1.0 })
                    .child(press),
            )
            .children(chip),
    )
}

/// `FolderMosaic` at strip scale (`FolderTile.tsx:95-113`): up to four icons, two to a row.
fn mosaic(
    theme: &Theme,
    images: &dyn IconImages,
    store: &dyn PinnedStore,
    members: &[String],
) -> El {
    let mut icons = members.iter().take(4).map(|id| {
        let icon = store.tab(id).map(|tab| {
            let mut icon = TabIcon::from_facts(&tab, false);
            icon.tab_id = Some(id.clone());
            icon.size = Some(MOSAIC_CELL);
            tab_icon(theme, images, &icon)
        });
        el().size(MOSAIC_CELL, MOSAIC_CELL).center().children(icon)
    });
    let mut rows = Vec::with_capacity(2);
    loop {
        let pair: Vec<El> = icons.by_ref().take(2).collect();
        if pair.is_empty() {
            break;
        }
        rows.push(row().gap(MOSAIC_GAP).children(pair));
    }
    let side = MOSAIC_PAD * 2.0 + MOSAIC_CELL * 2.0 + MOSAIC_GAP;
    el().size(side, side)
        .padding(MOSAIC_PAD)
        .center()
        .inert()
        .child(col().gap(MOSAIC_GAP).items_center().children(rows))
}

/// `FolderCell` (`PinnedDock.tsx:120-177`): the mosaic of the folder with a hover and press plate. A press opens
/// the folder strip menu, a secondary press the tile folder menu, and a drag reorders the cell in the dock.
pub fn folder_cell<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    store: &dyn PinnedStore,
    folder: &str,
    from: usize,
    drag: Option<DockDrag>,
    shift: f32,
) -> El {
    let key = cell_of_folder(folder);
    let members = store.folder_members(folder);
    let label = store.folder_label(folder);
    let hovered = store.hovered(&key);
    let pressed = store.pressed(&key);
    let mine = drag.filter(|d| d.kind == DragKind::Folder && d.from == from);
    let lit = (hovered || pressed).then(|| {
        let plate = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
        if store.glass() {
            plate.child(
                GlassFill::new(face_radius())
                    .state(if pressed {
                        GlassState::Pressed
                    } else {
                        GlassState::Lit
                    })
                    .build(theme),
            )
        } else {
            plate.radius(face_radius()).fill(if pressed {
                theme.tab_pressed
            } else {
                theme.tab_hover
            })
        }
    });
    let (hover_key, drag_key) = (key.clone(), key.clone());
    let (press_folder, menu_folder) = (folder.to_owned(), folder.to_owned());
    let face = face_box()
        .center()
        .role("button")
        .label(label.clone())
        .help(format!("{label}\nShow Folder"))
        .children(lit)
        .child(mosaic(theme, images, store, &members))
        .on_hover_change(move |_: &mut S, on, _| placeholder_dock::hover(&hover_key, on))
        .on_press(move |_: &mut S| {
            if take_press() {
                open_strip_menu(&press_folder, from);
            }
        })
        .on_secondary_press(move |_: &mut S, at: PointerPress, _| {
            placeholder_dock::update(|f| {
                f.menu = Some(DockMenu {
                    kind: MenuKind::Tile,
                    folder: menu_folder.clone(),
                    at: [at.x, at.y],
                })
            })
        })
        .on_drag(move |_: &mut S, d, _| {
            placeholder_dock::drag(DragKind::Folder, from, &drag_key, d)
        });
    cell_box(format!("dock-folder-{folder}"), from, mine, shift).child(face)
}

/// `openTileFolderStripMenu`: the menu opens under the folder cell.
fn open_strip_menu(folder: &str, from: usize) {
    placeholder_dock::update(|f| {
        let [x, y, _, h] = f.dock_rect;
        f.menu = Some(DockMenu {
            kind: MenuKind::Strip,
            folder: folder.to_owned(),
            at: [x + from as f32 * CELL_STEP, y + h + MENU_GAP],
        });
    });
}

/// "N Tab" or "N Tabs".
fn tabs_label(count: usize) -> String {
    if count == 1 {
        "Tab".to_owned()
    } else {
        format!("{count} Tabs")
    }
}

/// The open folder menu: the strip menu lists the folder tabs with a check on the active one and Rename
/// (`tileFolderMenuItems`, `topStrip.ts:135-141`); the tile menu unpins, renames or removes the folder
/// (`openTileFolderMenu`).
pub fn folder_menu<S: 'static>(store: &dyn PinnedStore, menu: Option<&DockMenu>) -> Option<El> {
    let menu = menu?;
    let folder = menu.folder.clone();
    let close_with = |change: fn(&mut placeholder_dock::DockFixture, &str)| {
        let folder = folder.clone();
        move |_: &mut S| {
            placeholder_dock::update(|f| {
                f.menu = None;
                change(f, &folder);
            })
        }
    };
    // shortcut: Rename stays off until the platform prompt (`platform/dialogs`) has a port; then it asks the name.
    let rename = MenuRow::new("Rename...")
        .icon("pencil")
        .disabled(true)
        .build();
    let rows = match menu.kind {
        MenuKind::Strip => {
            let mut rows: Vec<El> = store
                .folder_members(&folder)
                .into_iter()
                .filter_map(|id| {
                    let tab = store.tab(&id)?;
                    let mut item = MenuRow::new(tab.title);
                    if store.is_active(&id) {
                        item = item.icon("checkmark");
                    }
                    Some(
                        item.on_press(move |_: &mut S| {
                            placeholder_dock::update(|f| {
                                f.menu = None;
                                f.activate(&id);
                            })
                        })
                        .build(),
                    )
                })
                .collect();
            rows.push(menu_separator());
            rows.push(rename);
            rows
        }
        MenuKind::Tile => {
            let count = store.folder_members(&folder).len();
            vec![
                MenuRow::new(format!("Unpin {}", tabs_label(count)))
                    .icon("pin.slash")
                    .on_press(close_with(|f, folder| f.unpin_folder(folder)))
                    .build(),
                menu_separator(),
                rename,
                menu_separator(),
                MenuRow::new("Remove Folder")
                    .icon("folder.badge.minus")
                    .on_press(close_with(|f, folder| f.dissolve_folder(folder)))
                    .build(),
            ]
        }
    };
    let [x, y] = menu.at;
    Some(
        Popover::<S>::new(PopoverWidth::S, y)
            .left(x)
            .on_dismiss(|_: &mut S, _| placeholder_dock::update(|f| f.menu = None))
            .build("dock-folder-menu", || col().children(rows)),
    )
}
