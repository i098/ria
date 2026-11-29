// Ported from ardia apps/browser/src/components/window/WindowOverlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `windowOverlays` (`WindowOverlays.tsx:3`): the overlays of the window, as they are.

use rune::El;

/// The overlay list, unchanged: the root a platform can wrap the window overlays in.
pub fn window_overlays(children: Vec<El>) -> Vec<El> {
    children
}
