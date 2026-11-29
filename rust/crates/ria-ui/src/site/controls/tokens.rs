// Ported from ardia apps/browser/src/components/site/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The site tile colours (`useSiteTokens`, tokens.ts:4-28) and the caution colour of a connection
//! (`connectionColor`, tokens.ts:30).
//!
//! Changes from Ardia: the card badges, the notice and selection-bar metrics of tokens.ts belong to the site prompts
//! (issue #305) and are not ported here.

use rune::Color;

use crate::ui::theme::tokens::from_srgb;

/// The fills of the tiles of a site panel in one mode (tokens.ts:4-24).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SiteTokens {
    pub tile: Color,
    pub tile_hover: Color,
    pub tile_pressed: Color,
    pub tile_stroke: Color,
    pub certificate_well: Color,
}

const fn white(a: f32) -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a,
    }
}

const fn black(a: f32) -> Color {
    Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a,
    }
}

const DARK: SiteTokens = SiteTokens {
    tile: white(0.07),
    tile_hover: white(0.11),
    tile_pressed: white(0.16),
    tile_stroke: white(0.08),
    certificate_well: white(0.05),
};

const LIGHT: SiteTokens = SiteTokens {
    tile: black(0.0525),
    tile_hover: black(0.0825),
    tile_pressed: black(0.12),
    tile_stroke: black(0.06),
    certificate_well: black(0.04),
};

/// `useSiteTokens` (tokens.ts:26-28).
pub fn site_tokens(dark: bool) -> SiteTokens {
    if dark { DARK } else { LIGHT }
}

/// `connectionColor.caution` (tokens.ts:30): `#F2B33D`.
pub fn caution() -> Color {
    from_srgb([242.0, 179.0, 61.0], 1.0)
}
