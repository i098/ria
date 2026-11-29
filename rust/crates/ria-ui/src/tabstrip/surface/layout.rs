// Ported from ardia apps/browser/src/components/tabstrip/stripGroups.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The fit and the layout of the top strip (`stripGroups.ts`): the chip widths, the overflow of tabs that do not
//! fit, the slots of the drag geometry and the span of each tab.
//!
//! Changes from Ardia:
//! - The measures are maps, not callbacks, and [`StripLayout`] computes the width and the span of every tab at
//!   once, in place of the closures `tabWidth`, `memberWidth` and `spanOf`.
//! - An index that Ardia gives as `-1` is `None`.
//! - `keyedWidths` has no port: the measures are already keyed maps.

use std::collections::{BTreeSet, HashMap};

use ria_state::shared::window_chrome::caption_room;

use super::model::Dock;
use super::state::{MemberKind, StripDock, StripEntry, StripGroupEntry, StripMember};
use super::tokens::{
    COMPACT_CHIP, DOCK_GAP, GAP, GROUP_OVERFLOW_CHAR, GROUP_OVERFLOW_GAP, GROUP_TITLE_MAX,
    GROUP_TITLE_TIGHT, MAX_CHIP, NEW_TAB_ROOM, PEEK_BORDER, PEEK_LEFT, PINNED_CELL, PINNED_SPACING,
    SELECTED_MIN_CHIP, SELECTED_STEPS, TITLE_MIN_CHIP, TITLED_CHIP,
};
use crate::ui::theme::look::type_sizes;

pub const GROUP_MARGIN_LEFT: f32 = 3.5;
pub const GROUP_MARGIN_RIGHT: f32 = 4.0;
pub const MEMBERS_INSET: f32 = 6.5;
pub const TAIL_COLLAPSED: f32 = 4.5;
pub const TAIL_EXPANDED: f32 = 30.25;

/// `GroupLayout`: the offsets of the members in a group and the width of the group.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupLayout {
    pub offsets: Vec<f32>,
    pub width: f32,
}

/// `groupLayout`.
pub fn group_layout(
    chip: f32,
    widths: &[f32],
    gap: f32,
    expanded: bool,
    shown: Option<usize>,
) -> GroupLayout {
    let mut offsets = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for w in widths {
        offsets.push(x);
        x += w + gap;
    }
    let members = if widths.is_empty() { 0.0 } else { x - gap };
    if expanded && !widths.is_empty() {
        return GroupLayout {
            offsets,
            width: chip + MEMBERS_INSET + members + TAIL_EXPANDED,
        };
    }
    if let Some(w) = shown.and_then(|i| widths.get(i)) {
        return GroupLayout {
            width: chip + MEMBERS_INSET + w + TAIL_COLLAPSED,
            offsets,
        };
    }
    GroupLayout {
        offsets,
        width: chip,
    }
}

/// `TabWidths`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabWidths {
    pub chip: f32,
    pub titled: f32,
    pub selected: f32,
}

fn half_point(w: f32) -> f32 {
    (w * 2.0).round() / 2.0
}

/// A group as the width solver counts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupRoom {
    pub chip: f32,
    pub expanded: bool,
    pub shown: bool,
}

/// The input of [`strip_tab_widths`].
#[derive(Clone, Debug, PartialEq)]
pub struct WidthsInput {
    pub page_width: f32,
    pub dock_width: f32,
    pub groups: Vec<GroupRoom>,
    pub compact_units: usize,
    pub titled_units: usize,
    pub selected_shown: bool,
    pub fixed: f32,
    pub gap: f32,
    pub plus: f32,
    pub min: f32,
    pub titled_min: f32,
    pub selected_min: f32,
    pub max: f32,
}

/// `stripTabWidths`: the widest level at which every tab fits, found by bisection.
pub fn strip_tab_widths(o: &WidthsInput) -> TabWidths {
    let mut room = o.page_width - o.dock_width - o.plus - o.gap - o.fixed;
    for g in &o.groups {
        let parts = if g.expanded {
            MEMBERS_INSET + TAIL_EXPANDED
        } else if g.shown {
            MEMBERS_INSET + TAIL_COLLAPSED
        } else {
            0.0
        };
        room -= GROUP_MARGIN_LEFT + GROUP_MARGIN_RIGHT + g.chip + parts + o.gap;
    }
    let units = o.compact_units + o.titled_units + usize::from(o.selected_shown);
    if units == 0 {
        return TabWidths {
            chip: o.max,
            titled: o.max,
            selected: o.max,
        };
    }
    let at = |level: f32, min: f32| min.max(o.max.min(level));
    let selected_min = o.max.min(o.selected_min);
    let used = |level: f32| {
        o.compact_units as f32 * at(level, o.min)
            + o.titled_units as f32 * at(level, o.titled_min)
            + if o.selected_shown {
                at(level, selected_min)
            } else {
                0.0
            }
            + units as f32 * o.gap
    };
    let mut level = o.max;
    if used(level) > room {
        let (mut lo, mut hi) = (0.0f32, o.max);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if used(mid) > room {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        level = lo + 1e-6;
    }
    TabWidths {
        chip: half_point(at(level, o.min)),
        titled: half_point(at(level, o.titled_min)),
        selected: half_point(at(
            level,
            if o.selected_shown {
                selected_min
            } else {
                o.min
            },
        )),
    }
}

/// `DragSlot`: the tabs of one slot, its width and its margins.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DragSlot {
    pub tab_ids: Vec<String>,
    pub width: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

impl DragSlot {
    pub fn new(tab_ids: Vec<String>, width: f32) -> DragSlot {
        DragSlot {
            tab_ids,
            width,
            ..DragSlot::default()
        }
    }
}

/// `DragGeometry`: the slots of a row and their lefts.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DragGeometry {
    pub slots: Vec<DragSlot>,
    pub lefts: Vec<f32>,
}

/// `dragGeometry`.
pub fn drag_geometry(slots: Vec<DragSlot>, gap: f32) -> DragGeometry {
    let mut lefts = Vec::with_capacity(slots.len());
    let mut x = 0.0;
    for slot in &slots {
        x += slot.margin_left;
        lefts.push(x);
        x += slot.width + slot.margin_right + gap;
    }
    DragGeometry { slots, lefts }
}

/// `dragRange`: how far slot `from` can travel left and right.
pub fn drag_range(g: &DragGeometry, from: usize) -> [f32; 2] {
    let last = g.slots.len() - 1;
    [
        g.lefts[0] - g.lefts[from],
        g.lefts[last] + g.slots[last].width - (g.lefts[from] + g.slots[from].width),
    ]
}

/// `dropIndex`: the slot that slot `from` lands in after travelling `dx`.
pub fn drop_index(g: &DragGeometry, from: usize, dx: f32) -> usize {
    let left = g.lefts[from] + dx;
    let right = left + g.slots[from].width;
    g.slots
        .iter()
        .enumerate()
        .filter(|&(i, slot)| {
            let centre = g.lefts[i] + slot.width / 2.0;
            if i < from {
                centre < left
            } else {
                i > from && centre < right
            }
        })
        .count()
}

/// `leaveIndex`: the top slot a member dragged out of the group at `slot` goes to, or `None` while it stays in.
pub fn leave_index(
    g: &DragGeometry,
    slot: usize,
    chip: f32,
    expanded: bool,
    left: f32,
    width: f32,
) -> Option<usize> {
    let start = g.lefts[slot];
    let end = start + g.slots[slot].width;
    let right = left + width;
    let centre = |i: usize| g.lefts[i] + g.slots[i].width / 2.0;
    if left < start + chip / 2.0 {
        let mut at = slot;
        while at > 0 && centre(at - 1) > left {
            at -= 1;
        }
        return Some(at);
    }
    let edge = if expanded {
        end - TAIL_EXPANDED / 2.0
    } else {
        end + MEMBERS_INSET
    };
    if right > edge {
        let mut at = slot + 1;
        while at < g.slots.len() && centre(at) < right {
            at += 1;
        }
        return Some(at);
    }
    None
}

/// `dockCellOf`: the dock cell that holds `tab_id`, itself or in a folder cell.
pub fn dock_cell_of(dock: &StripDock, tab_id: &str) -> Option<usize> {
    dock.ids.iter().position(|c| c == tab_id).or_else(|| {
        dock.ids
            .iter()
            .position(|c| dock_tabs(dock, c).iter().any(|t| t == tab_id))
    })
}

/// `revealOffset`: the scroll that shows `[left, left + width]` with `pad` around it, or `None` when it shows.
pub fn reveal_offset(left: f32, width: f32, scrolled: f32, viewport: f32, pad: f32) -> Option<f32> {
    let to_start = left - pad;
    let to_end = left + width + pad - viewport;
    let target = if to_start < scrolled {
        to_start
    } else if to_end > scrolled {
        to_start.min(to_end)
    } else {
        scrolled
    };
    let clamped = target.max(0.0);
    ((clamped - scrolled).abs() >= 0.5).then_some(clamped)
}

/// `memberInteractive`.
pub fn member_interactive(shown: bool, expanded: bool, moving: bool) -> bool {
    shown || (expanded && !moving)
}

/// `holds`.
pub fn holds(m: &StripMember, tab_id: &str) -> bool {
    m.tab_ids.iter().any(|t| t == tab_id)
}

/// `tabsOf`.
pub fn tabs_of(m: &StripMember) -> &[String] {
    &m.tab_ids
}

pub const CELL_STEP: f32 = PINNED_CELL + PINNED_SPACING;

/// `dockWidth`.
pub fn dock_width(cells: usize) -> f32 {
    cells as f32 * CELL_STEP - PINNED_SPACING
}

/// `StripMeasures`: the measured group and folder chips, and the tabs that need a title.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StripMeasures {
    pub group_chip: HashMap<String, f32>,
    pub folder_chip: HashMap<String, f32>,
    pub needs_title: BTreeSet<String>,
}

impl StripMeasures {
    fn needs(&self, tab_id: &str) -> bool {
        self.needs_title.contains(tab_id)
    }
}

/// `StripLayout`.
#[derive(Clone, Debug, PartialEq)]
pub struct StripLayout {
    pub chip: f32,
    pub selected: f32,
    pub widths: TabWidths,
    pub top: DragGeometry,
    /// The inputs of `tabWidth`: the wide tab, the tabs that need a title and the stretch of a close.
    pub wide_id: String,
    pub needs_title: BTreeSet<String>,
    pub stretch: Option<Stretch>,
    /// The width of every member of the rows, folded groups included.
    pub member_widths: HashMap<String, f32>,
    pub spans: HashMap<String, [f32; 2]>,
    pub tabs_end: f32,
    pub tabs_shrink: bool,
    pub wide_shown: bool,
    pub compact_shown: usize,
    pub titled_shown: usize,
}

impl StripLayout {
    /// `tabWidth`.
    pub fn tab_width(&self, tab_id: &str) -> f32 {
        let base = if tab_id == self.wide_id {
            self.selected
        } else if self.needs_title.contains(tab_id) {
            self.widths.titled
        } else {
            self.chip
        };
        base + self
            .stretch
            .as_ref()
            .filter(|s| s.tab_id == tab_id)
            .map_or(0.0, |s| s.by)
    }

    /// `memberWidth`.
    pub fn member_width(&self, member_id: &str) -> f32 {
        self.member_widths
            .get(member_id)
            .copied()
            .unwrap_or(self.chip)
    }

    /// `spanOf`: the left and the width of a tab in the strip.
    pub fn span_of(&self, tab_id: &str) -> Option<[f32; 2]> {
        self.spans.get(tab_id).copied()
    }
}

fn dock_entry(entries: &[StripEntry]) -> Option<&StripDock> {
    entries.iter().find_map(|e| match e {
        StripEntry::Dock(d) => Some(d),
        _ => None,
    })
}

fn dock_tabs(dock: &StripDock, cell: &str) -> Vec<String> {
    dock.members
        .get(cell)
        .cloned()
        .unwrap_or_else(|| vec![cell.to_owned()])
}

fn dock_span(dock: Option<&StripDock>) -> f32 {
    match dock {
        Some(d) if !d.ids.is_empty() => dock_width(d.ids.len()) + DOCK_GAP,
        _ => 0.0,
    }
}

/// `layoutDock`.
pub fn layout_dock(dock: Option<&StripDock>) -> Option<Dock> {
    let dock = dock.filter(|d| !d.ids.is_empty())?;
    let slots = dock
        .ids
        .iter()
        .map(|id| DragSlot::new(dock_tabs(dock, id), PINNED_CELL))
        .collect();
    Some(Dock {
        ids: dock.ids.clone(),
        left: -dock_span(Some(dock)),
        geometry: drag_geometry(slots, PINNED_SPACING),
    })
}

/// `Stretch`: the tail tab that grows by the width a close freed.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub tab_id: String,
    pub by: f32,
}

/// The optional arguments of `layoutStrip`.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutOpts {
    pub held: Option<TabWidths>,
    pub wide_id: String,
    pub selected_min: f32,
    pub titled_min: f32,
    pub compact_min: f32,
    pub stretch: Option<Stretch>,
}

impl LayoutOpts {
    pub fn new(wide_id: &str) -> LayoutOpts {
        LayoutOpts {
            held: None,
            wide_id: wide_id.to_owned(),
            selected_min: SELECTED_MIN_CHIP,
            titled_min: TITLED_CHIP,
            compact_min: COMPACT_CHIP,
            stretch: None,
        }
    }
}

enum Row<'a> {
    Group(&'a StripGroupEntry),
    Member(&'a StripMember),
}

fn rows_of(entries: &[StripEntry]) -> Vec<Row<'_>> {
    entries
        .iter()
        .filter_map(|e| match e {
            StripEntry::Dock(_) => None,
            StripEntry::Group(g) => Some(Row::Group(g)),
            StripEntry::Member(m) => Some(Row::Member(m)),
        })
        .collect()
}

/// `layoutStrip`.
pub fn layout_strip(
    entries: &[StripEntry],
    active_id: &str,
    page_width: f32,
    measured: &StripMeasures,
    dock_layout: Option<&Dock>,
    o: &LayoutOpts,
) -> StripLayout {
    let dock = dock_entry(entries);
    let rows = rows_of(entries);
    let wide_id = o.wide_id.as_str();
    let group_chip = |g: &StripGroupEntry| measured.group_chip.get(&g.id).copied().unwrap_or(0.0);
    let folder_chip = |m: &StripMember| measured.folder_chip.get(&m.id).copied().unwrap_or(0.0);
    let visible: Vec<&StripMember> = rows
        .iter()
        .flat_map(|r| match r {
            Row::Member(m) => vec![*m],
            Row::Group(g) if g.collapsed => {
                g.members.iter().filter(|m| holds(m, active_id)).collect()
            }
            Row::Group(g) => g.members.iter().collect(),
        })
        .collect();
    let shown_tabs = |m: &StripMember| -> Vec<String> {
        match m.kind {
            MemberKind::Split => {
                let mut tabs = if m.tab_ids.iter().any(|t| t == wide_id) {
                    std::iter::once(wide_id.to_owned())
                        .chain(m.tab_ids.iter().filter(|t| *t != wide_id).cloned())
                        .collect()
                } else {
                    m.tab_ids.clone()
                };
                tabs.truncate(2);
                tabs
            }
            MemberKind::Folder if holds(m, active_id) => vec![active_id.to_owned()],
            MemberKind::Folder => Vec::new(),
            MemberKind::Tab => vec![m.id.clone()],
        }
    };
    let visible_tabs: Vec<String> = visible.iter().flat_map(|m| shown_tabs(m)).collect();
    let wide_shown = visible_tabs.iter().any(|t| t == wide_id);
    let others: Vec<&String> = visible_tabs.iter().filter(|t| *t != wide_id).collect();
    let compact_shown = others.iter().filter(|t| !measured.needs(t)).count();
    let titled_shown = others.len() - compact_shown;
    let widths = o.held.unwrap_or_else(|| {
        strip_tab_widths(&WidthsInput {
            page_width,
            dock_width: dock_span(dock),
            groups: rows
                .iter()
                .filter_map(|r| match r {
                    Row::Group(g) => Some(GroupRoom {
                        chip: group_chip(g),
                        expanded: !g.collapsed && has_visible_members(g),
                        shown: g.members.iter().any(|m| holds(m, active_id)),
                    }),
                    Row::Member(_) => None,
                })
                .collect(),
            compact_units: compact_shown,
            titled_units: titled_shown,
            selected_shown: wide_shown,
            fixed: visible
                .iter()
                .filter(|m| m.kind == MemberKind::Folder)
                .map(|m| {
                    folder_chip(m)
                        + if holds(m, active_id) {
                            MEMBERS_INSET
                        } else {
                            GAP
                        }
                })
                .sum(),
            gap: GAP,
            plus: NEW_TAB_ROOM,
            min: o.compact_min,
            titled_min: o.titled_min,
            selected_min: o.selected_min,
            max: MAX_CHIP,
        })
    });
    let TabWidths { chip, selected, .. } = widths;
    let tab_width = |tab_id: &str| {
        let base = if tab_id == wide_id {
            selected
        } else if measured.needs(tab_id) {
            widths.titled
        } else {
            chip
        };
        base + o
            .stretch
            .as_ref()
            .filter(|s| s.tab_id == tab_id)
            .map_or(0.0, |s| s.by)
    };
    let units_width = |m: &StripMember| shown_tabs(m).iter().map(|t| tab_width(t)).sum::<f32>();
    let member_width = |m: &StripMember| {
        if m.kind == MemberKind::Folder {
            folder_chip(m)
                + if holds(m, active_id) {
                    MEMBERS_INSET + tab_width(active_id)
                } else {
                    0.0
                }
        } else {
            units_width(m)
        }
    };
    let mut groups: HashMap<&str, (Vec<f32>, GroupLayout)> = HashMap::new();
    for r in &rows {
        if let Row::Group(g) = r {
            let widths: Vec<f32> = g.members.iter().map(member_width).collect();
            let shown = g.members.iter().position(|m| holds(m, active_id));
            let layout = group_layout(group_chip(g), &widths, GAP, !g.collapsed, shown);
            groups.insert(g.id.as_str(), (widths, layout));
        }
    }
    let top = drag_geometry(
        rows.iter()
            .map(|r| match r {
                Row::Member(m) => DragSlot::new(tabs_of(m).to_vec(), units_width(m)),
                Row::Group(g) => DragSlot {
                    tab_ids: g.member_tab_ids.clone().unwrap_or_else(|| {
                        g.members.iter().flat_map(|m| m.tab_ids.clone()).collect()
                    }),
                    width: groups[g.id.as_str()].1.width,
                    margin_left: GROUP_MARGIN_LEFT,
                    margin_right: GROUP_MARGIN_RIGHT,
                },
            })
            .collect(),
        GAP,
    );
    let mut spans = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let left = dock_span(dock) + top.lefts[i];
        let slot_width = top.slots[i].width;
        for tab in &top.slots[i].tab_ids {
            let span = match r {
                Row::Member(_) => [left, slot_width],
                Row::Group(g) => match g.members.iter().position(|m| holds(m, tab)) {
                    None => [left, slot_width],
                    Some(at) => {
                        let (widths, layout) = &groups[g.id.as_str()];
                        if g.collapsed {
                            [left, group_chip(g) + MEMBERS_INSET + widths[at]]
                        } else {
                            [
                                left + group_chip(g) + MEMBERS_INSET + layout.offsets[at],
                                widths[at],
                            ]
                        }
                    }
                },
            };
            spans.insert(tab.clone(), span);
        }
    }
    if let (Some(dock), Some(dock_layout)) = (dock, dock_layout) {
        for cell in &dock.ids {
            for tab in dock_tabs(dock, cell) {
                if let Some(at) = dock_cell_of(dock, &tab) {
                    spans.insert(tab, [dock_layout.geometry.lefts[at], PINNED_CELL]);
                }
            }
        }
    }
    let end = match (top.lefts.last(), top.slots.last()) {
        (Some(l), Some(s)) => l + s.width,
        _ => 0.0,
    };
    let member_widths = rows
        .iter()
        .flat_map(|r| match r {
            Row::Member(m) => vec![*m],
            Row::Group(g) => g.members.iter().collect(),
        })
        .map(|m| (m.id.clone(), member_width(m)))
        .collect();
    StripLayout {
        chip,
        selected,
        widths,
        wide_id: o.wide_id.clone(),
        needs_title: measured.needs_title.clone(),
        stretch: o.stretch.clone(),
        member_widths,
        spans,
        tabs_end: dock_span(dock) + end,
        tabs_shrink: !visible_tabs.is_empty(),
        wide_shown,
        compact_shown,
        titled_shown,
        top,
    }
}

/// `nameGrowth`: how much a group name grows from its tight cap to its full cap.
pub fn name_growth(natural: Option<f32>) -> f32 {
    match natural {
        None => GROUP_TITLE_MAX - GROUP_TITLE_TIGHT,
        Some(n) => (n.min(GROUP_TITLE_MAX) - n.min(GROUP_TITLE_TIGHT)).max(0.0),
    }
}

/// `withRoomyNames`: the measures with every measured group chip grown to its full name.
pub fn with_roomy_names(
    measures: &StripMeasures,
    name_width: &HashMap<String, f32>,
) -> StripMeasures {
    let mut out = measures.clone();
    for (id, chip) in out.group_chip.iter_mut() {
        *chip += name_growth(name_width.get(id).copied());
    }
    out
}

/// `namesStayTight`: the names stay tight under pressure, and until the roomy names fit too.
pub fn names_stay_tight(
    tight: bool,
    fit: &StripOverflow,
    roomy: impl FnOnce() -> StripOverflow,
) -> bool {
    if under_pressure(fit) {
        return true;
    }
    tight && under_pressure(&roomy())
}

/// `hasVisibleMembers`.
pub fn has_visible_members(entry: &StripGroupEntry) -> bool {
    !entry.members.is_empty()
}

/// `withoutTabs`: the entries with the hidden tabs taken out of their rows and groups.
pub fn without_tabs(entries: &[StripEntry], hidden: &BTreeSet<String>) -> Vec<StripEntry> {
    if hidden.is_empty() {
        return entries.to_vec();
    }
    let kept = |m: &StripMember| m.kind != MemberKind::Tab || !hidden.contains(&m.id);
    entries
        .iter()
        .filter_map(|e| match e {
            StripEntry::Dock(_) => Some(e.clone()),
            StripEntry::Member(m) => kept(m).then(|| e.clone()),
            StripEntry::Group(g) => {
                let members: Vec<StripMember> =
                    g.members.iter().filter(|m| kept(m)).cloned().collect();
                if members.len() == g.members.len() {
                    return Some(e.clone());
                }
                let member_tab_ids = g
                    .member_tab_ids
                    .clone()
                    .unwrap_or_else(|| g.members.iter().flat_map(|m| m.tab_ids.clone()).collect());
                Some(StripEntry::Group(StripGroupEntry {
                    members,
                    member_tab_ids: Some(member_tab_ids),
                    ..g.clone()
                }))
            }
        })
        .collect()
}

/// `StripOverflow`: the hidden tabs and the minimum widths of the fit.
#[derive(Clone, Debug, PartialEq)]
pub struct StripOverflow {
    pub hidden: BTreeSet<String>,
    pub selected_min: f32,
    pub titled_min: f32,
    pub compact_min: f32,
}

impl StripOverflow {
    fn none(selected_min: f32, titled_min: f32, compact_min: f32) -> StripOverflow {
        StripOverflow {
            hidden: BTreeSet::new(),
            selected_min,
            titled_min,
            compact_min,
        }
    }
}

/// `stripOverflow`: the fit of the strip: the widest steps at which every tab shows, else the tabs to hide.
pub fn strip_overflow(
    entries: &[StripEntry],
    active_id: &str,
    page_width: f32,
    measured: &StripMeasures,
    dock_layout: Option<&Dock>,
    wide_id: &str,
) -> StripOverflow {
    let limit = page_width + 0.5 - GAP - NEW_TAB_ROOM;
    let tight = SELECTED_STEPS[SELECTED_STEPS.len() - 1];
    let none = BTreeSet::new();
    let layout = |hidden: &BTreeSet<String>,
                  selected_min: f32,
                  held: Option<TabWidths>,
                  titled_min: f32,
                  compact_min: f32| {
        let opts = LayoutOpts {
            held,
            selected_min,
            titled_min,
            compact_min,
            ..LayoutOpts::new(wide_id)
        };
        layout_strip(
            &without_tabs(entries, hidden),
            active_id,
            page_width,
            &with_overflow_counts(measured, entries, hidden),
            dock_layout,
            &opts,
        )
    };
    let fits = |hidden: &BTreeSet<String>, selected_min: f32| {
        layout(hidden, selected_min, None, TITLED_CHIP, COMPACT_CHIP).tabs_end <= limit
    };
    let least = layout(
        &none,
        tight,
        Some(TabWidths {
            chip: COMPACT_CHIP,
            titled: TITLED_CHIP,
            selected: tight,
        }),
        TITLED_CHIP,
        COMPACT_CHIP,
    );
    let tight_end = least.tabs_end;
    let step = |end: f32, selected: f32| {
        end + if least.wide_shown {
            selected - tight
        } else {
            0.0
        }
    };
    let readable_end = tight_end + least.compact_shown as f32 * (TITLE_MIN_CHIP - COMPACT_CHIP);
    let even_end = readable_end - least.titled_shown as f32 * (TITLED_CHIP - TITLE_MIN_CHIP);
    let readable = |hidden: &BTreeSet<String>, selected_min: f32, titled_min: f32| {
        layout(hidden, selected_min, None, titled_min, TITLE_MIN_CHIP).tabs_end <= limit
    };
    let even = || even_end <= limit && readable(&none, tight, TITLE_MIN_CHIP);
    if least.compact_shown > 0 {
        let readable_step = SELECTED_STEPS
            .into_iter()
            .find(|&s| step(readable_end, s) <= limit && readable(&none, s, TITLED_CHIP));
        if let Some(s) = readable_step {
            return StripOverflow::none(s, TITLED_CHIP, TITLE_MIN_CHIP);
        }
        if even() {
            return StripOverflow::none(tight, TITLE_MIN_CHIP, TITLE_MIN_CHIP);
        }
    }
    let roomy = SELECTED_STEPS
        .into_iter()
        .find(|&s| step(tight_end, s) <= limit && fits(&none, s));
    if let Some(s) = roomy {
        return StripOverflow::none(s, TITLED_CHIP, COMPACT_CHIP);
    }
    if least.compact_shown == 0 && even() {
        return StripOverflow::none(tight, TITLE_MIN_CHIP, TITLE_MIN_CHIP);
    }
    let candidates = overflow_candidates(entries, active_id, wide_id, &measured.needs_title);
    let mut order = 0usize;
    let mut members_left: HashMap<&str, usize> = HashMap::new();
    let mut hidden_in_group: HashMap<&str, usize> = HashMap::new();
    let mut end = tight_end;
    for c in &candidates {
        if end <= limit {
            break;
        }
        order += 1;
        let Some((group, size)) = &c.group else {
            end -= TITLED_CHIP + GAP;
            continue;
        };
        let left = members_left.get(group.as_str()).copied().unwrap_or(*size) - 1;
        let counted = hidden_in_group.get(group.as_str()).copied().unwrap_or(0);
        members_left.insert(group, left);
        hidden_in_group.insert(group, counted + 1);
        let count_growth = if measured.group_chip.contains_key(group) {
            overflow_count_room(counted + 1) - overflow_count_room(counted)
        } else {
            0.0
        };
        let freed = if left > 0 {
            TITLED_CHIP + GAP
        } else {
            TITLED_CHIP + MEMBERS_INSET + TAIL_EXPANDED
        };
        end -= freed - count_growth;
    }
    let first = |count: usize| -> BTreeSet<String> {
        candidates
            .iter()
            .take(count)
            .map(|c| c.id.clone())
            .collect()
    };
    let mut count = order;
    if fits(&first(count), tight) {
        while count > 0 && fits(&first(count - 1), tight) {
            count -= 1;
        }
    } else {
        while count < candidates.len() {
            count += 1;
            if fits(&first(count), tight) {
                break;
            }
        }
    }
    let hidden = first(count);
    if least.compact_shown > 0 {
        if readable(&hidden, tight, TITLED_CHIP) {
            return StripOverflow {
                hidden,
                selected_min: tight,
                titled_min: TITLED_CHIP,
                compact_min: TITLE_MIN_CHIP,
            };
        }
        if readable(&hidden, tight, TITLE_MIN_CHIP) {
            return StripOverflow {
                hidden,
                selected_min: tight,
                titled_min: TITLE_MIN_CHIP,
                compact_min: TITLE_MIN_CHIP,
            };
        }
    }
    StripOverflow {
        hidden,
        selected_min: tight,
        titled_min: TITLED_CHIP,
        compact_min: COMPACT_CHIP,
    }
}

/// `OverflowCandidate`: a tab that the overflow may hide, its order in the strip and its group (id and size).
struct OverflowCandidate {
    id: String,
    at: usize,
    group: Option<(String, usize)>,
    last: u8,
}

/// `overflowCandidates`: the titled tabs that may hide, farthest from the wide tab first; the nearest member of a
/// group that would empty hides last.
fn overflow_candidates(
    entries: &[StripEntry],
    active_id: &str,
    wide_id: &str,
    needs_title: &BTreeSet<String>,
) -> Vec<OverflowCandidate> {
    let mut order: HashMap<String, usize> = HashMap::new();
    let mut candidates: Vec<OverflowCandidate> = Vec::new();
    let mut emptiable: Vec<(usize, usize)> = Vec::new();
    let mut visit = |m: &StripMember,
                     group: Option<&StripGroupEntry>,
                     candidates: &mut Vec<OverflowCandidate>| {
        if m.kind == MemberKind::Tab
            && m.id != active_id
            && m.id != wide_id
            && needs_title.contains(&m.id)
        {
            candidates.push(OverflowCandidate {
                id: m.id.clone(),
                at: order.len(),
                group: group.map(|g| (g.id.clone(), g.members.len())),
                last: 0,
            });
        }
        for id in tabs_of(m) {
            let n = order.len();
            order.insert(id.clone(), n);
        }
    };
    for e in entries {
        match e {
            StripEntry::Dock(_) => {}
            StripEntry::Member(m) => visit(m, None, &mut candidates),
            StripEntry::Group(g) if !g.collapsed => {
                let from = candidates.len();
                for m in &g.members {
                    visit(m, Some(g), &mut candidates);
                }
                if !g.members.is_empty() && candidates.len() - from == g.members.len() {
                    emptiable.push((from, candidates.len()));
                }
            }
            StripEntry::Group(_) => {}
        }
    }
    let anchor = order.get(wide_id).copied().unwrap_or(0);
    let distance = |c: &OverflowCandidate| c.at.abs_diff(anchor);
    for (from, to) in emptiable {
        let mut nearest = from;
        for i in from + 1..to {
            if distance(&candidates[i]) < distance(&candidates[nearest]) {
                nearest = i;
            }
        }
        candidates[nearest].last = 1;
    }
    candidates.sort_by(|a, b| {
        a.last
            .cmp(&b.last)
            .then_with(|| distance(b).cmp(&distance(a)))
            .then_with(|| b.at.cmp(&a.at))
    });
    candidates
}

/// `overflowCountRoom`: the room of a "+n" count on a group chip.
pub fn overflow_count_room(count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let digits = count.to_string().len() + 1;
    GROUP_OVERFLOW_GAP + (type_sizes::SMALL * GROUP_OVERFLOW_CHAR * digits as f32).ceil()
}

/// `withOverflowCounts`: the measures with each measured group chip grown by the room of its count.
pub fn with_overflow_counts(
    measured: &StripMeasures,
    entries: &[StripEntry],
    hidden: &BTreeSet<String>,
) -> StripMeasures {
    if hidden.is_empty() {
        return measured.clone();
    }
    let mut out = measured.clone();
    for e in entries {
        if let StripEntry::Group(g) = e
            && let Some(chip) = out.group_chip.get_mut(&g.id)
        {
            *chip += overflow_count_room(overflow_in(g, hidden));
        }
    }
    out
}

/// `overflowIn`: the hidden tabs of a group.
pub fn overflow_in(entry: &StripGroupEntry, hidden: &BTreeSet<String>) -> usize {
    entry
        .members
        .iter()
        .filter(|m| m.kind == MemberKind::Tab && hidden.contains(&m.id))
        .count()
}

/// `withActiveShown`: the fit with the active tab taken out of the hidden tabs.
pub fn with_active_shown(fit: &StripOverflow, active_id: &str) -> StripOverflow {
    let mut out = fit.clone();
    out.hidden.remove(active_id);
    out
}

/// `underPressure`.
pub fn under_pressure(fit: &StripOverflow) -> bool {
    !fit.hidden.is_empty() || fit.selected_min < SELECTED_MIN_CHIP || fit.titled_min < TITLED_CHIP
}

/// `Wide`: the wide tab and its slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Wide {
    pub tab_id: String,
    pub slot: usize,
}

/// `heldWideTab`: the tab that holds the wide width after a close, and whether it is past the last row.
pub fn held_wide_tab(
    entries: &[StripEntry],
    wide: &Wide,
    hidden: &BTreeSet<String>,
) -> (String, bool) {
    let kept = without_tabs(entries, hidden);
    let rows = rows_of(&kept);
    let at_end = wide.slot >= rows.len();
    match rows.get(wide.slot.min(rows.len().saturating_sub(1))) {
        Some(Row::Member(m)) => (m.tab_ids[0].clone(), at_end),
        _ => (wide.tab_id.clone(), false),
    }
}

/// `stripCaptionRoom`.
pub fn strip_caption_room(floating: bool, full_screen: bool) -> f32 {
    if full_screen {
        return 0.0;
    }
    let from_right = if floating {
        PEEK_LEFT + PEEK_BORDER
    } else {
        0.0
    };
    caption_room(f64::from(from_right), Some(0.0), None) as f32
}

/// `newTabPinned`: the new tab button pins to the right edge once the tabs are at their least and still overflow.
pub fn new_tab_pinned(chip: f32, tabs_end: f32, page_width: f32, tabs_shrink: bool) -> bool {
    (chip <= COMPACT_CHIP || !tabs_shrink) && tabs_end + GAP + NEW_TAB_ROOM > page_width + 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabstrip::surface::state::{StripFixture, StripStore, strip_fixture};

    fn page(f: &StripFixture) -> (Vec<StripEntry>, String, StripMeasures) {
        let p = f.current_profile();
        (f.entries(&p), f.active_tab(&p), f.tab_widths(&p, false))
    }

    #[test]
    fn widths_shrink_to_the_room_and_stop_at_their_minimums() {
        let input = WidthsInput {
            page_width: 600.0,
            dock_width: 0.0,
            groups: Vec::new(),
            compact_units: 4,
            titled_units: 0,
            selected_shown: true,
            fixed: 0.0,
            gap: GAP,
            plus: NEW_TAB_ROOM,
            min: COMPACT_CHIP,
            titled_min: TITLED_CHIP,
            selected_min: SELECTED_MIN_CHIP,
            max: MAX_CHIP,
        };
        let wide = strip_tab_widths(&input);
        assert_eq!(wide.selected, MAX_CHIP);
        assert!(wide.chip < MAX_CHIP && wide.chip >= COMPACT_CHIP);
        let narrow = strip_tab_widths(&WidthsInput {
            page_width: 100.0,
            ..input
        });
        assert_eq!(narrow.chip, COMPACT_CHIP);
    }

    #[test]
    fn drop_index_counts_the_centres_the_chip_passed() {
        let g = drag_geometry(
            (0..4)
                .map(|i| DragSlot::new(vec![i.to_string()], 100.0))
                .collect(),
            GAP,
        );
        assert_eq!(drop_index(&g, 0, 0.0), 0);
        assert_eq!(drop_index(&g, 0, 60.0), 1);
        assert_eq!(drop_index(&g, 0, 400.0), 3);
        assert_eq!(drop_index(&g, 3, -400.0), 0);
        assert_eq!(drag_range(&g, 1), [-104.0, 208.0]);
    }

    #[test]
    fn a_wide_strip_hides_nothing_and_a_narrow_one_keeps_the_active_tab() {
        let f = strip_fixture(None);
        let (entries, active, measures) = page(&f);
        let dock = layout_dock(dock_entry(&entries));
        let wide = strip_overflow(&entries, &active, 1400.0, &measures, dock.as_ref(), &active);
        assert!(wide.hidden.is_empty());
        let narrow = strip_overflow(&entries, &active, 380.0, &measures, dock.as_ref(), &active);
        assert!(!narrow.hidden.is_empty());
        assert!(!narrow.hidden.contains(&active));
        let shown = without_tabs(&entries, &narrow.hidden);
        let fit = layout_strip(
            &shown,
            &active,
            380.0,
            &with_overflow_counts(&measures, &entries, &narrow.hidden),
            dock.as_ref(),
            &LayoutOpts {
                selected_min: narrow.selected_min,
                titled_min: narrow.titled_min,
                compact_min: narrow.compact_min,
                ..LayoutOpts::new(&active)
            },
        );
        assert!(fit.tabs_end <= 380.0 + 0.5 - GAP - NEW_TAB_ROOM);
    }

    #[test]
    fn a_group_keeps_one_member_until_the_last_candidates() {
        let f = strip_fixture(None);
        let (entries, _, measures) = page(&f);
        let c = overflow_candidates(&entries, "t6", "t6", &measures.needs_title);
        let last: Vec<&str> = c
            .iter()
            .filter(|c| c.last == 1)
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(last, ["t3"]);
        assert_eq!(c.last().map(|c| c.id.as_str()), Some("t3"));
        assert_eq!(c.first().map(|c| c.id.as_str()), Some("t1"));
    }

    #[test]
    fn reveal_scrolls_only_as_far_as_needed() {
        assert_eq!(reveal_offset(100.0, 50.0, 0.0, 400.0, 10.0), None);
        assert_eq!(reveal_offset(500.0, 50.0, 0.0, 400.0, 10.0), Some(160.0));
        assert_eq!(reveal_offset(20.0, 50.0, 200.0, 400.0, 10.0), Some(10.0));
    }

    #[test]
    fn the_count_room_grows_with_the_digits() {
        assert_eq!(overflow_count_room(0), 0.0);
        assert!(overflow_count_room(12) > overflow_count_room(3));
    }
}
