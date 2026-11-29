// Ported from ardia apps/browser/src/components/window/TabPane.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab pane of Ardia's `components/window/` (issue #324): the pane of one tab with its bars, its page slot,
//! its warm and covered states and its crashed and unresponsive overlays. [`view`] is the screen of the route
//! `tab-pane`; `RIA_PANE` seeds the placeholder of [`state`].

pub mod overlays;
pub mod state;
pub mod tab_pane;
pub mod web_view;

pub use tab_pane::view;
