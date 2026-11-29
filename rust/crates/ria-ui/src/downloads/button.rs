// Ported from ardia apps/browser/src/components/downloads/DownloadsButton.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The downloads button of the top strip and of the sidebar: it toggles the panel of its window and lights its
//! plate while the panel is open.
//!
//! Changes from Ardia:
//! - The button is found by its key ([`KEY`]) and Rune's window layout, not by a registry of views.
//! - The press that dismisses an open panel cannot reach the button: the panel is modal, so the outside press
//!   only closes it (`dismissDownloadsByPress`).

use rune::El;

use crate::commands::catalog::Cmd;
use crate::commands::shortcuts::with_shortcut;
use crate::sidebar::kit::geometry::SIDEBAR_FOOTER_DOWNLOADS;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{ButtonHit, Lit};
use crate::ui::theme::{RadiusName, Theme, radius};

use super::source::update;
use super::tokens::BUTTON_ICON;

/// The key of the visible downloads button; the panel reads its window rectangle.
pub const KEY: &str = "downloads-button";

/// `DOWNLOADS_HIT`: the 34 point press area of the sidebar footer, with the chrome radius.
fn hit() -> ButtonHit {
    let size = SIDEBAR_FOOTER_DOWNLOADS.size;
    ButtonHit {
        width: size,
        height: size,
        plate_x: 0.0,
        plate_y: 0.0,
        box_: Some(size),
        radius: Some(radius(RadiusName::Chrome)),
    }
}

/// `DownloadsButton`: the tooltip names the shortcut only while the panel is closed.
pub fn downloads_button<S: 'static>(theme: &Theme, lit: &Lit, open: bool) -> El {
    let mut button = IconButton {
        glyph: Some(BUTTON_ICON),
        ..IconButton::new("arrow.down.circle")
    }
    .hit(hit())
    .active(open)
    .toolbar();
    if !open {
        let hint = Cmd::Downloads.spec().keys.first().copied();
        button = button.tooltip(with_shortcut("Downloads", hint));
    }
    button
        .build(theme, lit, |_: &mut S, _| update(|f| f.toggle()), None)
        .key(KEY)
}
