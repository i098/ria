// Ported from ardia apps/browser/src/components/sidebar/fixtures/dragScene.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports fixtures/dragWorld.mjs, dragTrace.mjs and nativeFakes.mjs.

//! The scenes of the drag tests (`fixtures/drag*.mjs`) as builders.
//!
//! Changes from Ardia:
//! - A scene uses tab ids as names (`a`, `g1`, `p1`) and [`SampleStore`] for the store, so there is no browser
//!   store to hydrate and no labeller to turn ids into hosts.
//! - `fakeView` is a frame in [`LayoutFrames`]; a measure is synchronous, so a held measure does not port.
//! - `nativeFakes.mjs` records the Escape capture; [`SampleStore::escape`] records it here.
//! - The recorded traces of `dragZones.json`, `dragTiles.json` and `dragSession.json` are [`Trace`] builders: a test
//!   moves the pointer through the same points and asserts the same facts of each step.

use std::rc::Rc;

use super::controller::DragController;
use super::geometry::DragMarks;
use super::model::{
    DragDrop, EntryKind, Frame, ItemSpec, Kind, LayoutFrames, SampleStore, Section, TailPlace,
    entry_key, tail_key,
};
use super::pin_zone::{TILE_GAP, pin_grid};
use crate::ui::theme::layout;

pub fn row_h() -> f32 {
    layout::row_height()
}
pub fn gap() -> f32 {
    layout::row_gap()
}
pub fn pitch() -> f32 {
    row_h() + gap()
}
pub fn tile_h() -> f32 {
    layout::pinned_height()
}
pub const LEFT: f32 = 6.0;
pub const WIDTH: f32 = 180.0;
pub const INDENT: f32 = 16.0;

pub type Controller = DragController<SampleStore, LayoutFrames>;

pub fn tab(id: &str) -> String {
    entry_key(EntryKind::Tab, id)
}

/// One registered view of a scene.
#[derive(Clone, Debug)]
pub struct Entry {
    pub key: String,
    pub spec: ItemSpec,
    pub frame: Frame,
    pub header: Option<Frame>,
}

/// Where a builder places a row: its section, its group and its depth.
#[derive(Clone, Debug)]
pub struct Place {
    pub section: Section,
    pub parent: Option<String>,
    pub depth: usize,
}

impl Default for Place {
    fn default() -> Place {
        Place {
            section: Section::List,
            parent: None,
            depth: 0,
        }
    }
}

impl Place {
    pub fn section(section: Section) -> Place {
        Place {
            section,
            ..Place::default()
        }
    }
}

/// `sceneLayout` (`dragScene.mjs:52-133`): rows, groups and tiles from the top down.
#[derive(Clone, Debug)]
pub struct Scene {
    pub y: f32,
    pub x: f32,
    pub width: f32,
    pub entries: Vec<Entry>,
}

impl Scene {
    pub fn new(top: f32) -> Scene {
        Scene {
            y: top,
            x: LEFT,
            width: WIDTH,
            entries: Vec::new(),
        }
    }

    fn spec(kind: Kind, tabs: &[&str], at: &Place) -> ItemSpec {
        let mut spec = ItemSpec::new(kind, at.section, tabs);
        spec.parent_group = at.parent.clone();
        spec
    }

    fn line(&self, depth: usize, h: f32) -> Frame {
        let indent = depth as f32 * INDENT;
        Frame::new(self.x + indent, self.y, self.width - indent, h)
    }

    pub fn skip(&mut self, dy: f32) -> &mut Scene {
        self.y += dy;
        self
    }

    pub fn row(&mut self, id: &str, at: &Place) -> &mut Scene {
        self.row_keyed(&tab(id), id, at)
    }

    pub fn row_keyed(&mut self, key: &str, id: &str, at: &Place) -> &mut Scene {
        let frame = self.line(at.depth, row_h());
        self.entries.push(Entry {
            key: key.into(),
            spec: Self::spec(Kind::Row, &[id], at),
            frame,
            header: None,
        });
        self.y += pitch();
        self
    }

    pub fn split(&mut self, split_id: &str, tabs: &[&str], at: &Place) -> &mut Scene {
        let frame = self.line(at.depth, row_h());
        let key = entry_key(EntryKind::Split, split_id);
        self.entries.push(Entry {
            key,
            spec: Self::spec(Kind::Split, tabs, at),
            frame,
            header: None,
        });
        self.y += pitch();
        self
    }

    /// A group with its header, its members and its tail. `members` gets the place of a member.
    pub fn group(
        &mut self,
        group_id: &str,
        tabs: &[&str],
        at: &Place,
        collapsed: bool,
        members: impl FnOnce(&mut Scene, &Place),
    ) -> &mut Scene {
        let start = self.y;
        let header = self.line(at.depth, row_h());
        self.y += pitch();
        let inner = Place {
            section: at.section,
            parent: Some(group_id.into()),
            depth: at.depth + 1,
        };
        if !collapsed {
            members(self, &inner);
            let tail = Frame::new(
                self.x + inner.depth as f32 * INDENT,
                self.y - gap(),
                self.width - inner.depth as f32 * INDENT,
                0.0,
            );
            let spec = Self::spec(Kind::Tail, &[], &inner);
            let spec = ItemSpec {
                section: at.section,
                ..spec
            };
            self.entries.push(Entry {
                key: tail_key(TailPlace::Group(group_id)),
                spec,
                frame: tail,
                header: None,
            });
        }
        let kind = Kind::Group {
            group_id: group_id.into(),
            collapsed,
            folded_height: row_h(),
        };
        let indent = at.depth as f32 * INDENT;
        let frame = Frame::new(
            self.x + indent,
            start,
            self.width - indent,
            self.y - start - gap(),
        );
        let entry = Entry {
            key: entry_key(EntryKind::Group, group_id),
            spec: Self::spec(kind, tabs, at),
            frame,
            header: Some(header),
        };
        // Ardia splices the group in just before its own tail, after its members (`dragScene.mjs:89`).
        let at_index = self.entries.len() - usize::from(!collapsed);
        self.entries.insert(at_index, entry);
        self
    }

    /// A live folder block of the pinned area: a header row, and `rows` rows under it when open.
    pub fn live(&mut self, folder_id: &str, collapsed: bool, rows: usize) -> &mut Scene {
        let h = row_h()
            + if collapsed {
                0.0
            } else {
                rows as f32 * pitch()
            };
        let kind = Kind::Live {
            live_folder_id: folder_id.into(),
            collapsed,
            folded_height: row_h(),
        };
        let frame = self.line(0, h);
        let header = Some(self.line(0, row_h()));
        let spec = ItemSpec::new(kind, Section::PinnedGroups, &[]);
        self.entries.push(Entry {
            key: entry_key(EntryKind::Live, folder_id),
            spec,
            frame,
            header,
        });
        self.y += h + gap();
        self
    }

    /// `folderMembers` (`dragScene.mjs`): one member row of the open folder panel per tab, keyed `fm:<id>`.
    pub fn folder_members(&mut self, tabs: &[String]) -> &mut Scene {
        let at = Place::section(Section::Folder);
        for id in tabs {
            self.row_keyed(&format!("fm:{id}"), id, &at);
        }
        self.tail(Section::Folder)
    }

    pub fn tail(&mut self, section: Section) -> &mut Scene {
        let frame = Frame::new(self.x, self.y - gap(), self.width, 0.0);
        let spec = ItemSpec::new(Kind::Tail, section, &[]);
        self.entries.push(Entry {
            key: tail_key(TailPlace::Section(section)),
            spec,
            frame,
            header: None,
        });
        self
    }

    /// The tiles of `cells`; a cell `folder:<id>=<members>` is a folder tile. It returns the grid's frame.
    pub fn tiles(&mut self, cells: &[&str], balanced: bool) -> Frame {
        let start = self.y;
        let grid = pin_grid(cells.len(), self.width, balanced);
        for (i, cell) in cells.iter().enumerate() {
            let (column, row) = (i % grid.columns, i / grid.columns);
            let frame = Frame::new(
                self.x + column as f32 * (grid.width + TILE_GAP),
                start + row as f32 * (tile_h() + TILE_GAP),
                grid.width,
                tile_h(),
            );
            let (key, spec) = match cell.strip_prefix("folder:").and_then(|f| f.split_once('=')) {
                Some((folder, members)) => {
                    let members: Vec<&str> = members.split(',').collect();
                    let kind = Kind::Tile {
                        folder_id: Some(folder.into()),
                    };
                    (
                        entry_key(EntryKind::TileFolder, folder),
                        ItemSpec::new(kind, Section::Tiles, &members),
                    )
                }
                None => (
                    tab(cell),
                    ItemSpec::new(Kind::Tile { folder_id: None }, Section::Tiles, &[cell]),
                ),
            };
            self.entries.push(Entry {
                key,
                spec,
                frame,
                header: None,
            });
        }
        let rows = cells.len().div_ceil(grid.columns).max(1);
        let h = rows as f32 * tile_h() + (rows - 1) as f32 * TILE_GAP;
        let spec = ItemSpec::new(Kind::Tail, Section::Tiles, &[]);
        let tail = Frame::new(self.x, start + h, self.width, 0.0);
        self.entries.push(Entry {
            key: tail_key(TailPlace::Section(Section::Tiles)),
            spec,
            frame: tail,
            header: None,
        });
        self.y = start + h;
        Frame::new(self.x, start, self.width, h)
    }

    pub fn frame(&self, key: &str) -> Frame {
        self.entries
            .iter()
            .find(|e| e.key == key)
            .unwrap_or_else(|| panic!("no entry {key}"))
            .frame
    }
}

/// The options of [`mount`] (`dragScene.mjs:135`).
#[derive(Clone, Debug)]
pub struct Mount {
    pub regions: Vec<(&'static str, Frame)>,
    pub root: Frame,
    pub viewport: Frame,
    pub scroll_y: f32,
    pub tiles_fixed: bool,
    pub tiles_room: f32,
    pub split_hold_ms: f64,
    pub store: SampleStore,
}

impl Default for Mount {
    fn default() -> Mount {
        Mount {
            regions: Vec::new(),
            root: Frame::new(0.0, 0.0, 200.0, 900.0),
            viewport: Frame::new(0.0, 100.0, 200.0, 700.0),
            scroll_y: 0.0,
            tiles_fixed: true,
            tiles_room: f32::INFINITY,
            split_hold_ms: 0.0,
            store: SampleStore {
                home: None,
                ..SampleStore::default()
            },
        }
    }
}

/// `mount` (`dragScene.mjs:135-155`): a controller with the scene's views registered.
pub fn mount(entries: &[Entry], m: Mount) -> Controller {
    let mut world = LayoutFrames {
        root: Some(m.root),
        viewport: Some(m.viewport),
        ..LayoutFrames::default()
    };
    for (name, frame) in &m.regions {
        world.regions.insert((*name).into(), *frame);
    }
    for e in entries {
        world.items.insert(e.key.clone(), e.frame);
        let header = e
            .header
            .or(matches!(e.spec.kind, Kind::Group { .. }).then_some(Frame {
                h: row_h(),
                ..e.frame
            }));
        if let Some(h) = header {
            world.headers.insert(e.key.clone(), h);
        }
    }
    let mut c = DragController::new(m.store, world);
    c.scroll_y = m.scroll_y;
    c.scrolls = true;
    c.tiles_fixed = m.tiles_fixed;
    c.tiles_room = m.tiles_room;
    c.split_hold_ms = m.split_hold_ms;
    for e in entries {
        let item = c.create(&e.key, e.spec.clone());
        c.items.set(item);
    }
    c
}

/// `regionsOf` (`dragWorld.mjs:26-28`): named regions from y spans.
pub fn regions_of(spans: &[(&'static str, f32, f32)]) -> Vec<(&'static str, Frame)> {
    spans
        .iter()
        .map(|(n, from, to)| (*n, Frame::new(6.0, *from, 180.0, to - from)))
        .collect()
}

/// `mixedScene` (`dragWorld.mjs:30-55`): pinned rows, a pinned group, the list with a nested group, a split and
/// rows.
pub struct Mixed {
    pub scene: Scene,
    pub regions: Vec<(&'static str, Frame)>,
}

pub fn mixed_scene(collapsed_h: bool, pinned_group_collapsed: bool) -> Mixed {
    let mut l = Scene::new(150.0);
    let pinned = Place::section(Section::PinnedRows);
    l.row("p1", &pinned).row("p2", &pinned);
    let pinned_top = l.y;
    let pg = Place::section(Section::PinnedGroups);
    l.group("PG", &["pg1"], &pg, pinned_group_collapsed, |l, m| {
        l.row("pg1", m);
    });
    l.tail(Section::PinnedGroups);
    l.skip(10.0);
    let list_top = l.y;
    l.row("a", &Place::default());
    l.group(
        "G",
        &["g1", "h1", "g2"],
        &Place::default(),
        false,
        |l, m| {
            l.row("g1", m);
            let nested = Place {
                depth: 1,
                ..m.clone()
            };
            l.group("H", &["h1"], &nested, collapsed_h, |l, n| {
                l.row("h1", n);
            });
            l.row("g2", m);
        },
    );
    l.row("b", &Place::default());
    l.split("SP", &["s1", "s2"], &Place::default());
    l.row("c", &Place::default());
    l.tail(Section::List);
    let regions = regions_of(&[
        ("pinnedGroups", pinned_top, list_top),
        ("list", list_top, l.y),
    ]);
    Mixed { scene: l, regions }
}

/// The store of [`mixed_scene`]: `H` sits in `G`, and `s1`, `s2` are the split `SP`.
pub fn mixed_store() -> SampleStore {
    let mut store = SampleStore {
        home: None,
        ..SampleStore::default()
    };
    store.groups.insert("H".into(), vec!["G".into()]);
    for (group, tabs) in [
        ("G", &["g1", "h1", "g2"][..]),
        ("H", &["h1"]),
        ("PG", &["pg1"]),
    ] {
        store
            .group_tabs
            .insert(group.into(), tabs.iter().map(|t| (*t).to_owned()).collect());
    }
    store.splits.insert("s1".into(), "SP".into());
    store.splits.insert("s2".into(), "SP".into());
    store
}

/// Mounts [`mixed_scene`] with its regions and store.
pub fn mount_mixed(m: &Mixed) -> Controller {
    mount(
        &m.scene.entries,
        Mount {
            regions: m.regions.clone(),
            store: mixed_store(),
            ..Mount::default()
        },
    )
}

/// `readDrag` (`dragScene.mjs:159-188`).
#[derive(Clone, Debug)]
pub struct Read {
    pub drop: DragDrop,
    pub gap_key: Option<String>,
    pub pitch: f32,
    pub into: Option<String>,
    pub external: usize,
    pub grid_growth: f32,
    pub marks: DragMarks,
}

pub fn read(c: &Controller) -> Read {
    let d = c.session();
    Read {
        drop: d.map_or(super::model::NO_DROP, |d| d.drop.clone()),
        gap_key: d.and_then(|d| d.gap_key.clone()),
        pitch: d.map_or(0.0, |d| d.pitch),
        into: d.and_then(|d| d.into.clone()),
        external: d.map_or(0, |d| d.external),
        grid_growth: d.map_or(0.0, |d| d.grid_growth),
        marks: c.marks.clone(),
    }
}

/// `gaps` (`dragScene.mjs:190`): every gap that is open, at where its spring goes.
pub fn gaps(c: &Controller) -> Vec<(String, f32)> {
    c.items
        .values()
        .iter()
        .filter(|i| i.gap.target() != 0.0)
        .map(|i| (i.key.clone(), i.gap.target()))
        .collect()
}

/// `centre` (`dragScene.mjs:192`).
pub fn centre(f: Frame) -> (f32, f32) {
    (f.x + f.w / 2.0, f.y + f.h / 2.0)
}

/// A point at a fraction of a frame (`at`, `dragDropMarks.test.mjs:18`).
pub fn at(f: Frame, fx: f32, fy: f32) -> (f32, f32) {
    (f.x + f.w * fx, f.y + f.h * fy)
}

/// `drag` (`dragScene.mjs:194-198`): begin on `key` at `from`, move through `to`, and read the drag.
pub fn drag(c: &mut Controller, key: &str, from: (f32, f32), to: &[(f32, f32)]) -> Read {
    c.begin(key, from.0, from.1);
    for &(x, y) in to {
        c.move_to(x, y);
    }
    read(c)
}

/// Begins on 20, 10 inside `key`'s frame and moves through `to` (`dragOver`, `dragDropMarks.test.mjs:21-29`).
pub fn drag_over(c: &mut Controller, scene: &Scene, key: &str, to: &[(f32, f32)]) -> Read {
    let f = scene.frame(key);
    drag(c, key, (f.x + 20.0, f.y + 10.0), to)
}

/// `recorder` (`dragTrace.mjs:31-71`): the read of the drag after each step of a path.
pub struct Trace {
    pub steps: Vec<(String, Read)>,
}

impl Trace {
    pub fn record(c: &mut Controller, key: &str, from: (f32, f32), path: &[(f32, f32)]) -> Trace {
        c.begin(key, from.0, from.1);
        let mut steps = vec![(format!("begin {key}"), read(c))];
        for &(x, y) in path {
            c.move_to(x, y);
            steps.push((format!("move {x},{y}"), read(c)));
        }
        Trace { steps }
    }

    pub fn at(&self, label: &str) -> &Read {
        &self
            .steps
            .iter()
            .find(|(l, _)| l == label)
            .unwrap_or_else(|| panic!("no step {label}"))
            .1
    }

    pub fn moves(&self) -> impl Iterator<Item = &(String, Read)> {
        self.steps.iter().filter(|(l, _)| l.starts_with("move"))
    }
}

/// The number of registered items of the controller, for a test that counts them.
pub fn keys(c: &Controller) -> Vec<String> {
    c.items.values().iter().map(|i| i.key.clone()).collect()
}

/// The item under `key`.
pub fn item(c: &Controller, key: &str) -> Rc<super::model::Item> {
    c.items.get(key).unwrap_or_else(|| panic!("no item {key}"))
}
