// Ported from ardia apps/browser/src/components/window/BrowserWindowControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `browserWindowControls`: the placed window controls of a browser window, and the leading controls.
//!
//! Changes from Ardia: the window id, the place, the pane chrome and the site palette come from the placeholder
//! store of [`super::state`]. The fades are numbers that Rune tweens (see [`super::window`]).

use ria_state::shared::window_chrome::WINDOW_CONTROLS;
use rune::El;

use super::leading::{LeadingWindowControlsProps, leading_window_controls};
use super::state::{ControlsHost, with_store};
use super::window::{Ink, WindowControls, controls_shown, row_fade, strip_fade, window_controls};
use crate::host::{Host, STRIP_HEIGHT};
use crate::ui::theme::{toolbar_palette, use_theme, with_tint_ink};

/// `browserWindowControls` (`BrowserWindowControls.tsx:14-20`): the placed controls and the leading controls, or
/// nothing where the system draws the window buttons.
pub fn browser_window_controls<S: Host>() -> Vec<El> {
    if !controls_shown() {
        return Vec::new();
    }
    let mut placed = placed_controls::<S>();
    placed.extend(placed_leading_controls());
    placed
}

/// `PlacedLeadingControls` (`BrowserWindowControls.tsx:22-26`).
fn placed_leading_controls() -> Option<El> {
    let small = with_store(|store| store.small());
    let size = if small {
        WINDOW_CONTROLS.small
    } else {
        WINDOW_CONTROLS.regular
    };
    leading_window_controls(LeadingWindowControlsProps {
        size: size as f32,
        center_y: None,
        maximizable: None,
    })
}

/// `PlacedControls` (`BrowserWindowControls.tsx:28-44`).
fn placed_controls<S: Host>() -> Vec<El> {
    let (place, leading, inset) =
        with_store(|store| (store.place(), store.leading(), store.inset()));
    let Some(place) = place else {
        return Vec::new();
    };
    if place.host == ControlsHost::Toolbar {
        return toolbar_controls::<S>(place.center_y, place.size);
    }
    with_tint_ink(|| {
        window_controls::<S>(WindowControls {
            menu: true,
            leading,
            inset,
            ..WindowControls::new(place.center_y, place.size)
        })
    })
    .into_iter()
    .collect()
}

/// `ToolbarControls` (`BrowserWindowControls.tsx:46-70`): the row over the toolbar in the site's ink and, while a
/// pane is live, the strip-height row that takes its place as the toolbar collapses (A-077).
fn toolbar_controls<S: Host>(center_y: f32, size: f32) -> Vec<El> {
    let (site, frame, fade, collapsed) = with_store(|store| {
        (
            store.site_color(),
            store.frame_inset(),
            store.toolbar_fade(),
            store.collapsed(),
        )
    });
    let palette = toolbar_palette(&use_theme(), site);
    let ink = Ink {
        icon: palette.icon,
        hover: palette.hover,
        pressed: palette.pressed,
    };
    let row = window_controls::<S>(WindowControls {
        menu: true,
        ink: Some(ink),
        opacity: fade.map_or(1.0, row_fade),
        hidden: collapsed,
        ..WindowControls::new(center_y, size)
    });
    let strip = fade.and_then(|fade| {
        window_controls::<S>(WindowControls {
            menu: true,
            ink: Some(ink),
            opacity: strip_fade(fade),
            hidden: !collapsed,
            key: "window-controls-strip",
            ..WindowControls::new(frame + STRIP_HEIGHT / 2.0, WINDOW_CONTROLS.strip as f32)
        })
    });
    row.into_iter().chain(strip).collect()
}
