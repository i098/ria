// Ported from ardia apps/browser/src/components/glyph/CapCenteredLetter.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The glyph folder of Ardia (`apps/browser/src/components/glyph`): one module per file.

pub mod cap_centered_letter;
pub mod source;

pub use cap_centered_letter::{
    InkPlace, LineMetrics, cap_centered_letter, ink_centered, metrics_for, retina_snapped,
};
