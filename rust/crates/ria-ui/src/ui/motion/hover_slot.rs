// Ported from ardia apps/browser/src/components/ui/HoverSlot.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `HoverSlot` (`HoverSlot.tsx:16-61`): a place for a control that shows on hover (a tab's close
//! button) next to what shows at rest (a favicon). It holds the control's width as the owner
//! sets it, and swaps the two with a jump, never a fade (ANIMATIONS.md A-020).
//!
//! Changes from Ardia:
//! - `HoverSlot` is [`slot`], a function that returns the frame. The owner keeps a
//!   [`SlotState`] for it: the `hovered` prop Ardia receives, and the `contentWidth` state of
//!   `ContentHoverSlot` (`HoverSlot.tsx:33`).
//! - `style` is not a parameter: wrap the `El` the function returns.
//! - The frame carries a trace name that says its reserve and align, so the hover-shift check
//!   in `hover_shift.rs` can tell a slot frame from any other frame.

use std::cell::RefCell;
use std::rc::Rc;

use crate::ui::theme::icon_button;
use rune::{Anim, El, row};

/// `HOVER_SLOT_WIDTH` (`HoverSlot.tsx:5`): Ardia's `iconButton.s.box`.
pub const HOVER_SLOT_WIDTH: f32 = icon_button::S.box_;

/// `reserve` (`HoverSlot.tsx:12-13`): whether the frame keeps the control's width at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reserve {
    Always,
    Hover,
}

/// `align` (`HoverSlot.tsx:14`): the side of the frame the control sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
}

/// `width` (`HoverSlot.tsx:11`): a number, or `"content"` for the width the control measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Fixed(f32),
    Content,
}

/// What the owner keeps for one slot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotState {
    /// The `hovered` prop: the owner sets it from its hover state before each view run.
    pub hovered: bool,
    /// `contentWidth` (`HoverSlot.tsx:33`): the measured width of the hover control.
    pub content_width: f32,
}

/// The handle a view keeps between runs.
pub type Slot = Rc<RefCell<SlotState>>;

/// The least width of the frame: the control's width while it is reserved or shown, else none.
fn frame_width(state: &Slot, width: Width, reserve: Reserve, shown: bool) -> f32 {
    if reserve != Reserve::Always && !shown {
        return 0.0;
    }
    match width {
        Width::Fixed(w) => w,
        Width::Content => state.borrow().content_width,
    }
}

fn justify(frame: El, align: Align) -> El {
    match align {
        Align::End => frame.justify_end(),
        Align::Start => frame.justify_start(),
    }
}

/// `HoverSlot` (`HoverSlot.tsx:16-47`). `None` is `return null` for a slot that reserves on
/// hover, shows nothing at rest, and has nothing to hold.
pub fn slot(
    state: &Slot,
    width: Width,
    reserve: Reserve,
    align: Align,
    hover: Option<El>,
    rest: Option<El>,
) -> Option<El> {
    let shown = state.borrow().hovered && hover.is_some();
    if reserve == Reserve::Hover && !shown && rest.is_none() {
        return None;
    }
    let min_w = frame_width(state, width, reserve, shown);
    let mut frame = row()
        .min_w(min_w)
        .self_stretch()
        .items_center()
        .trace_name(trace_name(reserve, align));
    frame = justify(frame, align);
    if let Some(rest) = rest {
        frame = frame.child(rest_layer(shown, rest));
    }
    let layer = match (width, hover) {
        (Width::Content, Some(hover)) => Some(content_layer(state, shown, align, hover)),
        (Width::Fixed(_), Some(hover)) if shown => Some(hover_layer(align).child(hover)),
        _ => None,
    };
    Some(frame.children(layer))
}

/// The rest content: it jumps to nothing while the hover control shows, and stops taking input.
fn rest_layer(shown: bool, rest: El) -> El {
    let layer = row()
        .items_center()
        .opacity_motion(Anim::INSTANT)
        .opacity(if shown { 0.0 } else { 1.0 });
    (if shown { layer.inert() } else { layer }).child(rest)
}

/// `HOVER_LAYER` and `AT_START` / `AT_END` (`HoverSlot.tsx:7-9`).
fn hover_layer(align: Align) -> El {
    let right = (align == Align::End).then_some(0.0);
    let left = (align == Align::Start).then_some(0.0);
    row().pin(left, Some(0.0), right, Some(0.0)).items_center()
}

/// `ContentHoverSlot` (`HoverSlot.tsx:33-61`): the control stays mounted, hidden, so its width
/// is known before the first hover.
fn content_layer(state: &Slot, shown: bool, align: Align, hover: El) -> El {
    let state = Rc::clone(state);
    let layer = hover_layer(align)
        .opacity_motion(Anim::INSTANT)
        .opacity(if shown { 1.0 } else { 0.0 })
        .on_layout_tx(move |_: &mut (), [_, _, w, _], tx| {
            let mut s = state.borrow_mut();
            if s.content_width != w {
                s.content_width = w;
                tx.instant();
            }
        });
    layer.child(hover)
}

/// The trace name of a slot frame.
pub fn trace_name(reserve: Reserve, align: Align) -> &'static str {
    match (reserve, align) {
        (Reserve::Always, Align::Start) => "ria-slot-always-start",
        (Reserve::Always, Align::End) => "ria-slot-always-end",
        (Reserve::Hover, Align::Start) => "ria-slot-hover-start",
        (Reserve::Hover, Align::End) => "ria-slot-hover-end",
    }
}

/// The reserve and align of a slot frame, from its trace name.
pub fn from_trace_name(name: Option<&str>) -> Option<(Reserve, Align)> {
    match name? {
        "ria-slot-always-start" => Some((Reserve::Always, Align::Start)),
        "ria-slot-always-end" => Some((Reserve::Always, Align::End)),
        "ria-slot-hover-start" => Some((Reserve::Hover, Align::Start)),
        "ria-slot-hover-end" => Some((Reserve::Hover, Align::End)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_that_reserves_on_hover_has_no_frame_with_nothing_to_hold() {
        let state = Slot::default();
        assert!(
            slot(
                &state,
                Width::Fixed(22.0),
                Reserve::Hover,
                Align::End,
                Some(row()),
                None
            )
            .is_none()
        );
        assert!(
            slot(
                &state,
                Width::Fixed(22.0),
                Reserve::Hover,
                Align::End,
                Some(row()),
                Some(row())
            )
            .is_some()
        );
        assert!(
            slot(
                &state,
                Width::Fixed(22.0),
                Reserve::Always,
                Align::End,
                None,
                None
            )
            .is_some()
        );
    }

    #[test]
    fn trace_names_round_trip() {
        for reserve in [Reserve::Always, Reserve::Hover] {
            for align in [Align::Start, Align::End] {
                assert_eq!(
                    from_trace_name(Some(trace_name(reserve, align))),
                    Some((reserve, align))
                );
            }
        }
        assert_eq!(from_trace_name(Some("other")), None);
        assert_eq!(from_trace_name(None), None);
    }
}
