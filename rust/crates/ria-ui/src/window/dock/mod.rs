// Ported from ardia apps/browser/src/components/window/SidebarDock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The sidebar dock of issue #315: slide, peek, edge reveal and lights. [`view`] draws the route `WindowDock`.

pub mod check;
pub mod empty_peek;
pub mod lights;
pub mod motion;
pub mod peek;
pub mod sidebar_dock;
pub mod state;

pub use sidebar_dock::{toggle, view};
