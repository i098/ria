// Ported from ardia apps/browser/src/components/onboarding/LookStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The `look` step of the onboarding (`LookStep.tsx`): colour, appearance, style, frame, site colour and the
//! finishing touches.

pub mod look_step;
#[cfg(test)]
mod tests;

pub use look_step::view;
