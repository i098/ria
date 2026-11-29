// Ported from ardia apps/browser/src/components/tabstrip/useStripDrag.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The drag engine of a strip chip (`useStripDrag.ts`): the press, the start past the slop, the travel clamped to
//! the row, the room the other slots make, the lift below the strip, the auto scroll, and the release.
//!
//! Changes from Ardia:
//! - The gesture is a Rune `on_drag` on the chip slot, and its state is [`DragState`] in the placeholder store in
//!   place of the refs of the hook. The slot reads its look from [`slot_look`] when it draws: the dragged slot
//!   follows the pointer at once (`offset_motion(INSTANT)`), the others spring on `SLIDE` to their room, and a
//!   release springs every slot home in the same commit as the reorder, which is Ardia's `settleInto`.
//! - The lift is a fade of the chip and the close of its right margin; the picture that follows the pointer out of
//!   the strip is the window tab drag of `state/drag/tabDrag`, which has no port, so a lifted release logs the
//!   hand-off in the placeholder store.
//! - Rune gives no frame callback to a gesture, so the auto scroll steps on each move of the pointer, not on each
//!   frame while the pointer rests in the zone.
//! - Under Reduce Motion, Rune lands the offsets and the fade at once.

use rune::{Anim, Drag, El, Phase, Tx};

use super::layout::{DragGeometry, drag_range, drop_index};
use super::model::{Release, ReleaseSteps, release_drop, reorder};
use super::reorder::room_offset;
use super::scroll::auto_scroll_speed;
use super::state::update;
use super::tokens::{
    AUTO_SCROLL_MAX, AUTO_SCROLL_ZONE, GAP, LIFT_MS, LIFT_SLOP, STRIP_SCROLL_ID, slide,
};
use crate::ui::motion::curve;

/// The horizontal travel that starts a drag (`onMoveShouldSetPanResponder`).
pub const START_X: f32 = 4.0;
/// The vertical travel that starts a drag.
pub const START_Y: f32 = 6.0;
/// `TAB_CLICK_SLOP` (`heldTabPress.ts:21`): a press that stays within it is a click.
pub const CLICK_SLOP: f32 = 10.0;

/// The drag of one chip (the refs `drag` and `look` of the hook).
#[derive(Clone, Debug, PartialEq)]
pub struct DragState {
    pub tab_id: String,
    /// The top slot the chip started in.
    pub from: usize,
    /// The travel passed the slop.
    pub started: bool,
    /// The travel of the chip, the scroll since the press included, clamped to the row.
    pub dx: f32,
    pub lifted: bool,
    /// The farthest the pointer went from the press.
    pub far: f32,
    /// The scroll of the strip at the press.
    pub scrolled: f32,
}

impl DragState {
    /// `onPanResponderGrant`.
    pub fn press(tab_id: &str, from: usize, scrolled: f32) -> DragState {
        DragState {
            tab_id: tab_id.to_owned(),
            from,
            started: false,
            dx: 0.0,
            lifted: false,
            far: 0.0,
            scrolled,
        }
    }

    /// The launch case `drag`: the tab "t5" held two slots to the left, mid-drag; `lifted` pulls it below the strip.
    pub fn sample(lifted: bool) -> DragState {
        DragState {
            started: true,
            dx: -150.0,
            lifted,
            far: 150.0,
            ..DragState::press("t5", 3, 0.0)
        }
    }

    /// `onPanResponderMove`: the pointer travelled `[dx, dy]` and is `below` points under the strip bottom; the
    /// strip is scrolled to `scroll`.
    pub fn move_to(&mut self, g: &DragGeometry, [dx, dy]: [f32; 2], below: f32, scroll: f32) {
        self.far = self.far.max(dx.hypot(dy));
        self.started |= dx.abs() > START_X || dy.abs() > START_Y;
        if !self.started || self.from >= g.slots.len() {
            return;
        }
        let [min, max] = drag_range(g, self.from);
        self.dx = (dx + scroll - self.scrolled).clamp(min, max);
        self.lifted = below > LIFT_SLOP;
    }

    /// The slot the chip aims at; none while it is lifted out of the row.
    pub fn aim(&self, g: &DragGeometry) -> Option<usize> {
        (self.started && !self.lifted && self.from < g.slots.len())
            .then(|| drop_index(g, self.from, self.dx))
    }

    /// The press stayed within the click slop.
    pub fn click(&self) -> bool {
        !self.started && self.far <= CLICK_SLOP
    }
}

/// The steps of a release of the top strip: its tabs are not local, and no drop target takes them.
struct Steps<'a> {
    drag: &'a DragState,
}

impl ReleaseSteps for Steps<'_> {
    fn local(&self) -> bool {
        false
    }
    fn lifted(&self) -> bool {
        self.drag.lifted
    }
    fn from(&self) -> Option<usize> {
        Some(self.drag.from)
    }
    fn drops(&self) -> bool {
        false
    }
    fn crossed(&self) -> bool {
        false
    }
    /// `endExternalDrag`: no other window takes the tab in the placeholder.
    fn end_window_drag(&mut self) -> bool {
        false
    }
    fn land_across(&mut self) -> Option<f32> {
        None
    }
    fn clear_aim(&mut self) {}
    fn move_tabs(&mut self) -> bool {
        false
    }
}

/// `onPanResponderRelease`: the outcome, run against the store; `true` when the store changed.
pub fn release(g: &DragGeometry) -> bool {
    let Some(drag) = update(|f| f.drag.take()) else {
        return false;
    };
    let to = drag.aim(g);
    match release_drop(&mut Steps { drag: &drag }) {
        Release::HandedOff => {
            update(|f| {
                f.log
                    .push(format!("Handed {} to the window tab drag", drag.tab_id))
            });
            true
        }
        Release::Settle => to.is_some_and(|to| to != drag.from && reorder(drag.from, to)),
        Release::Across { .. } | Release::Dropped => false,
    }
}

/// The window frame of the strip's scroll view, which the auto scroll and the lift read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StripFrame {
    /// `[left, right]` of the viewport in window points.
    pub viewport: [f32; 2],
    /// The bottom of the strip in window points.
    pub bottom: f32,
}

/// The drag handler of the chip `tab_id` in slot `index`: press, move, release and cancel.
pub fn on_drag<S: 'static>(
    chip: El,
    tab_id: &str,
    index: usize,
    g: DragGeometry,
    frame: StripFrame,
) -> El {
    let tab_id = tab_id.to_owned();
    chip.drag_threshold(0.0)
        .on_drag(move |_: &mut S, d: &mut Drag, tx: &mut Tx| {
            let [x, y] = d.window_point();
            match d.phase {
                Phase::Down => update(|f| {
                    f.drag = Some(DragState::press(&tab_id, index, f.scroll.offset));
                }),
                Phase::Move => {
                    let step = update(|f| {
                        let scroll = f.scroll;
                        let drag = f.drag.as_mut()?;
                        drag.move_to(&g, [d.dx, d.dy], y - frame.bottom, scroll.offset);
                        if !drag.started {
                            return None;
                        }
                        let speed = auto_scroll_speed(
                            x,
                            frame.viewport,
                            scroll.offset,
                            scroll.max,
                            AUTO_SCROLL_ZONE,
                            AUTO_SCROLL_MAX,
                        );
                        (speed != 0.0).then(|| (scroll.offset + speed).clamp(0.0, scroll.max))
                    });
                    if let Some(to) = step {
                        update(|f| f.scroll.offset = to);
                        tx.scroll_to_x(STRIP_SCROLL_ID, to);
                    }
                }
                Phase::Up if d.cancelled() => {
                    // `onPanResponderTerminate`: the room settles and the window drag is cancelled.
                    update(|f| f.drag = None);
                }
                Phase::Up => {
                    let click = update(|f| f.drag.as_ref().is_some_and(DragState::click));
                    if click {
                        update(|f| {
                            f.drag = None;
                            f.select(&tab_id);
                        });
                        tx.scroll_into_view(format!("strip-slot|{tab_id}"));
                    } else {
                        release(&g);
                    }
                }
            }
        })
}

/// The look of the slot `index` with `width`: the offset of the dragged chip or of the room, the lift and the
/// springs.
pub fn slot_look(
    slot: El,
    g: &DragGeometry,
    drag: Option<&DragState>,
    index: usize,
    width: f32,
) -> El {
    let slot = slot.motion(slide());
    let Some(drag) = drag.filter(|d| d.started) else {
        return slot;
    };
    if drag.from != index {
        return slot.offset(room_offset(g, drag.from, drag.aim(g), index), 0.0);
    }
    let lifted = drag.lifted;
    slot.offset(drag.dx, 0.0)
        .offset_motion(Anim::INSTANT)
        .raise()
        .opacity(if lifted { 0.0 } else { 1.0 })
        .opacity_motion(curve::ENTER.tween(LIFT_MS))
        .mr(if lifted { -(width + GAP) } else { 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabstrip::surface::layout::{DragSlot, drag_geometry};

    fn row() -> DragGeometry {
        let slot = |id: &str| DragSlot::new(vec![id.into()], 100.0);
        drag_geometry(vec![slot("a"), slot("b"), slot("c")], 4.0)
    }

    #[test]
    fn a_drag_starts_past_the_slop_and_stays_in_the_row() {
        let g = row();
        let mut d = DragState::press("a", 0, 0.0);
        d.move_to(&g, [3.0, 5.0], -20.0, 0.0);
        assert!(!d.started && d.click());
        d.move_to(&g, [500.0, 0.0], -20.0, 0.0);
        assert!(d.started && !d.click());
        assert_eq!(d.dx, 208.0);
        assert_eq!(d.aim(&g), Some(2));
        d.move_to(&g, [60.0, 40.0], LIFT_SLOP + 1.0, 30.0);
        assert_eq!(d.dx, 90.0);
        assert!(d.lifted);
        assert_eq!(d.aim(&g), None);
    }
}
