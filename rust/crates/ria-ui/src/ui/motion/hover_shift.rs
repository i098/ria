// Ported from ardia apps/browser/src/components/ui/hoverShift.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover-shift check (`hoverShift.ts`): hovering a view must move no frame, unless a
//! `HoverSlot` that reserves on hover opens and explains the move (ANIMATIONS.md A-020, A-031).
//!
//! Changes from Ardia:
//! - Ardia walks the React fiber tree and measures native views. [`hover_slot_openings`],
//!   [`slot_at_rest`] and [`moved`] are pure functions over frames: a host view is a number and
//!   its nearest host parent, and a slot is the reserve and align of `HoverSlot.tsx`.
//! - [`check`] runs the same walk over a headless [`Runtime`]. A hover target is an element
//!   found by its key; Ardia finds the functions `markHoverProps` marked. Frames pair up by
//!   `ElementInfo::path`, so the views under a hovered target need keys where a slot mounts
//!   between them. The slot frame is the element that carries the trace name of
//!   `hover_slot::trace_name`; do not wrap it.

use super::hover_slot::{Align, Reserve, from_trace_name};
use rune::{ElementInfo, Runtime};

pub type Frame = [f32; 4];

/// `EPSILON` (`hoverShift.ts:86`).
pub const EPSILON: f32 = 0.01;

/// `settleFrames` (`hoverShift.ts:165`): frames to wait after the hover changes.
pub const SETTLE_FRAMES: u32 = 3;

/// A frame that moved on hover, and no slot opening explains it (`Shift`, `hoverShift.ts:14`).
#[derive(Clone, Debug, PartialEq)]
pub struct Shift {
    /// The key of the hovered target.
    pub hovered: String,
    /// The path of the view that moved.
    pub view: String,
    pub before: Frame,
    pub after: Frame,
}

/// What `check` measures for one host view (`Measured`, `hoverShift.ts:113`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub host: usize,
    /// The nearest host parent of the host (`hostParent`, `hoverShift.ts:95-99`).
    pub parent: Option<usize>,
    /// The `HoverSlot` between the host and that parent, when there is one.
    pub slot: Option<(Reserve, Align)>,
    pub was: Option<Frame>,
    pub now: Option<Frame>,
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= EPSILON
}

/// `moved` (`hoverShift.ts:88`).
pub fn moved(a: Frame, b: Frame) -> bool {
    a.iter().zip(b).any(|(v, w)| !near(*v, w))
}

fn right(f: Frame) -> f32 {
    f[0] + f[2]
}

/// `level` (`hoverShift.ts:118`): the same top and height.
fn level(was: Frame, now: Frame) -> bool {
    near(was[1], now[1]) && near(was[3], now[3])
}

/// `slotAtRest` (`hoverShift.ts:104-111`): the frame a slot that reserves on hover had at rest:
/// no width, at the edge its align puts it on. `None` for any other view.
pub fn slot_at_rest(slot: Option<(Reserve, Align)>, now: Frame) -> Option<Frame> {
    let (reserve, align) = slot?;
    (reserve == Reserve::Hover).then(|| {
        [
            if align == Align::Start {
                now[0]
            } else {
                right(now)
            },
            now[1],
            0.0,
            now[3],
        ]
    })
}

struct Opening {
    host: usize,
    parent: Option<usize>,
    was: Frame,
    now: Frame,
    grow: f32,
    side: Align,
}

/// `opening` (`hoverShift.ts:120-127`): a slot that reserves on hover grew, and kept one edge.
fn opening(v: &Measured, was: Frame, now: Frame) -> Option<Opening> {
    if v.slot?.0 != Reserve::Hover || !level(was, now) {
        return None;
    }
    let grow = now[2] - was[2];
    if grow <= EPSILON {
        return None;
    }
    let side = if near(right(was), right(now)) {
        Align::End
    } else if near(was[0], now[0]) {
        Align::Start
    } else {
        return None;
    };
    Some(Opening {
        host: v.host,
        parent: v.parent,
        was,
        now,
        grow,
        side,
    })
}

/// `isAncestor` (`hoverShift.ts:129-134`).
fn is_ancestor(ancestor: usize, host: usize, views: &[Measured]) -> bool {
    let parent_of = |id: usize| views.iter().find(|v| v.host == id).and_then(|v| v.parent);
    let mut p = parent_of(host);
    while let Some(id) = p {
        if id == ancestor {
            return true;
        }
        p = parent_of(id);
    }
    false
}

/// The shift of a view that sits beside openings and moved and narrowed by exactly what they took.
fn squeeze(beside: &[&Opening], was: Frame, now: Frame) -> Option<f32> {
    let grow_of = |side: Align| {
        beside
            .iter()
            .filter(|o| o.side == side)
            .map(|o| o.grow)
            .sum::<f32>()
    };
    let (dx, dw) = (grow_of(Align::Start), -grow_of(Align::End));
    let before = beside.iter().any(|o| {
        o.side == Align::Start && near(right(o.was), was[0]) && near(right(o.now), now[0])
    });
    let after = beside
        .iter()
        .any(|o| o.side == Align::End && near(o.was[0], right(was)) && near(o.now[0], right(now)));
    let dw = -dx + dw;
    let fits = near(now[0] - was[0], dx) && near(now[2] - was[2], dw);
    ((before || after) && fits).then_some(dx)
}

/// `hoverSlotOpenings` (`hoverShift.ts:136-163`): the hosts whose change a slot opening
/// explains. Each is the slot itself, a view beside it that gave up as much width as the slot
/// took, or a view inside such a neighbour that moved with it and kept its size.
pub fn hover_slot_openings(views: &[Measured]) -> Vec<usize> {
    let all: Vec<(Measured, Frame, Frame)> = views
        .iter()
        .filter_map(|v| Some((*v, v.was?, v.now?)))
        .collect();
    let openings: Vec<Opening> = all
        .iter()
        .filter_map(|(v, was, now)| opening(v, *was, *now))
        .collect();
    let mut allowed: Vec<usize> = openings.iter().map(|o| o.host).collect();
    let mut squeezed: Vec<(usize, f32)> = Vec::new();
    for (v, was, now) in &all {
        if allowed.contains(&v.host) || !level(*was, *now) {
            continue;
        }
        let beside: Vec<&Opening> = openings.iter().filter(|o| o.parent == v.parent).collect();
        let Some(dx) = squeeze(&beside, *was, *now) else {
            continue;
        };
        allowed.push(v.host);
        squeezed.push((v.host, dx));
    }
    for (v, was, now) in &all {
        if allowed.contains(&v.host) {
            continue;
        }
        let Some(&(_, dx)) = squeezed
            .iter()
            .find(|(s, _)| is_ancestor(*s, v.host, views))
        else {
            continue;
        };
        let kept_size = near(was[1], now[1]) && near(was[2], now[2]) && near(was[3], now[3]);
        if near(now[0] - was[0], dx) && kept_size {
            allowed.push(v.host);
        }
    }
    allowed
}

/// One host view of the window [`check`] measures.
struct View {
    path: String,
    /// The path of the nearest host parent (`hostParent`, `hoverShift.ts:95-99`).
    parent: Option<String>,
    slot: Option<(Reserve, Align)>,
    frame: Frame,
}

/// `under` (`hoverShift.ts:57-63`): every host under `parent`, without what a slot frame holds.
fn under(elements: &[ElementInfo], parent: Option<usize>) -> Vec<View> {
    elements
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let mut at = Some(i);
            loop {
                match at {
                    Some(a) if Some(a) == parent => break,
                    // A slot frame is measured; what it holds is not.
                    Some(a) if a != i && from_trace_name(elements[a].trace_name).is_some() => {
                        return None;
                    }
                    Some(a) => at = elements[a].parent,
                    None => return None,
                }
            }
            Some(View {
                path: e.path.clone(),
                parent: e.parent.map(|p| elements[p].path.clone()),
                slot: from_trace_name(e.trace_name),
                frame: e.target,
            })
        })
        .collect()
}

/// `check` (`hoverShift.ts:165-200`) over a headless [`Runtime`]: hover each target (an element
/// found by its key), wait [`SETTLE_FRAMES`], and list the frames that moved without a slot
/// opening to explain it. The pointer leaves after each target, as at the end of Ardia's loop.
pub fn check<S>(rt: &mut Runtime<S>, targets: &[&str]) -> Vec<Shift> {
    let mut shifts = Vec::new();
    let window = |rt: &Runtime<S>, key: &str| {
        let elements = rt.elements();
        let parent = elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.parent);
        under(&elements, parent)
    };
    for key in targets {
        let Some((x, y)) = rt.find(key) else {
            shifts.push(Shift {
                hovered: (*key).to_string(),
                view: String::from("not found"),
                before: [0.0; 4],
                after: [0.0; 4],
            });
            continue;
        };
        let before = window(rt, key);
        rt.pointer_move(x, y);
        settle(rt);
        let after = window(rt, key);
        rt.pointer_leave();
        settle(rt);

        // `measured` (`hoverShift.ts:192-198`): each view there was before with its frame now,
        // then each slot that mounted on hover, at its rest frame.
        let mut rows: Vec<(View, Option<Frame>)> = before
            .into_iter()
            .map(|b| {
                let now = after.iter().find(|a| a.path == b.path).map(|a| a.frame);
                (b, now)
            })
            .collect();
        for a in &after {
            if rows.iter().any(|(b, _)| b.path == a.path) {
                continue;
            }
            if let Some(rest) = slot_at_rest(a.slot, a.frame) {
                let was = View {
                    path: a.path.clone(),
                    parent: a.parent.clone(),
                    slot: a.slot,
                    frame: rest,
                };
                rows.push((was, Some(a.frame)));
            }
        }
        let measured: Vec<Measured> = rows
            .iter()
            .enumerate()
            .map(|(i, (b, now))| Measured {
                host: i,
                parent: rows
                    .iter()
                    .position(|(p, _)| Some(&p.path) == b.parent.as_ref()),
                slot: b.slot,
                was: Some(b.frame),
                now: *now,
            })
            .collect();
        let allowed = hover_slot_openings(&measured);
        for m in &measured {
            let (Some(was), Some(now)) = (m.was, m.now) else {
                continue;
            };
            if moved(was, now) && !allowed.contains(&m.host) {
                shifts.push(Shift {
                    hovered: (*key).to_string(),
                    view: rows[m.host].0.path.clone(),
                    before: was,
                    after: now,
                });
            }
        }
    }
    shifts
}

fn settle<S>(rt: &mut Runtime<S>) {
    for _ in 0..SETTLE_FRAMES {
        rt.frame(1.0 / 60.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `host` and `slot` helpers of `hoverShift.test.mjs`: hosts of one parent, and a
    /// slot frame in it.
    fn host(parent: Option<usize>) -> Measured {
        Measured {
            host: 0,
            parent,
            slot: None,
            was: None,
            now: None,
        }
    }

    fn slot(parent: Option<usize>, reserve: Reserve, align: Align) -> Measured {
        Measured {
            host: 0,
            parent,
            slot: Some((reserve, align)),
            was: None,
            now: None,
        }
    }

    fn views(list: Vec<(Measured, Frame, Frame)>) -> Vec<Measured> {
        list.into_iter()
            .enumerate()
            .map(|(i, (mut v, was, now))| {
                v.host = i;
                v.was = Some(was);
                v.now = Some(now);
                v
            })
            .collect()
    }

    /// The `allowed` helper: per view, whether an opening explains its change.
    fn allowed(views: &[Measured]) -> Vec<bool> {
        let ok = hover_slot_openings(views);
        views.iter().map(|v| ok.contains(&v.host)).collect()
    }

    #[test]
    fn a_close_slot_opening_at_the_end_and_the_title_narrowing_by_as_much_is_not_movement() {
        let row = Some(0);
        let views = views(vec![
            (
                host(row),
                [10.0, 0.0, 160.0, 18.0],
                [10.0, 0.0, 138.0, 18.0],
            ),
            (
                slot(row, Reserve::Hover, Align::End),
                [170.0, 0.0, 0.0, 18.0],
                [148.0, 0.0, 22.0, 18.0],
            ),
        ]);
        assert_eq!(allowed(&views), [true, true]);
    }

    #[test]
    fn a_slot_that_mounts_on_hover_opens_from_no_width_at_its_edge() {
        let now = [148.0, 0.0, 22.0, 18.0];
        let was = slot_at_rest(Some((Reserve::Hover, Align::End)), now);
        assert_eq!(was, Some([170.0, 0.0, 0.0, 18.0]));
        let row = Some(0);
        let views = views(vec![
            (
                host(row),
                [10.0, 0.0, 160.0, 18.0],
                [10.0, 0.0, 138.0, 18.0],
            ),
            (slot(row, Reserve::Hover, Align::End), was.unwrap(), now),
        ]);
        assert_eq!(allowed(&views), [true, true]);
        assert_eq!(
            slot_at_rest(Some((Reserve::Hover, Align::Start)), [9.0, 0.0, 55.0, 16.0]),
            Some([9.0, 0.0, 0.0, 16.0])
        );
        assert_eq!(slot_at_rest(Some((Reserve::Always, Align::End)), now), None);
        assert_eq!(slot_at_rest(None, now), None);
    }

    #[test]
    fn a_slot_opening_at_the_start_pushes_its_neighbour_by_as_much() {
        let row = Some(0);
        let views = views(vec![
            (
                slot(row, Reserve::Hover, Align::End),
                [9.0, 0.0, 0.0, 16.0],
                [9.0, 0.0, 55.0, 16.0],
            ),
            (host(row), [9.0, 7.0, 160.0, 1.0], [64.0, 7.0, 105.0, 1.0]),
        ]);
        assert_eq!(allowed(&views), [true, true]);
    }

    #[test]
    fn a_line_squeezed_from_both_sides_and_the_dashes_inside_it_are_not_movement() {
        let row = Some(99);
        let views = views(vec![
            (
                slot(row, Reserve::Hover, Align::End),
                [15.0, 0.0, 0.0, 16.0],
                [15.0, 0.0, 55.0, 16.0],
            ),
            (host(row), [15.0, 7.0, 160.0, 1.0], [70.0, 7.0, 59.5, 1.0]),
            (
                host(Some(1)),
                [15.0, 6.0, 160.0, 2.0],
                [70.0, 6.0, 160.0, 2.0],
            ),
            (
                slot(row, Reserve::Hover, Align::End),
                [175.0, 0.0, 0.0, 16.0],
                [129.5, 0.0, 45.5, 16.0],
            ),
        ]);
        assert_eq!(allowed(&views), [true, true, true, true]);
    }

    #[test]
    fn anything_else_still_counts() {
        let row = Some(0);
        let first = views(vec![
            (
                host(row),
                [10.0, 0.0, 160.0, 18.0],
                [10.0, 0.0, 138.0, 18.0],
            ),
            (
                slot(row, Reserve::Always, Align::End),
                [170.0, 0.0, 0.0, 18.0],
                [148.0, 0.0, 22.0, 18.0],
            ),
        ]);
        assert_eq!(allowed(&first), [false, false]);
        let second = views(vec![
            (
                slot(row, Reserve::Hover, Align::End),
                [9.0, 0.0, 0.0, 16.0],
                [9.0, 0.0, 55.0, 16.0],
            ),
            (host(row), [9.0, 7.0, 160.0, 1.0], [70.0, 7.0, 99.0, 1.0]),
            (
                host(Some(1)),
                [9.0, 6.0, 160.0, 2.0],
                [70.0, 6.0, 150.0, 2.0],
            ),
        ]);
        assert_eq!(allowed(&second), [true, false, false]);
        let third = views(vec![(
            host(row),
            [0.0, 30.0, 100.0, 20.0],
            [0.0, 34.0, 100.0, 20.0],
        )]);
        assert_eq!(allowed(&third), [false]);
    }
}
