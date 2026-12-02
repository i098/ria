// Ported from ardia apps/browser/src/components/extensions/ExtensionOverlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ExtensionOverlays` and `InstallDialogHost`: the popup, install request and pin dialog of one window.
//!
//! Changes from Ardia: the popup's key is the key of its element ([`super::action_popup::view`] keys it by
//! [`Popup::key`](super::fixture::Popup::key)), so a new extension, URL or open stamp makes a new popup, as React's
//! remount does. `InstallDialogHost` draws only while the fixture's Settings sheet shows; the fixture closes that
//! sheet when its request clears, where Ardia's host calls `onClosed`.

use rune::El;

use super::action_popup;
use super::fixture::{SETTINGS, SurfacesFixture};
use super::install::{install_dialog, pin_dialog};

/// `ExtensionOverlays` (`ExtensionOverlays.tsx:7-19`): what `window` shows over its page, popup first.
pub fn overlays<S: 'static>(f: &SurfacesFixture, window: &str) -> Vec<El> {
    let mut layers = Vec::new();
    if let Some(popup) = f.popup_for(window) {
        layers.push(action_popup::view::<S>(f, popup));
    }
    if let Some(request) = f.install_for(window) {
        layers.push(install_dialog::<S>(request));
    }
    if f.pin_for(window) {
        layers.push(pin_dialog::<S>(&f.window_extensions()));
    }
    layers
}

/// `InstallDialogHost` (`ExtensionOverlays.tsx:21-28`): the install request of the Settings window, in its sheet.
pub fn install_dialog_host<S: 'static>(f: &SurfacesFixture) -> Option<El> {
    if !f.utility_sheet {
        return None;
    }
    f.install_for(SETTINGS).map(install_dialog::<S>)
}
