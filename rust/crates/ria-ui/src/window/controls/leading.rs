// Ported from ardia apps/browser/src/components/window/LeadingWindowControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `LeadingWindowControls`: the place for window buttons that a platform draws at the leading edge. Ardia's view
//! draws nothing on every platform it ships, and so does this one.
//!
//! Changes from Ardia: the window id is not a prop; Ria reads the window from the store.

use rune::El;

/// `LeadingWindowControlsProps` (`LeadingWindowControls.tsx:1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeadingWindowControlsProps {
    pub size: f32,
    pub center_y: Option<f32>,
    pub maximizable: Option<bool>,
}

/// `LeadingWindowControls` (`LeadingWindowControls.tsx:3-5`).
pub fn leading_window_controls(_props: LeadingWindowControlsProps) -> Option<El> {
    None
}
