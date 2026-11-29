// Ported from ardia apps/browser/src/components/window/WindowProfile.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The native profile view of the window: a zero-size view that tells the native layer which profile the window
//! shows, the tabs it selects, the switch id and the opened engines of the neighbour profiles
//! (`WindowProfile.tsx:8-21`).
//!
//! Changes from Ardia:
//! - Rune has no native profile view; the element carries the facts as its key, at zero size, for the mac host to
//!   read, and `onSwapped` telemetry has no client yet.
//! - `useNativeWindowProfile` and `useOpenedEngines` read the placeholder [`NativeProfile`] until the profiles store
//!   replaces it.

use rune::{El, el};

/// The facts of the native profile view (`WindowProfile.tsx:14-19`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeProfile {
    pub profile: String,
    /// The selected tabs of the window, as the native layer reads them.
    pub selection: String,
    /// `switchIdOf(windowId)`: the count of profile swaps in the window.
    pub switch_id: u32,
    /// The neighbour profiles whose engines opened.
    pub neighbours: Vec<String>,
}

impl Default for NativeProfile {
    fn default() -> NativeProfile {
        NativeProfile {
            profile: "profile-1".into(),
            selection: String::new(),
            switch_id: 0,
            neighbours: Vec::new(),
        }
    }
}

impl NativeProfile {
    /// The key the view carries: the facts in one line.
    pub fn key(&self) -> String {
        format!(
            "window-profile:{}:{}:{}:{}",
            self.profile,
            self.selection,
            self.switch_id,
            self.neighbours.join("+")
        )
    }
}

/// `WindowProfile` (`WindowProfile.tsx:8-21`): the view at zero size (`position: absolute, width: 0, height: 0`).
pub fn view(profile: &NativeProfile) -> El {
    el().key(profile.key()).absolute(0.0, 0.0).size(0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_carries_every_fact() {
        let profile = NativeProfile {
            selection: "tab-1".into(),
            switch_id: 2,
            neighbours: vec!["work".into(), "home".into()],
            ..NativeProfile::default()
        };
        assert_eq!(profile.key(), "window-profile:profile-1:tab-1:2:work+home");
    }
}
