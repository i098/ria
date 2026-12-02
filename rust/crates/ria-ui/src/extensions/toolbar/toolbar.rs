// Ported from ardia apps/browser/src/components/extensions/ToolbarExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The extension controls of one toolbar (`ToolbarExtensions`, `ToolbarExtensions.tsx:42-132`): the Cast button while
//! casting, the pinned buttons that fit, the overflow button, or a fallback anchor when there is nothing to show.
//!
//! Changes from Ardia:
//! - The parent places the controls in its row; Ardia places them with `top` and `right`.
//! - A limit of `usize::MAX` stands for Ardia's `Infinity`.

use rune::{El, el, row};

use super::anchors::{self, ANY_SLOT, measured};
use super::button::{Reorder, cast_button, extension_button};
use super::fixture::{CastRoute, Extension, Fixture, toolbar_order};
use super::overflow::OverflowButton;
use super::tokens::GAP;
use crate::ui::theme::use_toolbar_row;

/// What a toolbar shows (`useToolbarExtensions`, `ToolbarExtensions.tsx:42-53`).
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub pinned: Vec<Extension>,
    pub hidden: Vec<Extension>,
    pub overflow: bool,
    pub routes: Vec<CastRoute>,
}

/// The controls of `window` for room of `limit` controls: Cast takes one slot while casting, and overflow takes the
/// last slot when not every pinned extension fits.
pub fn toolbar_extensions(f: &Fixture, window: &str, limit: usize) -> Shown {
    let all = toolbar_order(&f.window_extensions(window));
    let routes = f.routes(window).to_vec();
    let room = limit.saturating_sub(usize::from(!routes.is_empty()));
    let overflow = all.len() > room;
    let pinned: Vec<Extension> = if overflow {
        all[..room.saturating_sub(1)].to_vec()
    } else {
        all.clone()
    };
    let hidden = if pinned.is_empty() {
        Vec::new()
    } else {
        all[pinned.len()..].to_vec()
    };
    Shown {
        pinned,
        hidden,
        overflow,
        routes,
    }
}

/// `useToolbarExtensionsWidth` (`ToolbarExtensions.tsx:57-62`): the width the controls take. With no control that is
/// the width of the fallback anchor, which takes a place in the row here; Ardia places it over the toolbar.
pub fn toolbar_extensions_width(f: &Fixture, window: &str, limit: usize) -> f32 {
    let shown = toolbar_extensions(f, window, limit);
    let count =
        shown.pinned.len() + usize::from(shown.overflow) + usize::from(!shown.routes.is_empty());
    count.max(1) as f32 * (use_toolbar_row().extension_button + GAP) - GAP
}

/// `TabToolbarExtensions` (`ToolbarExtensions.tsx:78-122`).
pub fn toolbar<S: 'static>(f: &Fixture, window: &str, tab: &str, limit: usize) -> El {
    let Shown {
        pinned,
        hidden,
        overflow,
        routes,
    } = toolbar_extensions(f, window, limit);
    if pinned.is_empty() && !overflow && routes.is_empty() {
        anchors::sweep(window, tab, &[ANY_SLOT]);
        return empty_anchor::<S>(window, tab);
    }
    let mut mounted: Vec<&str> = pinned.iter().map(|x| x.id.as_str()).collect();
    if overflow {
        mounted.push(ANY_SLOT);
    }
    anchors::sweep(window, tab, &mounted);
    let pitch = use_toolbar_row().extension_button + GAP;
    let reorderable = f.reorderable(window);
    let reorder = (reorderable && pinned.len() > 1).then(|| Reorder {
        count: pinned.len(),
        pitch,
        drag: f.drag(window).cloned(),
    });
    let mut controls = row().gap(GAP);
    if !routes.is_empty() {
        controls = controls.child(cast_button::<S>(window, &routes));
    }
    if !pinned.is_empty() {
        let slots = pinned.iter().enumerate().map(|(index, ext)| {
            extension_button::<S>(
                ext,
                index,
                pitch,
                reorder.as_ref(),
                window,
                tab,
                f.fetched(tab, &ext.id),
                f.popup_open(window, &ext.id),
            )
        });
        controls = controls.child(
            el().size(pinned.len() as f32 * pitch - GAP, pitch - GAP)
                .children(slots),
        );
    }
    if overflow {
        let hidden = if reorderable { hidden } else { Vec::new() };
        controls = controls.child(OverflowButton::new(window, tab, hidden).build::<S>());
    }
    controls
}

/// `EmptyAnchor` (`ToolbarExtensions.tsx:128-132`): a button-sized slot that takes no input, so a popup the page opens
/// still has an anchor.
fn empty_anchor<S: 'static>(window: &str, tab: &str) -> El {
    let side = use_toolbar_row().extension_button;
    measured::<S>(
        el().key(format!("toolbar-anchor-{window}-{tab}"))
            .size(side, side)
            .inert(),
        window,
        tab,
        ANY_SLOT,
    )
}

#[cfg(test)]
mod tests {
    use super::super::fixture::toolbar_extensions_fixture;
    use super::*;

    fn ids(list: &[Extension]) -> Vec<&str> {
        list.iter().map(|x| x.id.as_str()).collect()
    }

    #[test]
    fn controls_fit_the_room_with_cast_and_overflow_slots() {
        let f = toolbar_extensions_fixture();
        let wide = toolbar_extensions(&f, "wide", usize::MAX);
        assert_eq!(wide.pinned.len(), 6);
        assert!(!wide.overflow && wide.hidden.is_empty() && wide.routes.len() == 1);
        // Four slots: Cast, two pinned, overflow.
        let tight = toolbar_extensions(&f, "wide", 4);
        assert_eq!(ids(&tight.pinned), ["ublock", "pass"]);
        assert_eq!(
            ids(&tight.hidden),
            ["notes", "dark", "grammar", "translate"]
        );
        assert!(tight.overflow);
        // One slot without Cast: only the overflow button, and nothing hidden behind it.
        let one = toolbar_extensions(&f, "narrow", 1);
        assert!(one.pinned.is_empty() && one.hidden.is_empty() && one.overflow);
        let empty = toolbar_extensions(&f, "empty", usize::MAX);
        assert!(empty.pinned.is_empty() && !empty.overflow && empty.routes.is_empty());
    }

    #[test]
    fn an_empty_toolbar_is_one_button_wide_for_its_fallback_anchor() {
        let f = toolbar_extensions_fixture();
        let button = use_toolbar_row().extension_button;
        assert_eq!(toolbar_extensions_width(&f, "empty", usize::MAX), button);
        // Cast, two pinned and overflow: four buttons and three gaps.
        assert_eq!(
            toolbar_extensions_width(&f, "wide", 4),
            4.0 * (button + GAP) - GAP
        );
    }
}
