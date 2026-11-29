// Ported from ardia apps/browser/src/components/sidebar/HoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab and group hover card of the sidebar (issue #233): the tab card with its actions, the folder peek and
//! the group panel, over the placeholder stores of [`placeholder`].

pub mod address;
pub mod card;
pub mod group_panel;
pub mod placeholder;
pub mod summary;
pub mod tab_card;
#[cfg(test)]
mod tests;

pub use card::view;
