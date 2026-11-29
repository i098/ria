// Ported from ardia apps/browser/src/components/ui/Glass.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The glass setting every floating part reads (`GlassLookContext`, `Glass.tsx:20-24`).
//!
//! Placeholder: a store replaces this file's bodies and deletes nothing in a screen. Ardia's provider gives the
//! glass setting of the settings store and the macOS 26 support probe (`isLiquidGlass`); Ria keeps one look in a
//! thread-local cell behind the same getter, and the gallery sets it with a switch to try both.

use std::cell::Cell;

use super::glass::GlassLook;

/// Glass off on every surface, no tint.
pub const PLACEHOLDER: GlassLook = GlassLook {
    controls: false,
    panes: false,
    tint: 0.0,
};

thread_local! {
    static LOOK: Cell<GlassLook> = const { Cell::new(PLACEHOLDER) };
}

/// The glass look of the window. Placeholder: later the glass setting and the support probe.
pub fn glass_look() -> GlassLook {
    LOOK.with(Cell::get)
}

/// Sets the glass look. In the gallery it is the switch that shows glass on.
pub fn set_glass_look(look: GlassLook) {
    LOOK.with(|cell| cell.set(look));
}
