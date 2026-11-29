// Ported from ardia apps/browser/src/components/sidebar/dragZones.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The drop zones of a drag (`dragZones.ts`): the first zone that takes the pointer gives the spot, the gap that
//! opens and the order of the entries after the drop. The zones go in this order: away, folder panel, held folder,
//! tiles, split, group, pinned rows, list.
//!
//! Changes from Ardia: the functions of `Pointing` are `&dyn Fn` fields.

use std::cmp::Ordering;
use std::rc::Rc;

use ria_state::drag::{DropSpot, SplitDropSide};
use ria_state::sidebar::{SplitHalfMark, SplitHalfMarkSide};

use super::model::{
    Frame, Item, Kind, Part, Pointed, Section, TailPlace, inside, pin_slot_pitch, tail_key,
};
use super::pin_zone::{Area, pin_slot};
use crate::ui::theme::layout;

/// Where a drop goes and what it opens (`Aim`, `dragZones.ts:7-15`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aim {
    pub spot: Option<DropSpot>,
    pub gap_key: Option<String>,
    pub sequence: Option<Vec<String>>,
    pub pitch: Option<f32>,
    pub into: Option<String>,
    pub split: Option<SplitHalfMark>,
    pub folder_target: Option<String>,
}

/// The gap and the pitch that a zone keeps (`kept`, `dragZones.ts:40`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub gap_key: Option<String>,
    pub pitch: f32,
}

/// What the zones read about the pointer (`Pointing`, `dragZones.ts:17-47`).
pub struct Pointing<'a> {
    pub x: f32,
    pub y: f32,
    pub source: Rc<Item>,
    pub live: Vec<Rc<Item>>,
    pub cy: &'a dyn Fn(&Item) -> f32,
    pub by_y: &'a dyn Fn(&Item, &Item) -> Ordering,
    pub first_tab: &'a dyn Fn(Option<&Item>) -> Option<String>,
    pub tabs_drag: bool,
    pub external: bool,
    pub blocks: Vec<Rc<Item>>,
    pub moved: Vec<String>,
    pub away: bool,
    pub in_panel: bool,
    pub held: Option<Rc<Item>>,
    pub over_tiles: bool,
    pub tiles: Option<Frame>,
    pub spot: Option<Pointed>,
    pub cells: Vec<Rc<Item>>,
    pub count: usize,
    pub balanced: bool,
    pub grid: bool,
    pub in_pinned: bool,
    pub kept: Kept,
    pub shown: &'a dyn Fn(&Item) -> Frame,
    pub at: &'a dyn Fn(Option<Frame>) -> Option<Frame>,
    pub splits: bool,
    pub split_target: &'a dyn Fn() -> Option<SplitHalfMark>,
    pub over_pinned_rows: &'a dyn Fn() -> bool,
    pub lead_tab: &'a dyn Fn(&str) -> String,
}

type Zone = fn(&Pointing<'_>) -> Option<Aim>;

const NO_AIM: Aim = Aim {
    spot: None,
    gap_key: None,
    sequence: None,
    pitch: None,
    into: None,
    split: None,
    folder_target: None,
};

fn sorted(p: &Pointing<'_>, mut items: Vec<Rc<Item>>) -> Vec<Rc<Item>> {
    items.sort_by(|a, b| (p.by_y)(a, b));
    items
}

/// `rest` (`dragZones.ts:53`): the keys of the pinned blocks that stay.
fn rest(p: &Pointing<'_>) -> Vec<String> {
    p.blocks.iter().map(|b| b.key.clone()).collect()
}

fn away(p: &Pointing<'_>) -> Option<Aim> {
    p.away.then_some(NO_AIM)
}

fn folder_panel(p: &Pointing<'_>) -> Option<Aim> {
    if !p.in_panel {
        return None;
    }
    let members = sorted(
        p,
        p.live
            .iter()
            .filter(|i| i.section() == Section::Folder && !i.is_tail())
            .cloned()
            .collect(),
    );
    let before = members.iter().find(|m| (p.cy)(m) > p.y);
    let Some(anchor) = members.iter().find(|m| (p.first_tab)(Some(m)).is_some()) else {
        return Some(NO_AIM);
    };
    Some(Aim {
        spot: Some(DropSpot::Folder {
            onto_id: (p.first_tab)(Some(anchor)).unwrap_or_default(),
            before_id: (p.first_tab)(before.map(|b| &**b)),
        }),
        gap_key: Some(before.map_or_else(
            || tail_key(TailPlace::Section(Section::Folder)),
            |b| b.key.clone(),
        )),
        ..NO_AIM
    })
}

fn held_folder(p: &Pointing<'_>) -> Option<Aim> {
    let held = p.held.as_ref()?;
    Some(Aim {
        spot: Some(DropSpot::Folder {
            onto_id: (p.first_tab)(Some(held)).unwrap_or_default(),
            before_id: None,
        }),
        gap_key: p.kept.gap_key.clone(),
        pitch: Some(p.kept.pitch),
        folder_target: Some(held.key.clone()),
        ..NO_AIM
    })
}

fn tiles(p: &Pointing<'_>) -> Option<Aim> {
    let tiles = p.tiles.filter(|_| p.over_tiles)?;
    let cells = &p.cells;
    let index = match &p.spot {
        None => {
            let area = Area {
                x: tiles.x,
                y: tiles.y,
                w: tiles.w,
            };
            cells.len().min(pin_slot(
                area,
                cells.len() + p.count,
                layout::pinned_height(),
                p.x,
                p.y,
                p.balanced,
            ))
        }
        Some(s) if s.part == Part::After => s.index + 1,
        Some(s) if s.part == Part::Before => s.index,
        Some(s) => s.gap,
    };
    let before = if p.grid { cells.get(index) } else { None };
    Some(Aim {
        spot: Some(DropSpot::Tiles {
            before_id: (p.first_tab)(before.map(|b| &**b)),
        }),
        sequence: Some(rest(p)),
        gap_key: Some(before.map_or_else(
            || tail_key(TailPlace::Section(Section::Tiles)),
            |b| b.key.clone(),
        )),
        pitch: Some(pin_slot_pitch()),
        ..NO_AIM
    })
}

/// `groupHit` (`dragZones.ts:77-90`): the innermost group under the pointer, and whether the pointer is on its
/// header to go into it.
fn group_hit(p: &Pointing<'_>) -> Option<(Rc<Item>, bool)> {
    let (x, y) = (p.x, p.y);
    let source_group = matches!(p.source.kind(), Kind::Group { .. });
    let mut hits: Vec<(Rc<Item>, bool, f32)> = p
        .live
        .iter()
        .filter(|g| matches!(g.kind(), Kind::Group { .. }))
        .filter_map(|g| {
            let f = (p.shown)(g);
            let header = (p.at)(g.header_frame.get()).map(|start| {
                let frame = (p.at)(g.frame.get()).unwrap_or(f);
                Frame {
                    y: start.y + f.y - frame.y,
                    ..start
                }
            });
            let on_header = header
                .is_some_and(|h| inside(h, x, y, 0.0) && (y - (h.y + h.h / 2.0)).abs() < h.h / 3.0);
            if g.collapsed() || (source_group && on_header) {
                return on_header.then(|| (g.clone(), true, f.h));
            }
            (inside(f, x, y, 0.0) && header.is_none_or(|h| y > h.y + h.h / 2.0))
                .then(|| (g.clone(), false, f.h))
        })
        .collect();
    hits.sort_by(|a, z| a.2.total_cmp(&z.2));
    hits.into_iter().next().map(|(g, into, _)| (g, into))
}

fn group(p: &Pointing<'_>) -> Option<Aim> {
    if !p.tabs_drag && !matches!(p.source.kind(), Kind::Group { .. } | Kind::Split) {
        return None;
    }
    let (g, into) = group_hit(p)?;
    let group_id = g.group_id().unwrap_or_default();
    if into {
        return Some(Aim {
            spot: Some(DropSpot::Group {
                group_id: group_id.clone(),
                before_id: None,
            }),
            sequence: Some(rest(p)),
            gap_key: None,
            into: Some(group_id),
            ..NO_AIM
        });
    }
    let members = sorted(
        p,
        p.live
            .iter()
            .filter(|i| {
                matches!(i.kind(), Kind::Row | Kind::Group { .. } | Kind::Split)
                    && i.parent_group().as_deref() == Some(group_id.as_str())
            })
            .cloned()
            .collect(),
    );
    let before = members.iter().find(|m| (p.cy)(m) > p.y);
    Some(Aim {
        spot: Some(DropSpot::Group {
            group_id: group_id.clone(),
            before_id: (p.first_tab)(before.map(|b| &**b)),
        }),
        sequence: Some(rest(p)),
        gap_key: Some(
            before.map_or_else(|| tail_key(TailPlace::Group(&group_id)), |b| b.key.clone()),
        ),
        ..NO_AIM
    })
}

fn split(p: &Pointing<'_>) -> Option<Aim> {
    if !p.splits {
        return None;
    }
    let target = (p.split_target)()?;
    let side = match target.side {
        SplitHalfMarkSide::Left => SplitDropSide::Left,
        SplitHalfMarkSide::Right => SplitDropSide::Right,
    };
    Some(Aim {
        spot: Some(DropSpot::Split {
            target_id: (p.lead_tab)(&target.key),
            side,
        }),
        gap_key: p.kept.gap_key.clone(),
        pitch: Some(p.kept.pitch),
        split: Some(target),
        ..NO_AIM
    })
}

fn pinned_rows(p: &Pointing<'_>) -> Option<Aim> {
    let kind = p.source.kind();
    let rows = (p.tabs_drag || kind == Kind::Split) && (p.over_pinned_rows)();
    let boxes = matches!(kind, Kind::Group { .. } | Kind::Live { .. }) && p.in_pinned;
    if !rows && !boxes {
        return None;
    }
    let keys = rest(p);
    let before = p.blocks.iter().position(|b| (p.cy)(b) > p.y);
    let at = before.unwrap_or(p.blocks.len());
    let next = p.blocks[at..]
        .iter()
        .find(|b| (p.first_tab)(Some(b)).is_some());
    let mut sequence = keys[..at].to_vec();
    sequence.extend(p.moved.iter().cloned());
    sequence.extend(keys[at..].iter().cloned());
    Some(Aim {
        spot: Some(DropSpot::PinnedRows {
            before_id: (p.first_tab)(next.map(|b| &**b)),
        }),
        sequence: Some(sequence),
        gap_key: Some(before.map_or_else(
            || tail_key(TailPlace::Section(Section::PinnedGroups)),
            |b| p.blocks[b].key.clone(),
        )),
        ..NO_AIM
    })
}

fn list(p: &Pointing<'_>) -> Option<Aim> {
    if matches!(p.source.kind(), Kind::Live { .. }) {
        return None;
    }
    let items = sorted(
        p,
        p.live
            .iter()
            .filter(|i| {
                i.section() == Section::List
                    && i.parent_group().is_none()
                    && !i.is_tail()
                    && !i.is_tile()
            })
            .cloned()
            .collect(),
    );
    let before = items
        .iter()
        .find(|b| (p.cy)(b) > p.y && (p.first_tab)(Some(b)).is_some());
    Some(Aim {
        spot: Some(DropSpot::List {
            before_id: (p.first_tab)(before.map(|b| &**b)),
        }),
        sequence: Some(rest(p)),
        gap_key: Some(before.map_or_else(
            || tail_key(TailPlace::Section(Section::List)),
            |b| b.key.clone(),
        )),
        ..NO_AIM
    })
}

const ZONES: [Zone; 8] = [
    away,
    folder_panel,
    held_folder,
    tiles,
    split,
    group,
    pinned_rows,
    list,
];

/// `aimAt` (`dragZones.ts:133-139`).
pub fn aim_at(p: &Pointing<'_>) -> Aim {
    ZONES.iter().find_map(|zone| zone(p)).unwrap_or(NO_AIM)
}
