// Ported from ardia apps/browser/src/components/onboarding/LayoutSteps.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The `layout` and `tabs` steps of the onboarding (`LayoutSteps.tsx`) and the tab layout picker card
//! (`Personalize.tsx`).

pub mod questions;
pub mod tab_picker;
#[cfg(test)]
mod tests;

pub use questions::view;
