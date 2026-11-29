// Ported from ardia apps/browser/src/components/bookmarks/barSize.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The size of the bookmarks bar (`barSize.ts:1-5`). Ardia has one size; these are plain functions, not hooks.

use super::tokens::{BarSize, DEFAULT_BAR_SIZE};

/// `useBarSize`.
pub fn bar_size() -> BarSize {
    DEFAULT_BAR_SIZE
}

/// `useBookmarksBarHeight`: the height the window keeps for the bar, also for a layout placeholder.
pub fn bookmarks_bar_height() -> f32 {
    bar_size().height
}
