// Ported from ardia apps/browser/src/components/sidebar/Overlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SidebarOverlays` (`Overlays.tsx:14-30`): the layer over the window that mounts the sidebar's overlays, in
//! their order.
//!
//! Changes from Ardia:
//! - Each overlay is a route of the shell's overlay layer; [`host`] draws the routes of [`MOUNTS`] that show, and
//!   the shell gives the drawing of each route, because a screen never imports the shell.
//! - Rune settles a layout read by itself, so [`room`] is the `useSettled` size of `Overlays.tsx:17-18`.
//! - `startSidebarEffects` (`Overlays.tsx:19`) is not called: Ria has no sidebar effects store yet.

use rune::{Cx, El, el};

use crate::host::Host;
use crate::route::Route;

/// The key of the host element; [`room`] reads its size.
pub const HOST_KEY: &str = "sidebar-overlays";

/// The overlays of `Overlays.tsx:22-27`, bottom first: HoverCard, MeetingAlert, IconPicker, ProfileIconPicker,
/// SearchTabs, TabSwitcher.
pub const MOUNTS: [Route; 6] = [
    Route::SidebarHoverCard,
    Route::MeetingAlert,
    Route::SidebarIconPicker,
    Route::ProfileIconPicker,
    Route::SearchTabs,
    Route::TabSwitcher,
];

/// The routes of [`MOUNTS`] in `overlays`, in mount order.
pub fn mounted(overlays: &[Route]) -> Vec<Route> {
    MOUNTS
        .iter()
        .filter(|route| overlays.contains(route))
        .cloned()
        .collect()
}

/// The settled width and height of the host, once it has a layout.
pub fn room<S: Host>(cx: &Cx<S>) -> Option<[f32; 2]> {
    cx.layout_size(HOST_KEY)
}

/// The host (`Overlays.tsx:21-28`): it fills the window and takes no press itself (`pointerEvents="box-none"`), and
/// it draws each shown overlay with `draw`, the first at the bottom.
pub fn host<S: Host>(
    state: &S,
    cx: &mut Cx<S>,
    mut draw: impl FnMut(&S, Route, &mut Cx<S>) -> El,
) -> El {
    let shown = mounted(&state.ui().overlays);
    el().key(HOST_KEY)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .children(
            shown
                .into_iter()
                .map(|route| draw(state, route, cx))
                .collect::<Vec<_>>(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_mounts_in_ardia_order() {
        let shown = [
            Route::TabSwitcher,
            Route::Find,
            Route::SidebarIconPicker,
            Route::SidebarHoverCard,
        ];
        assert_eq!(
            mounted(&shown),
            [
                Route::SidebarHoverCard,
                Route::SidebarIconPicker,
                Route::TabSwitcher
            ]
        );
    }
}
