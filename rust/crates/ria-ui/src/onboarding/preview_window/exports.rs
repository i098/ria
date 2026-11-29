// Ported from ardia apps/browser/src/components/onboarding/previews/index.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the onboarding screens take from the previews (`previews/index.ts`).
//!
//! Changes from Ardia:
//! - `if (__DEV__) require("./Gallery")` is the debug-build check in [`super::gallery::view`].
//! - The owner of a mock window calls [`poll`] from its own poll, so the demo and badge clocks run.

pub use super::mock_window::{
    MockProfile, MockWindow, mock_window, poll, sample_mock_profile, sample_mock_settings,
};
pub use crate::onboarding::preview_kit::scene::{PREVIEW_IDS, PreviewId};
pub use crate::onboarding::preview_kit::style_preview::style_preview;
