// Ported from ardia apps/browser/src/components/sidebar/resizeDrag.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The resize of the sidebar: the rubber band and the gesture of `resizeDrag.ts`, the hook of `useResizeDrag.ts`
//! and the handle of `ResizeHandle.tsx`.
//!
//! Changes from Ardia:
//! - `resizeGesture` is the state [`ResizeGesture`]. Its calls return what Ardia hands to `onLive` and
//!   `onCommit`. A release past the bounds returns [`Release::Spring`]: the frame commits the clamped width and
//!   Rune springs the frame's width to it on `springs.bouncy` (A-144), so the spring needs no listener.
//!   [`ResizeGesture::settle`] is the end of that spring.
//! - `useResizeDrag` keeps the latest options in a ref; here each call takes the bounds and the direction.

use rune::{Cursor, Drag, El, Phase, Tx, el};

use super::frame::update;

/// `SIDEBAR_RESIZE_HANDLE` (`tokens.ts:367`): the handle starts under the header and is 8 points wide.
pub const HANDLE_TOP: f32 = 46.0;
pub const HANDLE_WIDTH: f32 = 8.0;
/// `HALF` (`ResizeHandle.tsx:11`): the handle overlaps the content by half its width.
pub const HANDLE_HALF: f32 = HANDLE_WIDTH / 2.0;

/// `BAND` and `BAND_SCALE` (`resizeDrag.ts:4-5`): the width stretches at most 36 points past a bound.
const BAND: f32 = 36.0;
const BAND_SCALE: f32 = 90.0;

/// `ResizeBounds` (`resizeDrag.ts:7`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeBounds {
    pub min: f32,
    pub max: f32,
}

fn band(over: f32) -> f32 {
    BAND * (1.0 - (-over / BAND_SCALE).exp())
}

fn unband(stretch: f32) -> f32 {
    -BAND_SCALE * (1.0 - stretch.min(BAND - 0.01) / BAND).ln()
}

/// `rubberBand` (`resizeDrag.ts:12-16`): a width past a bound stretches less and less.
pub fn rubber_band(width: f32, b: ResizeBounds) -> f32 {
    if width > b.max {
        b.max + band(width - b.max)
    } else if width < b.min {
        b.min - band(b.min - width)
    } else {
        width
    }
}

/// `unstretch` (`resizeDrag.ts:18-22`): the width whose rubber band is `width`.
pub fn unstretch(width: f32, b: ResizeBounds) -> f32 {
    if width > b.max {
        b.max + unband(width - b.max)
    } else if width < b.min {
        b.min - unband(b.min - width)
    } else {
        width
    }
}

/// `clampWidth` (`resizeDrag.ts:24`).
pub fn clamp_width(width: f32, b: ResizeBounds) -> f32 {
    b.max.min(b.min.max(width))
}

/// `grabbedWidth` (`resizeDrag.ts:26`): the width that puts the edge under a pointer `pointer_from_edge` points
/// from it; `direction` is 1 for a left sidebar and -1 for a right one.
pub fn grabbed_width(width: f32, direction: f32, pointer_from_edge: f32) -> f32 {
    width + direction * pointer_from_edge
}

/// What a release does (`onPanResponderRelease`, `resizeDrag.ts:68-82`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    /// `onCommit(width, dragged)`.
    Commit { width: f32, dragged: bool },
    /// The width is past a bound: it springs from `from` back to `to`, then commits `to`.
    Spring { from: f32, to: f32 },
}

/// `resizeGesture` (`resizeDrag.ts:36-84`): one drag of the edge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResizeGesture {
    live: Option<f32>,
    rest: f32,
    grabbed: f32,
    dragged: bool,
    target: Option<f32>,
}

impl ResizeGesture {
    /// The width that shows during the gesture (`onLive`), or `None` once it committed.
    pub fn live(&self) -> Option<f32> {
        self.live
    }

    fn at(&self, b: ResizeBounds, direction: f32, dx: f32) -> f32 {
        let start = if self.dragged {
            self.grabbed
        } else {
            self.rest
        };
        rubber_band(start + direction * dx, b)
    }

    fn show(&mut self, width: f32) -> f32 {
        self.live = Some(width);
        width
    }

    fn commit(&mut self, width: f32) -> (f32, bool) {
        self.live = None;
        (width, self.dragged)
    }

    /// `onPanResponderGrant` (`:51-60`): a grab during a spring takes the width where it is, and counts as a drag.
    /// The edge stays put until the pointer moves; then it jumps under the pointer.
    pub fn press(
        &mut self,
        b: ResizeBounds,
        direction: f32,
        saved: f32,
        pointer_from_edge: f32,
    ) -> f32 {
        let width = self.live.unwrap_or(saved);
        self.dragged = self.live.is_some();
        self.target = None;
        self.rest = unstretch(width, b);
        self.grabbed = unstretch(grabbed_width(width, direction, pointer_from_edge), b);
        let at = self.at(b, direction, 0.0);
        self.show(at)
    }

    /// `onPanResponderMove` (`:61-64`).
    pub fn move_by(&mut self, b: ResizeBounds, direction: f32, dx: f32) -> f32 {
        if dx != 0.0 {
            self.dragged = true;
        }
        let at = self.at(b, direction, dx);
        self.show(at)
    }

    /// `onPanResponderRelease` (`:65-82`).
    pub fn release(&mut self, b: ResizeBounds, direction: f32, dx: f32) -> Release {
        let raw = self.at(b, direction, dx);
        let target = clamp_width(raw, b);
        if raw == target {
            let (width, dragged) = self.commit(target);
            return Release::Commit { width, dragged };
        }
        self.show(raw);
        self.target = Some(target);
        Release::Spring {
            from: raw,
            to: target,
        }
    }

    /// The spring of a release came to rest: commit its target.
    pub fn settle(&mut self) -> Option<(f32, bool)> {
        let target = self.target.take()?;
        Some(self.commit(target))
    }

    /// `onPanResponderTerminate` (`:83`): commit the clamped width where it is.
    pub fn terminate(&mut self, b: ResizeBounds, saved: f32) -> (f32, bool) {
        self.target = None;
        let width = clamp_width(self.live.unwrap_or(saved), b);
        self.commit(width)
    }
}

/// `ResizeHandle` (`ResizeHandle.tsx:13-35`): an 8 point strip from under the header to the bottom, on the edge
/// beside the page, with the column cursor. A drag resizes and a double click restores the default width.
pub fn handle<S: 'static>(right: bool) -> El {
    let (left, right_edge) = if right {
        (Some(-HANDLE_HALF), None)
    } else {
        (None, Some(-HANDLE_HALF))
    };
    el().key("sidebar-resize-handle")
        .pin(left, Some(HANDLE_TOP), right_edge, Some(0.0))
        .w(HANDLE_WIDTH)
        .cursor(Cursor::ResizeColumn)
        .label("Resize sidebar")
        .on_drag(|_: &mut S, d: &mut Drag, tx: &mut Tx| {
            let phase = (!d.cancelled()).then_some(d.phase);
            let (from_edge, dx, clicks) = (d.x - HANDLE_HALF, d.dx, d.clicks);
            update(|f| f.resize(phase, from_edge, dx, clicks));
            // The width follows the pointer at once; only the release springs.
            if phase != Some(Phase::Up) {
                tx.instant();
            }
        })
}
