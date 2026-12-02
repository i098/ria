// Ported from ardia apps/browser/src/components/sidebar/ScrollEdge.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scroll edges of a list: the line above the first row once the list scrolls past its top, and the line
//! under the last row while rows lie below the list (`ScrollEdge.tsx`).
//!
//! Changes from Ardia:
//! - An edge is a value that a view owns, not a React hook. One [`ScrollEdge`] keeps whether it shows and whether
//!   it has ever shown; `follow` is the top edge and `measure` the bottom edge. The view fades the line to the
//!   opacity that the edge gives.
//! - A listener of the first show stays for the life of the edge. Ardia returns an unsubscribe for the effect
//!   of the line; a Rust view reads `seen` when it builds.

use rune::{Anim, Curve, El, el};

use crate::ui::motion::motion::{curve, duration};
use crate::ui::theme::{Theme, tokens::space};

/// The metrics of a scroll edge (`ScrollEdge.tsx:7`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollEdgeMetrics {
    /// The gap above the list.
    pub gap: f32,
    /// The height of the line.
    pub line: f32,
    /// The distance from the line to the first row.
    pub inset: f32,
}

/// `SCROLL_EDGE` (`ScrollEdge.tsx:7`): a 4-point gap, a 1-point line, 1 point above the rows.
pub const SCROLL_EDGE: ScrollEdgeMetrics = ScrollEdgeMetrics {
    gap: space::XS,
    line: 1.0,
    inset: 1.0,
};

/// The fade of the line (`ScrollEdge.tsx:8`): 100 ms on `curve.fade`.
pub fn fade() -> Anim {
    Anim::from(Curve::tween(duration::FAST / 1000.0, curve::FADE.easing()))
}

/// An offset from which the list counts as scrolled past its top (`ScrollEdge.tsx:10`).
const SCROLLED_PAST: f32 = 0.5;

/// The measurements of a scrolled list (`ScrollEdge.tsx:12`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollSpan {
    pub offset: f32,
    pub viewport: f32,
    pub content: f32,
}

/// Whether the list is scrolled past its top (`ScrollEdge.tsx:14-16`). Float noise below 0.5 does not count.
pub fn scrolled_past_top(offset: f32) -> bool {
    offset >= SCROLLED_PAST
}

/// Whether rows lie below the list (`ScrollEdge.tsx:18-20`): the list is laid out, and its end is more than one
/// point below the bottom of the viewport.
pub fn hidden_below(
    ScrollSpan {
        offset,
        viewport,
        content,
    }: ScrollSpan,
) -> bool {
    viewport > 0.0 && offset + viewport < content - 1.0
}

/// A fading edge (`fadingEdge`, ScrollEdge.tsx:24-46): whether it shows, whether it has ever shown, and the
/// listeners of the first show. The top edge of a list follows its offset; the bottom edge keeps the last
/// measurements of the list.
#[derive(Default)]
pub struct ScrollEdge {
    shown: bool,
    seen: bool,
    listeners: Vec<Box<dyn FnMut()>>,
    span: ScrollSpan,
}

impl ScrollEdge {
    pub fn new() -> ScrollEdge {
        ScrollEdge::default()
    }

    /// The opacity of the line: 1 when the edge shows and 0 when it hides.
    pub fn opacity(&self) -> f32 {
        if self.shown { 1.0 } else { 0.0 }
    }

    /// Whether the line has ever shown. A line that has not shown does not mount.
    pub fn seen(&self) -> bool {
        self.seen
    }

    /// Adds a listener that runs once, the first time the line shows (`onSeen`, ScrollEdge.tsx:32-35).
    pub fn on_seen(&mut self, listener: impl FnMut() + 'static) {
        self.listeners.push(Box::new(listener));
    }

    /// Shows or hides the line (`show`, ScrollEdge.tsx:36-44). A change that shows the line for the first time
    /// wakes the listeners.
    fn show(&mut self, next: bool) {
        if next == self.shown {
            return;
        }
        self.shown = next;
        if next && !self.seen {
            self.seen = true;
            for listener in &mut self.listeners {
                listener();
            }
        }
    }

    /// The top edge (`useScrollEdge`, ScrollEdge.tsx:48-54): shows the line once the list scrolls past its top.
    pub fn follow(&mut self, offset: f32) {
        self.show(scrolled_past_top(offset));
    }

    /// The bottom edge (`useScrollEdgeBelow`, ScrollEdge.tsx:56-71): shows the line while rows lie below the
    /// list.
    pub fn measure(&mut self, next: ScrollSpan) {
        self.span = next;
        self.show(hidden_below(self.span));
    }
}

/// The line of a scroll edge (`ScrollEdgeLine`, ScrollEdge.tsx:73-83): 1 point high in the colour of the
/// divider, out of the pointer's way, fading on [`fade`]. The line mounts the first time its edge shows and then
/// stays. Without an edge the line always shows.
pub fn scroll_edge_line(theme: &Theme, edge: Option<&ScrollEdge>) -> Option<El> {
    let opacity = match edge {
        None => 1.0,
        Some(edge) if edge.seen() => edge.opacity(),
        Some(_) => return None,
    };
    Some(
        el().h(SCROLL_EDGE.line)
            .w_full()
            .fill(theme.divider)
            .opacity(opacity)
            .opacity_motion(fade())
            .transition(rune::Transition::none())
            .inert(),
    )
}
