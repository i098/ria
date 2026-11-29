// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/StyleScenes.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The interface style scenes: the glass or classic style stage, scaled to cover the preview (A-256).

use rune::{El, el};

use crate::onboarding::preview_kit::scene::SceneProps;
use crate::onboarding::preview_kit::style_preview::{STAGE, StyleChoice, style_stage};

/// `interfaceStyle(glass)` (StyleScenes.tsx:5-15).
fn interface_style(sp: &SceneProps, glass: bool) -> El {
    let g = sp.g;
    let scale = (g.w * g.s / STAGE.0).max(g.h * g.s / STAGE.1);
    el().pin(Some(0.0), Some(0.0), None, None)
        .size(STAGE.0, STAGE.1)
        .offset(STAGE.0 * (scale - 1.0) / 2.0, STAGE.1 * (scale - 1.0) / 2.0)
        .scale(scale)
        .child(style_stage(&sp.look, StyleChoice { glass, tint: 0.0 }))
}

/// `interfaceStyle(true)`.
pub fn style_glass(sp: &SceneProps) -> El {
    interface_style(sp, true)
}

/// `interfaceStyle(false)`.
pub fn style_classic(sp: &SceneProps) -> El {
    interface_style(sp, false)
}
