// Ported from ardia apps/browser/src/components/ui/Swatch.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Swatch`: a colour disc that shows a ring when it is selected.
//!
//! Changes from Ardia:
//! - The caller says whether the pointer is over the swatch (`hovered`) and drives it with `on_hover_change`, as it does for a `ListRow`.
//! - The animated look scales a full-size disc instead of resizing it, so only the disc's transform changes while it moves.
//! - A hover change also moves the disc over the same 150 ms. Ardia changes the size of the disc at once on hover (Swatch.tsx:45).

use rune::{Color, El, el};

use crate::ui::motion::motion::{curve, duration};
use crate::ui::theme::tokens::{capsule, swatch};

use swatch::{INSET, RING, SIZE};
/// Swatch.tsx:9 (`LIVELY`): the disc insets from the outer edge at rest, on hover and with the ring showing.
const REST_INSET: f32 = INSET + RING;
const HOVER_INSET: f32 = RING + 1.0;
const SELECTED_INSET: f32 = 2.0 * (INSET + RING) - RING;
const REST_OPACITY: f32 = 0.85;

/// Swatch.tsx:8-52.
#[derive(Clone)]
pub struct Swatch {
    selected: bool,
    ring: Color,
    fill: Option<Color>,
    size: f32,
    animated: bool,
    hovered: bool,
    child: Option<El>,
}

impl Swatch {
    pub fn new(selected: bool, ring: Color) -> Swatch {
        Swatch {
            selected,
            ring,
            fill: None,
            size: SIZE,
            animated: false,
            hovered: false,
            child: None,
        }
    }
    pub fn fill(mut self, color: Color) -> Swatch {
        self.fill = Some(color);
        self
    }
    pub fn size(mut self, size: f32) -> Swatch {
        self.size = size;
        self
    }
    /// The lively look (A-020): the ring fades in and the disc grows and shrinks.
    pub fn animated(mut self) -> Swatch {
        self.animated = true;
        self
    }
    /// Only the animated look reads it.
    pub fn hovered(mut self, hovered: bool) -> Swatch {
        self.hovered = hovered;
        self
    }
    pub fn child(mut self, child: El) -> Swatch {
        self.child = Some(child);
        self
    }

    /// A disc of `size` with the fill and the child, centred.
    fn disc(&self, size: f32, radius: f32) -> El {
        let mut d = el().size(size, size).radius(radius).clip_rounded(radius);
        if let Some(fill) = self.fill {
            d = d.fill(fill);
        }
        match &self.child {
            Some(c) => d.center().child(c.clone()),
            None => d,
        }
    }

    /// Swatch.tsx:32-36: a ring only when selected, the disc inset by `INSET` inside it.
    fn build_static(&self, ends: f32) -> El {
        let ring = if self.selected {
            self.ring
        } else {
            Color::TRANSPARENT
        };
        let inner = self.size - 2.0 * INSET - 2.0 * RING;
        el().size(self.size, self.size)
            .radius(ends)
            .border(RING, ring)
            .padding(INSET + RING)
            .child(self.disc(inner, ends - INSET - RING))
    }

    pub fn build(self) -> El {
        let ends = capsule(self.size);
        if !self.animated {
            return self.build_static(ends);
        }
        // Swatch.tsx:39-52: the ring fades with `selected` over `duration::BASE` on `curve::ENTER`, the disc scales to its inset.
        let tween = curve::ENTER.tween(duration::BASE);
        let inset = if self.selected {
            SELECTED_INSET
        } else if self.hovered {
            HOVER_INSET
        } else {
            REST_INSET
        };
        let full = self.size - 2.0 * REST_INSET;
        let drawn = self.size - 2.0 * inset;
        let ring = el()
            .size(self.size, self.size)
            .radius(ends)
            .border(RING, self.ring)
            .opacity(if self.selected { 1.0 } else { 0.0 })
            .opacity_motion(tween)
            .pin(Some(0.0), Some(0.0), None, None);
        let disc = self
            .disc(full, ends)
            .scale(drawn / full)
            .scale_motion(tween)
            .opacity(if self.hovered || self.selected {
                1.0
            } else {
                REST_OPACITY
            });
        el().size(self.size, self.size)
            .center()
            .child(ring)
            .child(disc)
    }
}
