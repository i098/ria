// Ported from ardia apps/browser/src/components/sidebar/dragModel.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The model of a sidebar drag (`dragModel.ts`, and the clip and shift of `EntryMotion.tsx`): the items that rows
//! and tiles register, their live values, the
//! ghost, the look of a row while it is dragged, the springs, and the placeholder store that a later store
//! replaces (`DragStore`, `DragWorld`, `sample_*`).
//!
//! Changes from Ardia:
//! - An `Animated.Value` is a [`Value`]: a number with at most one spring on it, sampled at a clock time in
//!   milliseconds. The controller moves the clock (`DragController::advance`), so a test steps time exactly.
//! - `measureInWindow` is synchronous: [`DragWorld`] gives the frames that the views reported through
//!   `on_layout`. `foldedHeight` is a number, not a function.
//! - `EntryMotion.tsx` reads the clip of an entry and the shift of a sliding entry from React hooks. Here the clip
//!   is an argument of [`drag_item_style`] and the shift is a [`Value`] that the entry samples.
//! - The store calls of the drag (`state/sidebar/current`, `state/drag/drops`, `state/pins/actions`,
//!   `state/splits/actions`, `state/browser/actions`, `state/drag/tabDrag`, `state/telemetry/tabPresses`) are the
//!   methods of [`DragStore`]. [`SampleStore`] is the placeholder until those stores port.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ria_state::drag::{DragSource, DragSourceKind, Drop, DropSpot, SplitDropSide};
use ria_state::pins::{GroupPlacement, TabPlacement};

use super::pin_zone::TILE_GAP;
use crate::ui::motion::{spring, springs};
use crate::ui::theme::layout;

/// A frame in window points (`dragModel.ts:10`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Frame {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Frame {
        Frame { x, y, w, h }
    }
}

/// The section of an item (`dragModel.ts:11`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Section {
    Tiles,
    PinnedRows,
    PinnedGroups,
    List,
    Folder,
}

impl Section {
    /// The name of the section in a tail key and a region name.
    pub const fn name(self) -> &'static str {
        match self {
            Section::Tiles => "tiles",
            Section::PinnedRows => "pinnedRows",
            Section::PinnedGroups => "pinnedGroups",
            Section::List => "list",
            Section::Folder => "folder",
        }
    }
}

/// The kind of an item and the facts of that kind (`dragModel.ts:15-22`).
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Row,
    Split,
    Tail,
    Tile {
        folder_id: Option<String>,
    },
    Group {
        group_id: String,
        collapsed: bool,
        folded_height: f32,
    },
    Live {
        live_folder_id: String,
        collapsed: bool,
        folded_height: f32,
    },
}

/// What a row or a tile tells the drag about itself (`ItemSpec`, `dragModel.ts:17-22`).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSpec {
    pub tab_ids: Vec<String>,
    pub section: Section,
    pub parent_group: Option<String>,
    pub kind: Kind,
}

impl ItemSpec {
    pub fn new(kind: Kind, section: Section, tab_ids: &[&str]) -> ItemSpec {
        ItemSpec {
            tab_ids: tab_ids.iter().map(|id| (*id).to_owned()).collect(),
            section,
            parent_group: None,
            kind,
        }
    }

    pub fn in_group(mut self, group: &str) -> ItemSpec {
        self.parent_group = Some(group.to_owned());
        self
    }
}

/// A spring of the drag: React Native's physics and its rest thresholds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
    pub rest_displacement: f32,
    pub rest_speed: f32,
}

/// `SLIDE` (`components/tabstrip/tokens.ts`): `spring(springs.snappy)`, k = 986.96, c = 56.55, with React Native's
/// default rest thresholds of 0.001.
pub fn slide() -> SpringConfig {
    let p = spring(springs::SNAPPY);
    SpringConfig {
        stiffness: p.stiffness,
        damping: p.damping,
        mass: p.mass,
        rest_displacement: 0.001,
        rest_speed: 0.001,
    }
}

/// `ROOM_SPRING` (`dragModel.ts:75`; A-141): `SLIDE` that comes to rest at 0.002 of its travel.
pub fn room_spring() -> SpringConfig {
    SpringConfig {
        rest_displacement: 0.002,
        rest_speed: 0.02,
        ..slide()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Motion {
    from: f32,
    to: f32,
    start: f64,
    spring: SpringConfig,
}

impl Motion {
    /// The place and the speed of the spring `ms` after it started, from rest. A spring with a damping ratio of 1
    /// or more is solved as critically damped.
    fn at(&self, ms: f64) -> (f32, f32) {
        let t = (ms.max(0.0) / 1000.0) as f32;
        let SpringConfig {
            stiffness: k,
            damping: c,
            mass: m,
            ..
        } = self.spring;
        let w0 = (k / m).sqrt();
        let zeta = c / (2.0 * (k * m).sqrt());
        let d0 = self.from - self.to;
        if zeta < 1.0 {
            let wd = w0 * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * w0 * t).exp();
            let b = zeta * w0 * d0 / wd;
            let (sin, cos) = (wd * t).sin_cos();
            let x = decay * (d0 * cos + b * sin);
            let v = decay * ((b * wd - zeta * w0 * d0) * cos - (d0 * wd + zeta * w0 * b) * sin);
            (self.to + x, v)
        } else {
            let decay = (-w0 * t).exp();
            (
                self.to + decay * (d0 + w0 * d0 * t),
                -decay * w0 * w0 * d0 * t,
            )
        }
    }

    fn rests(&self, ms: f64) -> bool {
        let (x, v) = self.at(ms);
        (x - self.to).abs() <= self.spring.rest_displacement && v.abs() <= self.spring.rest_speed
    }
}

/// An animated number (`Animated.Value`): a resting value, or a spring that moves it to a target.
#[derive(Debug, Default)]
pub struct Value {
    base: Cell<f32>,
    motion: Cell<Option<Motion>>,
}

impl Value {
    pub fn new(v: f32) -> Value {
        Value {
            base: Cell::new(v),
            motion: Cell::new(None),
        }
    }

    /// The value at clock time `now`.
    pub fn get(&self, now: f64) -> f32 {
        match self.motion.get() {
            Some(m) if m.rests(now - m.start) => m.to,
            Some(m) => m.at(now - m.start).0,
            None => self.base.get(),
        }
    }

    /// `setValue`: stops the spring and holds `v`.
    pub fn set(&self, v: f32) {
        self.motion.set(None);
        self.base.set(v);
    }

    /// `stopAnimation`: holds the value where the spring is at `now`, and returns it.
    pub fn stop(&self, now: f64) -> f32 {
        let v = self.get(now);
        self.set(v);
        v
    }

    /// `Animated.spring(value, { toValue, ...config }).start()`.
    pub fn spring_to(&self, now: f64, to: f32, spring: SpringConfig) {
        let from = self.stop(now);
        self.motion.set(Some(Motion {
            from,
            to,
            start: now,
            spring,
        }));
    }

    /// Whether a spring is on the value at `now`.
    pub fn moving(&self, now: f64) -> bool {
        self.motion.get().is_some_and(|m| !m.rests(now - m.start))
    }

    /// Where the value comes to rest: the end of its spring, or the value it holds.
    pub fn target(&self) -> f32 {
        self.motion.get().map_or(self.base.get(), |m| m.to)
    }

    /// Ends a spring that came to rest by `now`, and says whether it did (`start(({ finished }) => ...)`).
    pub fn settle(&self, now: f64) -> bool {
        match self.motion.get() {
            Some(m) if m.rests(now - m.start) => {
                self.set(m.to);
                true
            }
            _ => false,
        }
    }
}

/// `spring(value, toValue)` (`dragModel.ts:74`): a slide on `SLIDE`.
pub fn slide_to(value: &Value, now: f64, to: f32) {
    value.spring_to(now, to, slide());
}

/// A registered row or tile with its live values (`Item`, `dragModel.ts:24-32`).
#[derive(Debug)]
pub struct Item {
    pub key: String,
    pub spec: RefCell<ItemSpec>,
    pub gap: Value,
    pub size: Value,
    pub frame: Cell<Option<Frame>>,
    pub header_frame: Cell<Option<Frame>>,
}

impl Item {
    pub fn new(key: &str, spec: ItemSpec, gap: f32) -> Item {
        Item {
            key: key.to_owned(),
            spec: RefCell::new(spec),
            gap: Value::new(gap),
            size: Value::new(0.0),
            frame: Cell::new(None),
            header_frame: Cell::new(None),
        }
    }

    pub fn kind(&self) -> Kind {
        self.spec.borrow().kind.clone()
    }

    pub fn section(&self) -> Section {
        self.spec.borrow().section
    }

    pub fn parent_group(&self) -> Option<String> {
        self.spec.borrow().parent_group.clone()
    }

    pub fn tab_ids(&self) -> Vec<String> {
        self.spec.borrow().tab_ids.clone()
    }

    pub fn is_tail(&self) -> bool {
        self.spec.borrow().kind == Kind::Tail
    }

    pub fn is_tile(&self) -> bool {
        matches!(self.spec.borrow().kind, Kind::Tile { .. })
    }

    pub fn is_row(&self) -> bool {
        self.spec.borrow().kind == Kind::Row
    }

    pub fn is_split(&self) -> bool {
        self.spec.borrow().kind == Kind::Split
    }

    /// The group id of a group item.
    pub fn group_id(&self) -> Option<String> {
        match &self.spec.borrow().kind {
            Kind::Group { group_id, .. } => Some(group_id.clone()),
            _ => None,
        }
    }

    /// Whether a group or live folder item is collapsed.
    pub fn collapsed(&self) -> bool {
        matches!(
            self.spec.borrow().kind,
            Kind::Group {
                collapsed: true,
                ..
            } | Kind::Live {
                collapsed: true,
                ..
            }
        )
    }

    /// `foldedHeight()` of a group or live folder.
    pub fn folded_height(&self) -> f32 {
        match self.spec.borrow().kind {
            Kind::Group { folded_height, .. } | Kind::Live { folded_height, .. } => folded_height,
            _ => 0.0,
        }
    }
}

/// `Drop` (`dragModel.ts:34`): a store drop, and the order of the pinned area or the list after it.
#[derive(Clone, Debug, PartialEq)]
pub struct DragDrop {
    pub drop: Drop,
    pub sequence: Option<Vec<String>>,
}

/// `NO_DROP` (`state/drag/drops.ts`).
pub const NO_DROP: DragDrop = DragDrop {
    drop: Drop::None,
    sequence: None,
};

impl DragDrop {
    pub fn is_none(&self) -> bool {
        self.drop == Drop::None
    }

    /// The placement of a tabs drop.
    pub fn tabs(&self) -> Option<&TabPlacement> {
        match &self.drop {
            Drop::Tabs { placement } => Some(placement),
            _ => None,
        }
    }
}

/// `blockKind` (`dragModel.ts:36`).
pub fn block_kind(i: &Item) -> bool {
    matches!(
        i.kind(),
        Kind::Row | Kind::Group { .. } | Kind::Live { .. } | Kind::Split
    )
}

/// `pinnedBlock` (`dragModel.ts:37`): a block at the top of the pinned area.
pub fn pinned_block(i: &Item) -> bool {
    matches!(i.section(), Section::PinnedRows | Section::PinnedGroups)
        && i.parent_group().is_none()
        && block_kind(i)
}

/// `boxed` (`dragModel.ts:38`): a group or a live folder.
pub fn boxed(i: &Item) -> bool {
    matches!(i.kind(), Kind::Group { .. } | Kind::Live { .. })
}

/// `folderOf` (`dragModel.ts:40`): the folder of a folder tile.
pub fn folder_of(i: &Item) -> Option<String> {
    match &i.spec.borrow().kind {
        Kind::Tile { folder_id } => folder_id.clone(),
        _ => None,
    }
}

/// `tabCell` (`dragModel.ts:41`): a row or a tile of one tab.
pub fn tab_cell(i: &Item) -> bool {
    (i.is_row() || i.is_tile()) && folder_of(i).is_none()
}

/// `apart` (`dragModel.ts:42`): one item is in the folder panel and the other is not.
pub fn apart(a: &Item, b: &Item) -> bool {
    let (sa, sb) = (a.section(), b.section());
    sa != sb && (sa == Section::Folder || sb == Section::Folder)
}

/// The place of a tail (`dragModel.ts:43`).
#[derive(Clone, Copy, Debug)]
pub enum TailPlace<'a> {
    Section(Section),
    Group(&'a str),
}

/// `tailKey` (`dragModel.ts:43`).
pub fn tail_key(place: TailPlace<'_>) -> String {
    match place {
        TailPlace::Section(s) => format!("tail:{}", s.name()),
        TailPlace::Group(g) => format!("tail:group:{g}"),
    }
}

/// `entryKey` (`state/sidebar/entryKey.ts`).
pub fn entry_key(kind: EntryKind, id: &str) -> String {
    let prefix = match kind {
        EntryKind::Tab => "t:",
        EntryKind::Group => "g:",
        EntryKind::Split => "s:",
        EntryKind::Live => "lf:",
        EntryKind::TileFolder => "tf:",
    };
    format!("{prefix}{id}")
}

/// The kinds of a sidebar entry key (`state/sidebar/entryKey.ts:1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Tab,
    Group,
    Split,
    Live,
    TileFolder,
}

/// `FOLDER_CELL` (`state/pins/tileFolders.ts:8`).
pub const FOLDER_CELL: &str = "folder:";

/// `cellKey` (`dragModel.ts:44-47`): the entry key of a pinned cell.
pub fn cell_key(cell: &str) -> String {
    match cell.strip_prefix(FOLDER_CELL) {
        Some(folder) => entry_key(EntryKind::TileFolder, folder),
        None => entry_key(EntryKind::Tab, cell),
    }
}

/// The dragged picture (`Ghost`, `dragModel.ts:49`). `position` is relative to the root of the sidebar.
#[derive(Clone, Debug)]
pub struct Ghost {
    pub item: Rc<Item>,
    pub count: usize,
    pub width: f32,
    pub height: f32,
    pub grab: (f32, f32),
    pub position: Rc<(Value, Value)>,
    pub landing: bool,
}

impl Ghost {
    /// The place of the ghost at `now`.
    pub fn at(&self, now: f64) -> (f32, f32) {
        (self.position.0.get(now), self.position.1.get(now))
    }
}

/// `restingTail` (`dragModel.ts:51`): a tail sits one row gap up.
pub fn resting_tail() -> f32 {
    -layout::row_gap()
}

/// The facts of an entry's look in a drag (`ItemLook`, `dragModel.ts:53`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemLook {
    pub source: bool,
    pub landing: bool,
    pub clipped: bool,
    pub in_fold: bool,
    pub row_gap: f32,
}

/// The style of an entry in a drag (`dragItemStyle`, `dragModel.ts:55-68`), as numbers at one clock time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragStyle {
    pub margin_top: Option<f32>,
    pub height: Option<f32>,
    pub margin_bottom: Option<f32>,
    pub padding_top: Option<f32>,
    pub opacity: Option<f32>,
    pub clip: bool,
}

/// `dragItemStyle` (`dragModel.ts:55-68`): the source shuts to a closed slot, a landing row hides under its
/// ghost, and a clipped entry pads by the row gap. A tail offset is `gap - rowGap`.
pub fn drag_item_style(item: &Item, look: ItemLook, now: f64) -> DragStyle {
    let ItemLook {
        source,
        landing,
        clipped,
        in_fold,
        row_gap,
    } = look;
    let horizontal = item.is_tile();
    let gap = item.gap.get(now);
    let tail_offset = gap - row_gap;
    let mut style = DragStyle::default();
    if !horizontal {
        style.margin_top = Some(if item.is_tail() { tail_offset } else { gap });
    }
    if source {
        style.opacity = Some(0.0);
        if !horizontal {
            style.height = Some(item.size.get(now));
            style.margin_bottom = Some(if in_fold { 0.0 } else { -row_gap });
            style.clip = true;
        }
    } else if landing {
        style.opacity = Some(0.0);
    }
    if clipped && !source && !landing {
        style.margin_top = Some(if horizontal { -row_gap } else { tail_offset });
        style.padding_top = Some(row_gap);
        style.clip = true;
    }
    style
}

/// `pinSlotPitch` (`dragModel.ts:69`).
pub fn pin_slot_pitch() -> f32 {
    layout::pinned_height() + TILE_GAP
}

/// The band at the viewport's edge that scrolls the list (`EDGE`, `dragModel.ts:70`; A-143).
pub const EDGE: f32 = 28.0;
/// How long a tile is held before it takes a folder (`dragModel.ts:71`).
pub const FOLDER_HOLD_MS: f64 = 400.0;
/// How long a split half is held at rest before it arms (`dragModel.ts:72`).
pub const SPLIT_HOLD_MS: f64 = 250.0;
/// How far the pointer may drift and stay at rest over a split half (`dragModel.ts:73`).
pub const SPLIT_REST_SLOP: f32 = 4.0;
/// The interval of the auto-scroll (`dragController.ts:381`).
pub const SCROLL_TICK_MS: f64 = 16.0;

/// `inside` (`dragModel.ts:77`).
pub fn inside(f: Frame, x: f32, y: f32, slop: f32) -> bool {
    x >= f.x - slop && x <= f.x + f.w + slop && y >= f.y - slop && y <= f.y + f.h + slop
}

/// Where in a tile cell the pointer is (`Pointed`, `dragModel.ts:83`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Gap,
    Centre,
    Before,
    After,
}

/// The cell under the pointer (`Pointed`, `dragModel.ts:83`).
#[derive(Clone, Debug)]
pub struct Pointed {
    pub cell: Option<Rc<Item>>,
    pub index: usize,
    pub gap: usize,
    pub part: Part,
}

/// The settings that the drag reads (`currentSettings()` and `splitViewAvailable`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragSettings {
    pub top_app_folders: bool,
    pub balanced_top_apps: bool,
    pub split_view: bool,
}

/// Where a tab drag started: its window and its profile (`DragHome`, `state/sidebar/current.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct DragHome {
    pub window_id: String,
    pub profile_id: String,
}

/// How a drag got to another profile (`DragProfileHold`, `state/telemetry/tabPresses.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HopBy {
    Icon,
    Edge,
}

/// A telemetry note of the drag (`state/telemetry/tabPresses.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragNote {
    Began,
    ProfileSwitch(Option<HopBy>),
    WithoutDrop,
    Drop(&'static str),
}

/// What a drop does to the store (`dragController.ts:268-285`).
#[derive(Clone, Debug, PartialEq)]
pub enum Applied {
    /// `dropTabs(dragged, drop)` and `arrangeLive(drop.sequence)`.
    Tabs {
        tab_ids: Vec<String>,
        drop: DragDrop,
    },
    /// `dropTabOnRow(tabId, targetId, side)`.
    Split {
        tab_id: String,
        target_id: String,
        side: SplitDropSide,
    },
    /// `dropTabsInProfile(tabs, profile, drop, from, toIcon)`.
    InProfile {
        tab_ids: Vec<String>,
        profile: String,
        drop: DragDrop,
        from: String,
        icon: bool,
    },
}

/// What a split drop made (`dropTabOnRow`'s result).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAdopted {
    Row,
    List,
    Kept,
}

/// The store side of a drag. A later port of the stores named in the module header gives each call.
pub trait DragStore {
    /// `movingTabsFrom(lead)`: the tabs that move with a pressed tab (its selection).
    fn tabs_moving(&self, lead: &str) -> Vec<String>;
    /// `resolveDropNow(source, spot)`: the drop that a spot makes, or none when it changes nothing.
    fn resolve_drop(&self, source: &DragSource, spot: Option<&DropSpot>) -> Drop;
    /// Applies a drop. A split drop returns what it made; the others return `Kept` when they did something.
    fn apply_drop(&mut self, drop: Applied) -> Option<SplitAdopted>;
    /// `switchProfile(windowId, profileId, true)`.
    fn switch_profile(&mut self, window: &str, profile: &str);
    /// `profileBeside(profileId, step)`.
    fn profile_beside(&self, profile: &str, step: i32) -> Option<String>;
    /// `currentSettings()` and `splitViewAvailable`.
    fn settings(&self) -> DragSettings;
    /// `dragHomeOf(tabIds)`.
    fn drag_home(&self, tab_ids: &[String]) -> Option<DragHome>;
    /// `descendantGroupIds(groupId)`.
    fn descendant_groups(&self, group: &str) -> Vec<String>;
    /// `splitsOnRowNow(lead, rowTab)`: whether the lead tab may split the row.
    fn splits_on_row(&self, lead: &str, row_tab: &str) -> bool;
    /// `splitIdOfNow(tabId)`.
    fn split_id_of(&self, tab: &str) -> Option<String>;
    /// `folderPanel()`: whether the folder panel is open.
    fn folder_panel_open(&self) -> bool;
    /// `closeFolderPanel()`.
    fn close_folder_panel(&mut self);
    /// `tabDragOutside()`: the window tab drag is outside the window.
    fn tab_drag_outside(&self) -> bool;
    /// `beginTabDrag(single, tabs)`: the sequence number of the window tab drag.
    fn begin_tab_drag(&mut self, single: Option<&str>, tabs: &[String]) -> u64;
    /// `updateTabDrag(x, y)`.
    fn update_tab_drag(&mut self, x: f32, y: f32);
    /// `endTabDrag()`: whether the window took the drop as a split of the page.
    fn end_tab_drag(&mut self) -> bool;
    /// `cancelTabDrag()`.
    fn cancel_tab_drag(&mut self);
    /// `endHeldTabPress(tabs, null)`.
    fn end_held_tab_press(&mut self, tabs: &[String]);
    /// `suppressHover(on)`.
    fn suppress_hover(&mut self, on: bool);
    /// `captureEscape("sidebarDrag", on)`.
    fn capture_escape(&mut self, on: bool);
    /// `hapticTick()`.
    fn haptic_tick(&mut self);
    /// The telemetry of `state/telemetry/tabPresses.ts`.
    fn note(&mut self, note: DragNote);
}

/// The window side of a drag: the frames of the views and the profile icons.
pub trait DragWorld {
    /// The items that the rows and tiles of a section register.
    fn source_items(&self, section: Section) -> Vec<(String, ItemSpec)>;
    /// The frames of the profile icons (`ProfileTargets.measured`).
    fn profile_targets(&self) -> Vec<(String, Frame)>;
    /// The tab count of a drag from another window (`SidebarDropArea.tsx`).
    fn external_count(&self) -> usize;
    /// The frame of an item's view and of its header.
    fn item_frames(&self, key: &str) -> (Option<Frame>, Option<Frame>);
    /// The frame of a named region: `tiles`, `pinnedGroups`, `list`, `folder`.
    fn region(&self, name: &str) -> Option<Frame>;
    /// The frame of the root of the sidebar.
    fn root(&self) -> Option<Frame>;
    /// The frame of the scroll view.
    fn viewport(&self) -> Option<Frame>;
}

/// The frames that views report through `on_layout`, by key. A Rune sidebar is a [`DragWorld`] through them.
#[derive(Clone, Debug, Default)]
pub struct LayoutFrames {
    pub items: BTreeMap<String, Frame>,
    pub headers: BTreeMap<String, Frame>,
    pub regions: BTreeMap<String, Frame>,
    pub profiles: Vec<(String, Frame)>,
    pub root: Option<Frame>,
    pub viewport: Option<Frame>,
    pub specs: Vec<(String, ItemSpec)>,
    pub external: usize,
}

impl DragWorld for LayoutFrames {
    fn source_items(&self, section: Section) -> Vec<(String, ItemSpec)> {
        self.specs
            .iter()
            .filter(|(_, s)| s.section == section)
            .cloned()
            .collect()
    }

    fn profile_targets(&self) -> Vec<(String, Frame)> {
        self.profiles.clone()
    }

    fn external_count(&self) -> usize {
        self.external
    }

    fn item_frames(&self, key: &str) -> (Option<Frame>, Option<Frame>) {
        (self.items.get(key).copied(), self.headers.get(key).copied())
    }

    fn region(&self, name: &str) -> Option<Frame> {
        self.regions.get(name).copied()
    }

    fn root(&self) -> Option<Frame> {
        self.root
    }

    fn viewport(&self) -> Option<Frame> {
        self.viewport
    }
}

/// `sample_section(kind)`: the placeholder entries of the sidebar until `state/sidebar/entries` ports. One pinned
/// row, one list row, a group of three, a live folder, a split row, a folder panel row and six tiles.
pub fn sample_section(section: Section) -> Vec<(String, ItemSpec)> {
    let tab = |id: &str| entry_key(EntryKind::Tab, id);
    let folded = layout::row_height();
    match section {
        Section::Tiles => (1..=6)
            .map(|n| {
                let id = format!("tile{n}");
                (
                    tab(&id),
                    ItemSpec::new(Kind::Tile { folder_id: None }, Section::Tiles, &[&id]),
                )
            })
            .collect(),
        Section::PinnedRows => vec![(
            tab("p1"),
            ItemSpec::new(Kind::Row, Section::PinnedRows, &["p1"]),
        )],
        Section::PinnedGroups => vec![(
            entry_key(EntryKind::Live, "docs"),
            ItemSpec::new(
                Kind::Live {
                    live_folder_id: "docs".into(),
                    collapsed: true,
                    folded_height: folded,
                },
                Section::PinnedGroups,
                &[],
            ),
        )],
        Section::List => vec![
            (tab("a"), ItemSpec::new(Kind::Row, Section::List, &["a"])),
            (
                entry_key(EntryKind::Group, "G"),
                ItemSpec::new(
                    Kind::Group {
                        group_id: "G".into(),
                        collapsed: false,
                        folded_height: folded,
                    },
                    Section::List,
                    &["g1", "g2", "g3"],
                ),
            ),
            (
                tab("g1"),
                ItemSpec::new(Kind::Row, Section::List, &["g1"]).in_group("G"),
            ),
            (
                tab("g2"),
                ItemSpec::new(Kind::Row, Section::List, &["g2"]).in_group("G"),
            ),
            (
                tab("g3"),
                ItemSpec::new(Kind::Row, Section::List, &["g3"]).in_group("G"),
            ),
            (
                tail_key(TailPlace::Group("G")),
                ItemSpec::new(Kind::Tail, Section::List, &[]).in_group("G"),
            ),
            (
                entry_key(EntryKind::Split, "S"),
                ItemSpec::new(Kind::Split, Section::List, &["s1", "s2"]),
            ),
            (
                tail_key(TailPlace::Section(Section::List)),
                ItemSpec::new(Kind::Tail, Section::List, &[]),
            ),
        ],
        Section::Folder => vec![(
            tab("f1"),
            ItemSpec::new(Kind::Row, Section::Folder, &["f1"]),
        )],
    }
}

/// `sample_settings()`: top app folders, balanced top apps and split view on.
pub fn sample_settings() -> DragSettings {
    DragSettings {
        top_app_folders: true,
        balanced_top_apps: true,
        split_view: true,
    }
}

/// The sections in the order that the sidebar draws them.
pub const SECTIONS: [Section; 5] = [
    Section::Tiles,
    Section::PinnedRows,
    Section::PinnedGroups,
    Section::List,
    Section::Folder,
];

/// `sample_frames(width, height)`: the frames of [`sample_section`] laid out in a sidebar of `width` by `height`,
/// for layout tests without a window. Item frames are keyed by entry key, regions by `region:<name>` and headers
/// by `header:<key>`.
pub fn sample_frames(width: f32, height: f32) -> BTreeMap<String, Frame> {
    let (row, gap) = (layout::row_height(), layout::row_gap());
    let pitch = row + gap;
    let tile = layout::pinned_height();
    let (x, w) = (6.0, width - 12.0);
    let mut frames = BTreeMap::new();
    frames.insert(
        "region:root".to_owned(),
        Frame::new(0.0, 0.0, width, height),
    );
    let balanced = sample_settings().balanced_top_apps;
    let grid = super::pin_zone::pin_grid(6, w, balanced);
    let tiles_h = super::pin_zone::pin_grid_height(6, w, tile, balanced);
    frames.insert(
        "region:tiles".to_owned(),
        Frame::new(x, layout::PINNED_TOP, w, tiles_h),
    );
    for n in 0..6 {
        let (c, r) = (n % grid.columns, n / grid.columns);
        let f = Frame::new(
            x + c as f32 * (grid.width + TILE_GAP),
            layout::PINNED_TOP + r as f32 * (tile + TILE_GAP),
            grid.width,
            tile,
        );
        frames.insert(entry_key(EntryKind::Tab, &format!("tile{}", n + 1)), f);
    }
    let mut y = layout::PINNED_TOP + tiles_h + 12.0;
    let pinned_top = y;
    let place =
        |frames: &mut BTreeMap<String, Frame>, key: String, indent: f32, h: f32, y: &mut f32| {
            frames.insert(key, Frame::new(x + indent, *y, w - indent, h));
            *y += h + gap;
        };
    place(
        &mut frames,
        entry_key(EntryKind::Tab, "p1"),
        0.0,
        row,
        &mut y,
    );
    let live = entry_key(EntryKind::Live, "docs");
    frames.insert(format!("header:{live}"), Frame::new(x, y, w, row));
    place(&mut frames, live, 0.0, row, &mut y);
    frames.insert(
        "region:pinnedGroups".to_owned(),
        Frame::new(x, pinned_top, w, y - pinned_top),
    );
    y += 8.0;
    let list_top = y;
    place(
        &mut frames,
        entry_key(EntryKind::Tab, "a"),
        0.0,
        row,
        &mut y,
    );
    let group = entry_key(EntryKind::Group, "G");
    let group_top = y;
    frames.insert(format!("header:{group}"), Frame::new(x, y, w, row));
    y += pitch;
    for id in ["g1", "g2", "g3"] {
        place(
            &mut frames,
            entry_key(EntryKind::Tab, id),
            16.0,
            row,
            &mut y,
        );
    }
    frames.insert(
        tail_key(TailPlace::Group("G")),
        Frame::new(x + 16.0, y - gap, w - 16.0, 0.0),
    );
    frames.insert(group, Frame::new(x, group_top, w, y - group_top - gap));
    place(
        &mut frames,
        entry_key(EntryKind::Split, "S"),
        0.0,
        row,
        &mut y,
    );
    frames.insert(
        tail_key(TailPlace::Section(Section::List)),
        Frame::new(x, y - gap, w, 0.0),
    );
    frames.insert(
        "region:list".to_owned(),
        Frame::new(x, list_top, w, height - list_top),
    );
    frames.insert(
        entry_key(EntryKind::Tab, "f1"),
        Frame::new(width + 8.0, 120.0, 200.0, row),
    );
    frames.insert(
        "region:folder".to_owned(),
        Frame::new(width + 4.0, 100.0, 208.0, 120.0),
    );
    frames
}

/// The placeholder store until the stores in the module header port. It resolves a spot to the drop that Ardia's
/// resolver makes for an unchanged store (`state/drag/drops.ts`), and records what the drag did.
#[derive(Clone, Debug)]
pub struct SampleStore {
    pub settings: DragSettings,
    /// The tabs that a press on each tab moves (its selection).
    pub selections: BTreeMap<String, Vec<String>>,
    pub profiles: Vec<String>,
    pub home: Option<DragHome>,
    /// The ancestors of each group, innermost first.
    pub groups: BTreeMap<String, Vec<String>>,
    /// The tabs of each group that the store knows.
    pub group_tabs: BTreeMap<String, Vec<String>>,
    pub splits: BTreeMap<String, String>,
    /// The tabs in the tile lane: a split never pairs one with a tab outside it (`splitsOnRow`).
    pub tile_tabs: BTreeSet<String>,
    pub panel_open: bool,
    pub outside: bool,
    /// The frame of the window in its root points: a pointer outside it is outside (`windowUnder`).
    pub window: Frame,
    pub split_drop: bool,
    pub applied: Vec<Applied>,
    pub switched: Vec<(String, String)>,
    pub hover_shows: bool,
    pub escape: Vec<bool>,
    pub ticks: usize,
    pub notes: Vec<DragNote>,
    pub tab_drags: u64,
    pub ended_presses: usize,
}

impl Default for SampleStore {
    fn default() -> SampleStore {
        SampleStore {
            settings: sample_settings(),
            selections: BTreeMap::new(),
            profiles: vec!["work".into(), "home".into()],
            home: Some(DragHome {
                window_id: "w1".into(),
                profile_id: "work".into(),
            }),
            groups: BTreeMap::new(),
            group_tabs: BTreeMap::new(),
            splits: BTreeMap::new(),
            tile_tabs: BTreeSet::new(),
            panel_open: false,
            outside: false,
            window: Frame::new(0.0, 0.0, 1440.0, 900.0),
            split_drop: false,
            applied: Vec::new(),
            switched: Vec::new(),
            hover_shows: true,
            escape: Vec::new(),
            ticks: 0,
            notes: Vec::new(),
            tab_drags: 0,
            ended_presses: 0,
        }
    }
}

impl SampleStore {
    /// A move of the dragged group, or no drop when `canMoveGroup` (`state/pins/tabGrouping.ts:115-122`)
    /// refuses it: the anchor is one of its own tabs, or the move empties an ancestor that it leaves.
    fn group_drop(
        &self,
        source: &DragSource,
        pinned: bool,
        parent: Option<&String>,
        before: &Option<String>,
    ) -> Drop {
        let group_id = source.group_id.clone().unwrap_or_default();
        let moving = self.group_tabs.get(&group_id);
        let has = |id: &String| moving.is_some_and(|tabs| tabs.contains(id));
        let staying: BTreeSet<&String> = parent
            .into_iter()
            .chain(
                parent
                    .and_then(|p| self.groups.get(p))
                    .into_iter()
                    .flatten(),
            )
            .collect();
        let keeps = |a: &String| {
            staying.contains(a)
                || self
                    .group_tabs
                    .get(a)
                    .is_none_or(|tabs| tabs.iter().any(|id| !has(id)))
        };
        let mut ancestors = self.groups.get(&group_id).into_iter().flatten();
        if before.as_ref().is_some_and(has) || !ancestors.all(keeps) {
            return Drop::None;
        }
        Drop::Group {
            group_id,
            placement: GroupPlacement {
                pinned,
                before_id: before.clone(),
                parent_id: parent.cloned(),
            },
        }
    }
}

impl DragStore for SampleStore {
    fn tabs_moving(&self, lead: &str) -> Vec<String> {
        self.selections
            .get(lead)
            .cloned()
            .unwrap_or_else(|| vec![lead.to_owned()])
    }

    fn resolve_drop(&self, source: &DragSource, spot: Option<&DropSpot>) -> Drop {
        let Some(spot) = spot else { return Drop::None };
        let tab = source.kind == DragSourceKind::Tab;
        let place = |pinned: bool,
                     row: Option<bool>,
                     before: &Option<String>,
                     group: Option<String>| TabPlacement {
            pinned,
            row,
            before_id: before.clone(),
            group_id: group,
            ..TabPlacement::default()
        };
        match spot {
            DropSpot::Tiles { before_id } | DropSpot::Pins { before_id } if tab => Drop::Tabs {
                placement: place(true, Some(false), before_id, None),
            },
            DropSpot::PinnedRows { before_id } if tab => Drop::Tabs {
                placement: place(true, Some(true), before_id, None),
            },
            DropSpot::List { before_id } if tab => Drop::Tabs {
                placement: place(false, None, before_id, None),
            },
            DropSpot::Group {
                group_id,
                before_id,
            } if tab => Drop::Tabs {
                placement: place(false, None, before_id, Some(group_id.clone())),
            },
            DropSpot::Split { target_id, side } if tab => Drop::Split {
                target_id: target_id.clone(),
                side: *side,
            },
            DropSpot::Folder { onto_id, before_id } if tab => Drop::Folder {
                onto_id: onto_id.clone(),
                before_id: before_id.clone(),
            },
            DropSpot::PinnedRows { .. } if source.kind == DragSourceKind::Live => Drop::Live,
            DropSpot::PinnedRows { before_id } | DropSpot::List { before_id }
                if source.kind == DragSourceKind::Group =>
            {
                self.group_drop(
                    source,
                    matches!(spot, DropSpot::PinnedRows { .. }),
                    None,
                    before_id,
                )
            }
            DropSpot::Group {
                group_id,
                before_id,
            } if source.kind == DragSourceKind::Group => {
                self.group_drop(source, false, Some(group_id), before_id)
            }
            DropSpot::PinnedRows { before_id } | DropSpot::List { before_id }
                if source.kind == DragSourceKind::Split =>
            {
                Drop::Tabs {
                    placement: place(
                        matches!(spot, DropSpot::PinnedRows { .. }),
                        Some(true),
                        before_id,
                        None,
                    ),
                }
            }
            DropSpot::Group {
                group_id,
                before_id,
            } if source.kind == DragSourceKind::Split => Drop::Tabs {
                placement: place(false, Some(true), before_id, Some(group_id.clone())),
            },
            _ => Drop::None,
        }
    }

    fn apply_drop(&mut self, drop: Applied) -> Option<SplitAdopted> {
        let made = match &drop {
            Applied::Split { .. } => Some(SplitAdopted::List),
            _ => Some(SplitAdopted::Kept),
        };
        self.applied.push(drop);
        made
    }

    fn switch_profile(&mut self, window: &str, profile: &str) {
        self.switched.push((window.to_owned(), profile.to_owned()));
    }

    fn profile_beside(&self, profile: &str, step: i32) -> Option<String> {
        let at = self.profiles.iter().position(|p| p == profile)? as i32 + step;
        usize::try_from(at)
            .ok()
            .and_then(|i| self.profiles.get(i))
            .cloned()
    }

    fn settings(&self) -> DragSettings {
        self.settings
    }

    fn drag_home(&self, _tab_ids: &[String]) -> Option<DragHome> {
        self.home.clone()
    }

    fn descendant_groups(&self, group: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut todo = vec![group.to_owned()];
        while let Some(g) = todo.pop() {
            for (child, parents) in &self.groups {
                if parents.contains(&g) && !out.contains(child) {
                    out.push(child.clone());
                    todo.push(child.clone());
                }
            }
        }
        out
    }

    fn splits_on_row(&self, lead: &str, row_tab: &str) -> bool {
        lead != row_tab && self.tile_tabs.contains(lead) == self.tile_tabs.contains(row_tab)
    }

    fn split_id_of(&self, tab: &str) -> Option<String> {
        self.splits.get(tab).cloned()
    }

    fn folder_panel_open(&self) -> bool {
        self.panel_open
    }

    fn close_folder_panel(&mut self) {
        self.panel_open = false;
    }

    fn tab_drag_outside(&self) -> bool {
        self.outside
    }

    fn begin_tab_drag(&mut self, _single: Option<&str>, _tabs: &[String]) -> u64 {
        self.tab_drags += 1;
        self.tab_drags
    }

    fn update_tab_drag(&mut self, x: f32, y: f32) {
        self.outside = !inside(self.window, x, y, 0.0);
    }

    fn end_tab_drag(&mut self) -> bool {
        self.split_drop
    }

    fn cancel_tab_drag(&mut self) {}

    fn end_held_tab_press(&mut self, _tabs: &[String]) {
        self.ended_presses += 1;
    }

    fn suppress_hover(&mut self, on: bool) {
        self.hover_shows = !on;
    }

    fn capture_escape(&mut self, on: bool) {
        self.escape.push(on);
    }

    fn haptic_tick(&mut self) {
        self.ticks += 1;
    }

    fn note(&mut self, note: DragNote) {
        self.notes.push(note);
    }
}

/// `sources` of the marks: a sorted set of keys.
pub type Keys = BTreeSet<String>;
