// Ported from ardia apps/browser/src/components/onboarding/browserIcons.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `browserIcon`: the bundled mark of the browser, else none (the tile draws a globe).
//!
//! Changes from Ardia:
//! - The installed app's icon (`fileIcon`) is not read yet, so the bundled mark always answers.
//! - Ardia bundles nine PNG marks in `apps/browser/assets/browsers/`. The port copies no binary yet (as
//!   `favicon::site_icons` does, issue #222): each mark is a flat tile of the browser's brand colour, drawn in memory.
//!   shortcut: flat colour tiles, swap in the real marks when the build lane bundles assets.

use rune::image::Pixels;

use crate::favicon::site_icons::{BundledIcon, icon_pixels};

/// The brand colour of each bundled mark (`BUNDLED`, browserIcons.ts:4-14).
const BUNDLED: [(&str, [u8; 3]); 9] = [
    ("arc", [0xF2, 0x4E, 0x6B]),
    ("dia", [0x2A, 0x2A, 0x33]),
    ("chrome", [0x42, 0x85, 0xF4]),
    ("safari", [0x1B, 0x8E, 0xF2]),
    ("firefox", [0xFF, 0x71, 0x39]),
    ("zen", [0xF7, 0x6F, 0x53]),
    ("brave", [0xFB, 0x54, 0x2B]),
    ("edge", [0x0C, 0x8E, 0xD9]),
    ("helium", [0x6E, 0x56, 0xCF]),
];

/// `browserIcon` (browserIcons.ts:16-17).
pub fn browser_icon(id: &str) -> Option<Pixels> {
    BUNDLED.iter().find(|(b, _)| *b == id).map(|(_, rgb)| {
        icon_pixels(BundledIcon {
            variant: None,
            rgb: *rgb,
        })
    })
}

/// The corner of a drawn mark of `size` points: app icons are rounded squares.
pub fn icon_radius(size: f32) -> f32 {
    size * 0.225
}
