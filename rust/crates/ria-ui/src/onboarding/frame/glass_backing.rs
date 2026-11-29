// Ported from ardia apps/browser/src/components/onboarding/GlassBacking.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The warm ring of a selected site tile (`IconRing`, `useImageRing`, `useSiteRing`).
//!
//! Changes from Ardia:
//! - Ardia samples the icon into a coloured `DockSelection` ring and warms it 500 ms after the tile shows. Until
//!   the favicon store and its ring cache land, the ring is a static 2 pt accent ring on the panel radius.
//! - [`site_ring`] answers whether a ring shows: glass is on, the tile asks for it, and the site has an icon.

use rune::{El, el};

use crate::favicon::site_icons::bundled_site_icon;
use crate::ui::floating::glass::{GlassSurface, use_glass};
use crate::ui::theme::{RadiusName, Theme, radius};

/// `RING_WIDTH` (GlassBacking.tsx:9).
pub const RING_WIDTH: f32 = 2.0;

/// `IconRing` (GlassBacking.tsx:12-31): the ring that fills its parent.
pub fn icon_ring(theme: &Theme) -> El {
    el().w_full()
        .h_full()
        .radius(radius(RadiusName::Panel))
        .continuous_corners()
        .border(RING_WIDTH, theme.accent)
        .inert()
}

/// `useSiteRing` (GlassBacking.tsx:49-55): whether the tile of `url` draws its ring while `shown`.
pub fn site_ring(url: &str, dark: bool, shown: bool) -> bool {
    shown && use_glass(GlassSurface::Controls) && bundled_site_icon(url, dark).is_some()
}
