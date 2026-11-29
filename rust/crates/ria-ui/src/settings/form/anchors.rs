// Ported from ardia apps/browser/src/components/settings/anchors.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The anchors that Settings search scrolls to: each shown `Anchor` with an id, and where it lies.
//!
//! Changes from Ardia:
//! - Ardia keeps the native view of each mounted anchor. Rune has no view handle and no unmount hook, so an anchor
//!   keeps its laid-out rectangle, and "mounted" means "built by the last view": the view that draws the anchors
//!   calls [`begin_frame`] first, and that drops each anchor that the view before did not build.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::settings::index::SettingId;

#[derive(Clone, Copy, Default)]
struct Anchored {
    /// The frame that last built the anchor.
    frame: u64,
    /// Where the anchor lies in the window: x, y, width, height.
    rect: Option<[f32; 4]>,
}

thread_local! {
    static FRAME: Cell<u64> = const { Cell::new(0) };
    static ANCHORS: RefCell<HashMap<SettingId, Anchored>> = RefCell::new(HashMap::new());
}

/// Start a view that draws anchors: an anchor that the previous view did not build is unmounted.
pub fn begin_frame() {
    let last = FRAME.with(|f| f.replace(f.get() + 1));
    ANCHORS.with(|a| a.borrow_mut().retain(|_, anchored| anchored.frame >= last));
}

/// `registerAnchor` (anchors.ts:7-11): the anchor `id` is mounted in this view.
pub fn register_anchor(id: SettingId) {
    let frame = FRAME.with(Cell::get);
    ANCHORS.with(|a| a.borrow_mut().entry(id).or_default().frame = frame);
}

/// Record where the mounted anchor `id` lies, from its layout.
pub fn place_anchor(id: SettingId, rect: [f32; 4]) {
    ANCHORS.with(|a| {
        if let Some(anchored) = a.borrow_mut().get_mut(&id) {
            anchored.rect = Some(rect);
        }
    });
}

/// `anchorView` (anchors.ts:5): where the mounted anchor `id` lies, once laid out.
pub fn anchor_view(id: SettingId) -> Option<[f32; 4]> {
    ANCHORS.with(|a| a.borrow().get(&id).and_then(|anchored| anchored.rect))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_anchor_the_last_view_did_not_build_unmounts() {
        let id = SettingId::TabsAutoHideTabs;
        begin_frame();
        register_anchor(id);
        place_anchor(id, [1.0, 2.0, 3.0, 4.0]);
        begin_frame();
        assert_eq!(anchor_view(id), Some([1.0, 2.0, 3.0, 4.0]));
        // This view does not build it.
        begin_frame();
        assert_eq!(anchor_view(id), None);
        // Layout of an anchor that is not mounted records nothing.
        place_anchor(id, [0.0; 4]);
        assert_eq!(anchor_view(id), None);
    }
}
