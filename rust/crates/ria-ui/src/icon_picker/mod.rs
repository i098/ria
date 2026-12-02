// Ported from ardia apps/browser/src/components/iconPicker/IconPickerPanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The icon picker (issue #231): the panel that sets the icon of a tab, a folder, a group or a profile.
//!
//! - [`panel`]: the press layer, the panel and its motion; [`panel::icon_picker_layer`] is the entry of every
//!   caller (`IconPickerLayer`).
//! - [`grid`]: the section rows, the cells and the jump buttons.
//! - [`place`]: `nearAnchor`, `clampLeft` and `clampTop`.
//! - [`search`]: the emoji search and the `symbol:` prefix.
//! - [`source`]: the placeholder icons, until the stores land.
//! - [`tokens`]: the metrics and colours.
//!
//! [`view`] draws `Route::IconPicker`: the picker of the placeholder tab, opened at the top centre.

pub mod grid;
pub mod panel;
pub mod place;
pub mod search;
pub mod source;
pub mod tokens;

use std::rc::Rc;

use rune::{Cx, El};

use crate::host::Host;
use crate::route::Route;
use panel::{PickerProps, icon_picker_layer};
use place::near_anchor;
use source::{PLACEHOLDER_TARGET, with_source};

/// Close `Route::IconPicker`.
fn close<S: Host>(s: &mut S) {
    s.ui_mut()
        .overlays
        .retain(|route| *route != Route::IconPicker);
}

/// The `IconPicker` overlay: the picker of the placeholder target, at the anchor of its source.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let (current, symbols, actions, anchor) = with_source(|source| {
        (
            source.current(PLACEHOLDER_TARGET),
            source.symbols(),
            source.actions(PLACEHOLDER_TARGET),
            source.anchor(PLACEHOLDER_TARGET),
        )
    });
    icon_picker_layer(
        state,
        cx,
        PickerProps {
            current,
            symbols,
            actions,
            // A choice sets the icon and closes the picker, as `setIcon` and `closeIconPicker` do.
            on_choose: Rc::new(|s: &mut S, icon| {
                with_source(|source| source.choose(PLACEHOLDER_TARGET, icon));
                s.ui_mut().icon_picker = Default::default();
                close(s);
            }),
            on_close: Rc::new(close::<S>),
            place_in: Rc::new(move |height, room| near_anchor(anchor, height, room)),
        },
    )
}
