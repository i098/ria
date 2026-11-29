// Ported from ardia apps/browser/src/components/window/FrozenPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The frozen page (`FrozenPage.tsx:9-27`): a tab whose live page shows in another window draws its last picture
//! here, covered by a wash. A press brings the tab to this window. During a pin handoff the window shows another
//! window's frozen copy (`frozen_handoff`).
//!
//! Changes from Ardia: `startPinHandoff` and `notePainted` belong to the pin store; the store that replaces the
//! placeholder starts the handoff and learns of the paint, because Rune reports no image load to a view.

use rune::{El, SurfaceFit, col, el};

use crate::ui::theme::use_theme;

use super::hud::window_colors;
use super::state::{with_store, with_store_mut};

/// The frozen picture of `tab`, or of this window's handoff, from `top` down; `None` when neither is frozen.
pub fn frozen_page<S: 'static>(window: &str, tab: Option<&str>, top: f32) -> Option<El> {
    let (frozen, picture) = with_store(|store| {
        let frozen = tab.is_some_and(|tab| store.frozen(tab));
        let pass = store.frozen_handoff(window);
        if !frozen && pass.is_none() {
            return None;
        }
        let copy = if frozen {
            tab.map(str::to_string)
        } else {
            pass.as_ref().map(|p| p.copy_id.clone())
        };
        let picture = copy
            .and_then(|id| store.frozen_frame(&id))
            .or_else(|| pass.and_then(|p| p.frame));
        Some((frozen, picture))
    })?;
    let wash = window_colors(use_theme().dark).frozen_wash;
    // The picture fills the room under `top`; the wash is its child, so both cover the same rect.
    let mut picture_el = el().key("ardia.pagePicture").w_full().grow(1.0);
    if let Some(pixels) = picture {
        picture_el = picture_el.pixels_fit(&pixels, SurfaceFit::Fill);
    }
    let picture_el = picture_el.child(el().w_full().h_full().fill(wash).inert());
    let tab = tab.map(str::to_string);
    Some(
        col()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .pt(top)
            .key("frozen-page")
            .label("Bring this tab to this window")
            .child(picture_el)
            .on_press(move |_: &mut S| {
                if let (true, Some(tab)) = (frozen, tab.as_deref()) {
                    with_store_mut(|store| store.activate(tab));
                }
            }),
    )
}
