// Ported from ardia apps/browser/src/components/window/geometry.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The geometry of the card: the split of the panes (`geometry.ts:4-72`) and the toolbar of a pane
//! (`geometry.ts:74-109`).
//!
//! Changes from Ardia:
//! - The split view of issue #236 already ports `Rect`, `cut`, `splitGeometry`, `resize` and `evenPair`; this file
//!   gives them to the card from there, so one copy of the split math exists.
//! - `toolbarGeometry` keeps no cache: the value is four additions.

pub use crate::split_view::geometry::Rect;
pub use crate::split_view::placeholder::{
    Divider, DividerKind, SplitGeometry, even_pair, resize, split_geometry,
};
use crate::ui::theme::layout;

/// `ToolbarGeometry` (`geometry.ts:74-82`): the centres of the toolbar buttons and the left edge of the address
/// field, in the points of the pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarGeometry {
    pub sidebar_button: Option<f32>,
    pub back: f32,
    pub forward: f32,
    pub reload: f32,
    pub url_left: f32,
    /// The room at the right edge for the window captions.
    pub trailing: f32,
    pub card_radius: f32,
}

/// `GeometryOptions` (`geometry.ts:86`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GeometryOptions {
    pub sidebar_button: bool,
    pub trailing: f32,
    pub card_radius: f32,
}

/// `toolbarGeometry` (`geometry.ts:88-107`): without the sidebar button every control moves left by one slot.
pub fn toolbar_geometry(o: GeometryOptions) -> ToolbarGeometry {
    let [c0, c1, c2, c3] = layout::TOOLBAR_ICON_CENTERS;
    let shift = if o.sidebar_button { 0.0 } else { c1 - c0 };
    ToolbarGeometry {
        sidebar_button: o.sidebar_button.then_some(c0),
        back: c1 - shift,
        forward: c2 - shift,
        reload: c3 - shift,
        url_left: layout::BREADCRUMB_X - 8.0 - shift,
        trailing: o.trailing,
        card_radius: o.card_radius,
    }
}

/// `NO_TOOLBAR` (`geometry.ts:109`): the geometry of a pane without a toolbar.
pub const NO_TOOLBAR: ToolbarGeometry = ToolbarGeometry {
    sidebar_button: None,
    back: 21.0,
    forward: 21.0,
    reload: 21.0,
    url_left: 8.0,
    trailing: 0.0,
    card_radius: 0.0,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_controls_move_left_by_one_slot_without_the_sidebar_button() {
        let with = toolbar_geometry(GeometryOptions {
            sidebar_button: true,
            trailing: 60.0,
            card_radius: 7.0,
        });
        assert_eq!(
            (with.sidebar_button, with.back, with.forward, with.reload),
            (Some(21.0), 56.0, 92.0, 127.0)
        );
        assert_eq!(
            (with.url_left, with.trailing, with.card_radius),
            (145.0, 60.0, 7.0)
        );
        let without = toolbar_geometry(GeometryOptions::default());
        assert_eq!(
            (
                without.sidebar_button,
                without.back,
                without.forward,
                without.reload
            ),
            (None, 21.0, 57.0, 92.0)
        );
        assert_eq!(without.url_left, 110.0);
    }
}
