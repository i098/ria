// Ported from ardia apps/browser/src/components/pages/dropTargets.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DropTargets` (`dropTargets.ts`): the rectangles of the rows and the tree folders a drag can drop on.
//!
//! Changes from Ardia:
//! - A target reports its rectangle through Rune's `on_drawn_layout` into [`DropTargets::report`], in window
//!   points, instead of a `ref` that `measureInWindow` reads. [`DropTargets::measure`] keeps the rectangles of the
//!   drag start, as Ardia measures once in `onDragStart`, so a dragged row that moves does not hit itself.
//! - A target that is no longer drawn keeps its last rectangle until the next [`DropTargets::forget`].

use std::collections::BTreeMap;

/// `Rect`: `[x, y, width, height]` in window points.
pub type Rect = [f32; 4];

/// A hit of [`DropTargets::hit`]: the data of the target, and where the point is down it, from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit<T> {
    pub key: String,
    pub data: T,
    pub rect: Rect,
    pub fraction: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DropTargets<T> {
    live: BTreeMap<String, (Rect, T)>,
    measured: Vec<(String, Rect, T)>,
}

impl<T> Default for DropTargets<T> {
    fn default() -> Self {
        DropTargets {
            live: BTreeMap::new(),
            measured: Vec::new(),
        }
    }
}

impl<T: Clone> DropTargets<T> {
    /// `ref(key, data)`: the target `key` is drawn at `rect`.
    pub fn report(&mut self, key: impl Into<String>, data: T, rect: Rect) {
        self.live.insert(key.into(), (rect, data));
    }

    /// Drop the targets whose key fails `keep`.
    pub fn forget(&mut self, keep: impl Fn(&str) -> bool) {
        self.live.retain(|key, _| keep(key));
    }

    /// `measure()`: keep the rectangles of now for the hits of the drag; an empty one is no target.
    pub fn measure(&mut self) {
        self.measured = self
            .live
            .iter()
            .filter(|(_, (r, _))| r[2] > 0.0 && r[3] > 0.0)
            .map(|(key, (rect, data))| (key.clone(), *rect, data.clone()))
            .collect();
    }

    /// `hit(x, y)`: the first measured target under the point.
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit<T>> {
        self.measured.iter().find_map(|(key, rect, data)| {
            let [rx, ry, w, h] = *rect;
            (x >= rx && x <= rx + w && y >= ry && y <= ry + h).then(|| Hit {
                key: key.clone(),
                data: data.clone(),
                rect: *rect,
                fraction: (y - ry) / h,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_reads_the_rectangles_of_the_drag_start() {
        let mut targets = DropTargets::default();
        targets.report("row:a", 'a', [0.0, 0.0, 100.0, 36.0]);
        targets.report("row:b", 'b', [0.0, 36.0, 100.0, 36.0]);
        targets.report("tree:x", 'x', [0.0, 0.0, 0.0, 0.0]);
        targets.measure();
        targets.report("row:a", 'a', [0.0, 200.0, 100.0, 36.0]);
        let hit = targets.hit(50.0, 45.0).unwrap();
        assert_eq!((hit.data, hit.fraction), ('b', 0.25));
        assert_eq!(targets.hit(50.0, 10.0).map(|h| h.data), Some('a'));
        assert_eq!(targets.hit(150.0, 10.0), None);
    }
}
