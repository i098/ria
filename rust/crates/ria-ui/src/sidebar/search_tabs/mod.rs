// Ported from ardia apps/browser/src/components/sidebar/SearchTabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Search Tabs (issue #232): the floating panel that searches the open and the recently closed tabs.
//!
//! - [`panel`]: the press layer, the panel and its field.
//! - [`result_row`]: a result row and the section list.
//! - [`ranking`]: the section and ranking rules.
//! - [`placeholder`]: the rows and the actions, until the tabs store lands.

pub mod panel;
pub mod placeholder;
pub mod ranking;
pub mod result_row;

pub use panel::view;
