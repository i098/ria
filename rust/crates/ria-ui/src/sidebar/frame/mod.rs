// Ported from ardia apps/browser/src/components/sidebar/Sidebar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The sidebar frame (issue #291) and the screen of `Route::Sidebar`: `frame` lays out the header, the profile
//! pages, the footer and the layers over them; the other modules are its parts.

pub mod drop_area;
pub mod edge_glow;
#[allow(clippy::module_inception)] // the issue names `frame/frame.rs`
pub mod frame;
pub mod ghost;
pub mod page;
pub mod pill;
pub mod resize;
pub mod reveal;
pub mod selected_row;
#[cfg(test)]
mod tests;

pub use frame::view;
