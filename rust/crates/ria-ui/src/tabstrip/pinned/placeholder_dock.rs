// Ported from ardia apps/browser/src/components/tabstrip/PinnedDock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder data of the dock: three pinned tabs, one folder tile of three tabs and one active tile,
//! before three strip tabs. It implements [`PinnedStore`] and runs the drags of `useStripDrag` with the cross
//! moves of [`super::cross`].
//!
//! Changes from Ardia:
//! - The browser store keeps the pins, the tabs and the drag values; here one thread-local fixture does, until
//!   a `ria-state` pins and tabs module replaces it.
//! - The strip tabs are placeholder chips: the chip of #318 replaces [`strip_chip`] when it lands.

use std::cell::RefCell;

use rune::{Anim, Drag, El, Phase, el, row, text};

use super::cross::{
    CELL_STEP, Room, Shifts, dock_width, drop_index, pin_out_at, pin_out_clear, pin_out_land,
    reorder_room, settle, tab_in_at, tab_in_clear, tab_in_land, tile_hold,
};
use super::face::{FaceFlags, pinned_face};
use super::state::{DockDrag, DragKind, PinnedStore, TileTheme, folder_cell};
use super::{
    CHIP_HAIRLINE, DOCK_GAP, FAVICON, GAP, ITEM_HEIGHT, ITEM_TOP, LIFT_SLOP, MAX_CHIP, PINNED_CELL,
    PINNED_SPACING, STRIP_PAD, slide_or_step, tab_radius,
};
use crate::media::players::fixture::MediaAccess;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::IconImages;
use crate::sidebar::pinned::placeholder::{TileData, TopAppLook};
use crate::ui::floating::glass::{GlassSurface, use_glass};
use crate::ui::motion::hover_swap;
use crate::ui::theme::tokens::from_srgb;
use crate::ui::theme::{Theme, TypeSize, text_style};

/// The width of a placeholder strip chip.
// shortcut: one width for every chip; the strip layout of #316 (`stripGroups.ts`) gives each tab its own.
pub const CHIP: f32 = 150.0;

/// Which folder menu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    /// `openTileFolderStripMenu`: the folder tabs and Rename.
    Strip,
    /// `openTileFolderMenu`: Unpin, Rename and Remove Folder.
    Tile,
}

/// An open folder menu and where it opens, in window points.
#[derive(Clone, Debug, PartialEq)]
pub struct DockMenu {
    pub kind: MenuKind,
    pub folder: String,
    pub at: [f32; 2],
}

/// A tile folder: its label and its tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct DockFolder {
    pub id: String,
    pub label: String,
    pub members: Vec<String>,
}

/// The dock fixture.
#[derive(Clone, Debug)]
pub struct DockFixture {
    pub cells: Vec<String>,
    pub folders: Vec<DockFolder>,
    pub strip: Vec<String>,
    pub tabs: Vec<(String, TileData)>,
    pub themes: Vec<(String, TileTheme)>,
    pub access: Vec<(String, MediaAccess)>,
    pub active: String,
    pub hovered: Option<String>,
    pub pressed: Option<String>,
    pub badges: bool,
    pub minimal: bool,
    pub top_app: TopAppLook,
    pub chip: f32,
    pub shifts: Shifts,
    pub drag: Option<DockDrag>,
    /// The last press ended a drag, so it opens nothing.
    pub dragged: bool,
    pub menu: Option<DockMenu>,
    /// The dock box in window points, as its layout reports it.
    pub dock_rect: [f32; 4],
}

fn tab(title: &str, url: &str, unread: usize) -> TileData {
    TileData {
        title: title.to_owned(),
        url: url.to_owned(),
        profile_id: "default".to_owned(),
        unread,
        ..Default::default()
    }
}

impl Default for DockFixture {
    fn default() -> DockFixture {
        let tabs = [
            ("mail", "Inbox", "https://mail.example.com/inbox", 3),
            ("cal", "Calendar", "https://calendar.example.com/week", 0),
            (
                "docs",
                "Quarterly plan",
                "https://docs.example.com/d/plan",
                0,
            ),
            (
                "figma",
                "Design review",
                "https://figma.example.com/file",
                0,
            ),
            ("issues", "Issues", "https://issues.example.com/team", 0),
            ("notes", "Notes", "https://notes.example.com/today", 0),
            ("news", "Morning news", "https://news.example.com", 0),
            (
                "wiki",
                "Rust (programming language)",
                "https://wiki.example.org/Rust",
                0,
            ),
            ("shop", "Cart", "https://shop.example.com/cart", 0),
        ]
        .into_iter()
        .map(|(id, title, url, unread)| (id.to_owned(), tab(title, url, unread)))
        .collect();
        let ids = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        DockFixture {
            cells: vec![
                "mail".to_owned(),
                "cal".to_owned(),
                "docs".to_owned(),
                folder_cell("work"),
            ],
            folders: vec![DockFolder {
                id: "work".to_owned(),
                label: "Work".to_owned(),
                members: ids(&["figma", "issues", "notes"]),
            }],
            strip: ids(&["news", "wiki", "shop"]),
            tabs,
            themes: vec![(
                "cal".to_owned(),
                TileTheme::Template {
                    fill: from_srgb([47.0, 111.0, 235.0], 0.2),
                    stroke: from_srgb([47.0, 111.0, 235.0], 1.0),
                },
            )],
            access: vec![(
                "docs".to_owned(),
                MediaAccess {
                    microphone: true,
                    ..Default::default()
                },
            )],
            active: "cal".to_owned(),
            hovered: None,
            pressed: None,
            badges: true,
            minimal: false,
            top_app: TopAppLook::Ring,
            chip: CHIP,
            shifts: Shifts::default(),
            drag: None,
            dragged: false,
            menu: None,
            dock_rect: [0.0; 4],
        }
    }
}

impl PinnedStore for DockFixture {
    fn pinned_ids(&self) -> Vec<String> {
        self.cells.clone()
    }
    fn folder_members(&self, folder: &str) -> Vec<String> {
        self.folder(folder)
            .map(|f| f.members.clone())
            .unwrap_or_default()
    }
    fn folder_label(&self, folder: &str) -> String {
        self.folder(folder)
            .map(|f| f.label.clone())
            .unwrap_or_default()
    }
    fn strip_ids(&self) -> Vec<String> {
        self.strip.clone()
    }
    fn tab(&self, id: &str) -> Option<TileData> {
        self.tabs
            .iter()
            .find(|(t, _)| t == id)
            .map(|(_, d)| d.clone())
    }
    fn tile_theme(&self, id: &str) -> Option<TileTheme> {
        self.themes
            .iter()
            .find(|(t, _)| t == id)
            .map(|(_, d)| d.clone())
    }
    fn access(&self, id: &str) -> Option<MediaAccess> {
        self.access.iter().find(|(t, _)| t == id).map(|(_, a)| *a)
    }
    fn is_active(&self, id: &str) -> bool {
        self.active == id
    }
    fn hovered(&self, id: &str) -> bool {
        self.hovered.as_deref() == Some(id)
    }
    fn pressed(&self, id: &str) -> bool {
        self.pressed.as_deref() == Some(id)
    }
    fn badges(&self) -> bool {
        self.badges
    }
    fn minimal(&self) -> bool {
        self.minimal
    }
    fn glass(&self) -> bool {
        use_glass(GlassSurface::Controls)
    }
    fn top_app(&self) -> TopAppLook {
        self.top_app
    }
    fn chip(&self) -> f32 {
        self.chip
    }
    fn shifts(&self) -> Shifts {
        self.shifts.clone()
    }
    fn drag(&self) -> Option<DockDrag> {
        self.drag
    }
}

impl DockFixture {
    pub fn folder(&self, id: &str) -> Option<&DockFolder> {
        self.folders.iter().find(|f| f.id == id)
    }

    /// The room of the drags: the dock cells before the strip chips.
    pub fn room(&self) -> Room {
        Room::new(
            self.cells.len(),
            &vec![self.chip; self.strip.len()],
            self.chip,
        )
    }

    /// `clickTab`: the tab becomes active and loads.
    pub fn activate(&mut self, id: &str) {
        self.active = id.to_owned();
        self.wake(id);
    }

    /// The middle click of a pinned tile (`TabPressArea`): the tab loads in the background.
    pub fn wake(&mut self, id: &str) {
        if let Some((_, tab)) = self.tabs.iter_mut().find(|(t, _)| t == id) {
            tab.sleeping = false;
        }
    }

    /// `dropAt(ids, { zone: "list" })`: dock cell `from` leaves the dock for strip slot `k`.
    pub fn unpin(&mut self, from: usize, k: usize) {
        if from < self.cells.len() {
            let id = self.cells.remove(from);
            self.strip.insert(k.min(self.strip.len()), id);
        }
    }

    /// `dropAt(ids, { zone: "pins" })`: strip tab `from` enters the dock at cell `j`.
    pub fn pin(&mut self, from: usize, j: usize) {
        if from < self.strip.len() {
            let id = self.strip.remove(from);
            self.cells.insert(j.min(self.cells.len()), id);
        }
    }

    /// "Unpin N Tabs" of the tile folder menu: the folder tabs go to the strip end.
    pub fn unpin_folder(&mut self, folder: &str) {
        let cell = folder_cell(folder);
        self.cells.retain(|c| *c != cell);
        if let Some(i) = self.folders.iter().position(|f| f.id == folder) {
            let gone = self.folders.remove(i);
            self.strip.extend(gone.members);
        }
    }

    /// "Remove Folder": the folder tabs stay pinned, in the place of the folder.
    pub fn dissolve_folder(&mut self, folder: &str) {
        let cell = folder_cell(folder);
        let Some(at) = self.cells.iter().position(|c| *c == cell) else {
            return;
        };
        let members = self.folder_members(folder);
        self.cells.splice(at..=at, members);
        self.folders.retain(|f| f.id != folder);
    }
}

/// Moves one item of `list` from `from` to `to`.
fn move_item(list: &mut Vec<String>, from: usize, to: usize) {
    if from < list.len() {
        let id = list.remove(from);
        list.insert(to.min(list.len()), id);
    }
}

thread_local! {
    static FIXTURE: RefCell<DockFixture> = RefCell::new(DockFixture::default());
}

/// The fixture as it is now.
pub fn fixture() -> DockFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the fixture.
pub fn update(change: impl FnOnce(&mut DockFixture)) {
    FIXTURE.with(|f| change(&mut f.borrow_mut()));
}

/// Put the fixture back in its first state.
pub fn reset() {
    update(|f| *f = DockFixture::default());
}

/// One phase of a drag, from [`Drag`]: where the pointer grabs the slot, its travel, or the release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Down { grab: f32 },
    Move { dx: f32 },
    Up { cancelled: bool },
}

impl Step {
    pub fn of(d: &Drag) -> Step {
        match d.phase {
            Phase::Down => Step::Down { grab: d.start_x },
            Phase::Move => Step::Move { dx: d.dx },
            Phase::Up => Step::Up {
                cancelled: d.cancelled(),
            },
        }
    }
}

/// A drag step of `useStripDrag` on the slot `from` of `kind`; `key` is the cell or the tab under the press.
pub fn drag_step(f: &mut DockFixture, kind: DragKind, from: usize, key: &str, step: Step) {
    let room = f.room();
    match step {
        Step::Down { grab } => {
            f.pressed = Some(key.to_owned());
            f.dragged = false;
            f.drag = Some(DockDrag {
                kind,
                from,
                dx: 0.0,
                grab,
                lifted: false,
                crossed: false,
            });
        }
        Step::Move { dx } => {
            let Some(mut drag) = f.drag.filter(|g| g.kind == kind && g.from == from) else {
                return;
            };
            if !drag.lifted && dx.abs() < LIFT_SLOP {
                return;
            }
            drag.lifted = true;
            f.pressed = None;
            drag.dx = dx;
            drag.crossed = match kind {
                DragKind::Tile => {
                    // `range` (`PinnedDock.tsx:74-75`): from the dock start to the end of the last strip tab.
                    let left = room.dock.lefts[from];
                    let end = room.top.end().unwrap_or(MAX_CHIP);
                    drag.dx = dx.clamp(
                        -left,
                        (end - room.dock_left - left - PINNED_CELL).max(-left),
                    );
                    let crossed = pin_out_at(&room, from, drag.dx, &mut f.shifts);
                    if !crossed {
                        pin_out_clear(&room, &mut f.shifts);
                        let to = drop_index(&room.dock, from, drag.dx);
                        reorder_room(&room.dock, from, to, PINNED_SPACING, &mut f.shifts.dock);
                    }
                    crossed
                }
                DragKind::Folder => {
                    let to = drop_index(&room.dock, from, drag.dx);
                    reorder_room(&room.dock, from, to, PINNED_SPACING, &mut f.shifts.dock);
                    false
                }
                DragKind::Tab => {
                    let crossed = tab_in_at(&room, from, drag.dx, drag.grab, &mut f.shifts);
                    if !crossed {
                        tab_in_clear(&room, &mut f.shifts);
                        let to = drop_index(&room.top, from, drag.dx);
                        reorder_room(&room.top, from, to, GAP, &mut f.shifts.top);
                    }
                    crossed
                }
            };
            f.drag = Some(drag);
        }
        Step::Up { cancelled } => {
            let drag = f.drag.take();
            f.pressed = None;
            settle(&mut f.shifts);
            let Some(drag) = drag.filter(|g| g.lifted && g.kind == kind && g.from == from) else {
                return;
            };
            f.dragged = true;
            if cancelled {
                return;
            }
            match kind {
                DragKind::Tile => match pin_out_land(&room, from, drag.dx) {
                    Some((k, _)) => f.unpin(from, k),
                    None => move_item(&mut f.cells, from, drop_index(&room.dock, from, drag.dx)),
                },
                DragKind::Folder => {
                    move_item(&mut f.cells, from, drop_index(&room.dock, from, drag.dx))
                }
                DragKind::Tab => match tab_in_land(&room, from, drag.dx, drag.grab) {
                    Some((j, _)) => f.pin(from, j),
                    None => move_item(&mut f.strip, from, drop_index(&room.top, from, drag.dx)),
                },
            }
        }
    }
}

/// Run [`drag_step`] on the fixture.
pub fn drag(kind: DragKind, from: usize, key: &str, d: &Drag) {
    update(|f| drag_step(f, kind, from, key, Step::of(d)));
}

/// The pointer enters or leaves the cell or the tab `key`.
pub fn hover(key: &str, on: bool) {
    update(|f| {
        if on {
            f.hovered = Some(key.to_owned());
        } else if f.hovered.as_deref() == Some(key) {
            f.hovered = None;
        }
    });
}

/// A press that did not end a drag: consume the flag of the drag either way.
pub fn take_press() -> bool {
    let mut press = false;
    update(|f| {
        press = !f.dragged;
        f.dragged = false;
    });
    press
}

/// The shift of a slot and its curve: the dragged slot follows the pointer at once, the others spring.
pub fn slot_offset(dragged: bool, travel: f32, shift: f32) -> (f32, Anim) {
    if dragged {
        (travel, Anim::INSTANT)
    } else {
        (shift, slide_or_step().into())
    }
}

/// A placeholder strip chip: the icon and the title on the resting plate, with the hover fill.
pub fn strip_chip(
    theme: &Theme,
    images: &dyn IconImages,
    id: &str,
    tab: &TileData,
    width: f32,
    active: bool,
    hovered: bool,
) -> El {
    let mut icon = TabIcon::from_facts(tab, false);
    icon.tab_id = Some(id.to_owned());
    icon.size = Some(FAVICON);
    let plate = el()
        .size(width, ITEM_HEIGHT)
        .radius(tab_radius())
        .border(CHIP_HAIRLINE, theme.pinned_resting_stroke);
    let plate = if active {
        plate.fill(theme.pinned_selected_fill)
    } else {
        plate.fill(theme.pinned_resting)
    };
    plate
        .child(
            hover_swap(None)
                .shown(hovered && !active)
                .color(theme.tab_hover)
                .radius(tab_radius())
                .build(),
        )
        .child(
            row()
                .pin(Some(9.5), Some(0.0), Some(6.0), Some(0.0))
                .gap(5.0)
                .items_center()
                .inert()
                .child(tab_icon(theme, images, &icon))
                .child(
                    text(tab.title.clone())
                        .font(text_style(TypeSize::Small))
                        .color(theme.text_tab)
                        .truncate(),
                ),
        )
}

/// The strip tabs after the dock: each one presses active, drags in the strip and pins in to the dock.
pub fn strip_tabs<S: 'static>(
    theme: &Theme,
    images: &dyn IconImages,
    fixture: &DockFixture,
) -> Vec<El> {
    let room = fixture.room();
    let origin = strip_origin(fixture.cells.len());
    let held = fixture.drag.filter(|d| d.kind == DragKind::Tab && d.lifted);
    fixture
        .strip
        .iter()
        .enumerate()
        .filter_map(|(i, id)| {
            let tab = fixture.tab(id)?;
            let mine = held.filter(|d| d.from == i);
            let dragged = mine.is_some();
            let crossed = mine.is_some_and(|d| d.crossed);
            let (offset, anim) = slot_offset(
                dragged,
                mine.map_or(0.0, |d| d.dx),
                fixture.shifts.top_at(i),
            );
            let chip = strip_chip(
                theme,
                images,
                id,
                &tab,
                room.top.widths[i],
                fixture.is_active(id),
                fixture.hovered(id),
            )
            .opacity(if crossed { 0.0 } else { 1.0 });
            // While the tab is over the dock, its tile fades in at the pointer and holds at the dock end.
            let tile = mine.filter(|d| d.crossed).map(|d| {
                let start = room.top.lefts[i] + d.grab - PINNED_CELL / 2.0;
                let limit = room.dock_left + room.dock.len() as f32 * CELL_STEP - start;
                let flags = FaceFlags {
                    active: fixture.is_active(id),
                    ..Default::default()
                };
                el().absolute(d.grab - PINNED_CELL / 2.0 + tile_hold(d.dx, limit), 0.0)
                    .transition(rune::Transition::opacity())
                    .inert()
                    .children(pinned_face(theme, images, fixture, id, flags, false))
            });
            let (press_id, hover_id, drag_id) = (id.clone(), id.clone(), id.clone());
            Some(
                el().key(format!("strip-tab-{id}"))
                    .absolute(origin + room.top.lefts[i], ITEM_TOP)
                    .offset(offset, 0.0)
                    .offset_motion(anim)
                    .paint_order(if dragged { 2 } else { 0 })
                    .role("button")
                    .label(tab.title.clone())
                    .child(chip)
                    .children(tile)
                    .on_hover_change(move |_: &mut S, on, _| hover(&hover_id, on))
                    .on_press(move |_: &mut S| {
                        if take_press() {
                            update(|f| f.activate(&press_id));
                        }
                    })
                    .on_drag(move |_: &mut S, d, _| drag(DragKind::Tab, i, &drag_id, d)),
            )
        })
        .collect()
}

/// The left of the first strip slot: the strip padding, then the dock and its gap when it has cells.
pub fn strip_origin(cells: usize) -> f32 {
    if cells == 0 {
        STRIP_PAD
    } else {
        STRIP_PAD + dock_width(cells) + DOCK_GAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabstrip::pinned::state::folder_id_of_cell;

    const DOWN: Step = Step::Down { grab: 10.0 };
    const UP: Step = Step::Up { cancelled: false };

    fn moved(dx: f32) -> Step {
        Step::Move { dx }
    }

    #[test]
    fn the_fixture_has_three_tiles_a_folder_and_an_active_tile() {
        let f = DockFixture::default();
        let folders = f
            .cells
            .iter()
            .filter(|c| folder_id_of_cell(c).is_some())
            .count();
        assert_eq!((f.cells.len() - folders, folders), (3, 1));
        assert!(f.cells.iter().any(|c| f.is_active(c)));
    }

    #[test]
    fn a_tile_dragged_onto_the_strip_unpins() {
        let mut f = DockFixture::default();
        drag_step(&mut f, DragKind::Tile, 2, "docs", DOWN);
        drag_step(&mut f, DragKind::Tile, 2, "docs", moved(200.0));
        assert!(f.drag.is_some_and(|d| d.crossed));
        assert!(f.shifts.grow < 0.0);
        drag_step(&mut f, DragKind::Tile, 2, "docs", UP);
        assert!(!f.cells.contains(&"docs".to_owned()));
        assert!(f.strip.contains(&"docs".to_owned()));
        assert_eq!(f.shifts, Shifts::default());
        assert!(f.dragged);
    }

    #[test]
    fn a_strip_tab_dragged_onto_the_dock_pins() {
        let mut f = DockFixture::default();
        drag_step(&mut f, DragKind::Tab, 0, "news", DOWN);
        drag_step(&mut f, DragKind::Tab, 0, "news", moved(-80.0));
        assert!(f.drag.is_some_and(|d| d.crossed));
        assert_eq!(f.shifts.grow, CELL_STEP);
        drag_step(&mut f, DragKind::Tab, 0, "news", UP);
        assert!(f.cells.contains(&"news".to_owned()));
        assert!(!f.strip.contains(&"news".to_owned()));
    }

    #[test]
    fn a_short_press_is_not_a_drag() {
        let mut f = DockFixture::default();
        drag_step(&mut f, DragKind::Tile, 0, "mail", DOWN);
        assert!(f.pressed.is_some());
        drag_step(&mut f, DragKind::Tile, 0, "mail", moved(4.0));
        drag_step(&mut f, DragKind::Tile, 0, "mail", UP);
        assert!(!f.dragged);
        assert_eq!(f.cells[0], "mail");
    }

    #[test]
    fn folder_menu_actions_move_the_members() {
        let mut f = DockFixture::default();
        f.dissolve_folder("work");
        assert!(
            f.cells
                .ends_with(&["figma".to_owned(), "issues".to_owned(), "notes".to_owned()])
        );
        let mut f = DockFixture::default();
        f.unpin_folder("work");
        assert_eq!(f.cells.len(), 3);
        assert_eq!(f.strip.len(), 6);
    }
}
