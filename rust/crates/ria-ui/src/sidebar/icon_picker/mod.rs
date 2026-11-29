// Ported from ardia apps/browser/src/components/sidebar/IconPicker.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sidebar Change Icon picker (issue #253): the wrapper that opens the panel of `crate::icon_picker` for a tab,
//! a group or a live folder, and the sidebar overlay host.
//!
//! - [`picker`]: target, placement beside the sidebar, actions and writes.
//! - [`overlays`]: the mount list of `Overlays.tsx`.
//! - [`placeholder`]: the targets and icons, until the sidebar stores land.

pub mod overlays;
pub mod picker;
pub mod placeholder;

pub use picker::view;
