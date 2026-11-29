// Ported from ardia apps/browser/src/components/window/PageOverlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The overlays of a page (issue #314): the overlay host and the overlays of Ardia's `components/window/` folder,
//! the HUD plate, the loading pill, the control pill, the new tab notice, the frozen page, and the drop areas.
//! `state` is the placeholder store they read; `placeholder_slots` keeps the place of the overlays of other
//! folders. The route `PageOverlays` (`RIA_OPEN=page-overlays`) opens [`view`].

pub mod anchors;
pub mod control_pill;
pub mod frozen_page;
pub mod hud;
pub mod loading_pill;
pub mod new_tab_drop_area;
pub mod new_tab_notice;
pub mod page_overlays;
pub mod placeholder_slots;
pub mod state;
pub mod tab_drop_area;

pub use page_overlays::{PageOverlays, beside_peek_popovers, peek_page, view};
