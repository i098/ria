// Ported from ardia apps/browser/src/lib/platformFeatures.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placeholder for the platform and settings facts [`super::cap_centered_letter`] reads.
//!
//! Ardia reads the interface scale from `state/settings/interfaceScale` and the baseline-snap flag from
//! `lib/platformFeatures`. Ria has no settings store behind the UI yet (the UI goes first), so these functions return
//! fixed values until the settings store replaces them.

/// Port of `currentInterfaceScale()` (`state/settings/interfaceScale.ts`).
///
/// shortcut: fixed to 1.0, replace with the settings store when the interface-scale slice is wired in.
pub fn interface_scale() -> f64 {
    1.0
}

/// `PLATFORM_FEATURES.snapsTextBaselines` (`lib/platformFeatures.ts:52`).
///
/// shortcut: fixed to the macOS value `true`, replace with the platform feature table when Ria has one.
pub fn snaps_text_baselines() -> bool {
    true
}
