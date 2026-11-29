// Ported from ardia apps/browser/src/components/window/pageAnchors.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Where the prompts and panels of a page sit: under the site button or at the prompt surface, clamped into the
//! pane (`pageAnchors.ts:10-28`).
//!
//! Changes from Ardia: the anchor keeps only the left edge of the address field (`ToolbarGeometry.urlLeft`), the
//! one value of the toolbar geometry that the anchors read, so this file does not wait for the window geometry of
//! issue #313.

use crate::ui::theme::tokens::space;

const MARGIN: f32 = space::M;

pub use crate::ui::floating::POPOVER_MARGIN;

/// `PageAnchor` (`pageAnchors.ts:6`): `toolbar` is the left edge of the address field, `None` without a toolbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageAnchor {
    pub toolbar: Option<f32>,
    pub sidebar_right: bool,
}

/// `PageSurface` (`pageAnchors.ts:8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageSurface {
    Prompt,
    SiteButton,
}

/// `fitLeft` (`pageAnchors.ts:10`): `want`, clamped so `width` fits in `room` with the margin on both sides.
pub fn fit_left(want: f32, room: f32, width: f32) -> f32 {
    MARGIN.max(want.min(room - width - MARGIN))
}

fn sidebar_edge_want(sidebar_right: bool) -> f32 {
    if sidebar_right {
        f32::INFINITY
    } else {
        f32::NEG_INFINITY
    }
}

/// `pageSurfaceLeft` (`pageAnchors.ts:14-17`).
pub fn page_surface_left(
    anchor: PageAnchor,
    surface: PageSurface,
    pane_width: f32,
    width: f32,
) -> f32 {
    let want = match (anchor.toolbar, surface) {
        (None, _) => sidebar_edge_want(anchor.sidebar_right),
        (Some(_), PageSurface::SiteButton) => f32::INFINITY,
        (Some(url_left), PageSurface::Prompt) => url_left,
    };
    fit_left(want, pane_width, width)
}

/// `historyMenuLeft` (`pageAnchors.ts:19-21`).
pub fn history_menu_left(
    anchor: PageAnchor,
    under_button: f32,
    pane_width: f32,
    width: f32,
) -> f32 {
    let want = match anchor.toolbar {
        Some(_) => under_button,
        None => sidebar_edge_want(anchor.sidebar_right),
    };
    fit_left(want, pane_width, width)
}

/// `besidePeekSpan` (`pageAnchors.ts:25-28`): the left edge and the room of the popovers beside a peek that spans
/// `peek` (`from` is `-inf` for a peek from the left). `pane` is the pane's `(x, width)`.
pub fn beside_peek_span(
    peek: (f32, f32),
    card_left: f32,
    card_width: f32,
    pane: (f32, f32),
) -> (f32, f32) {
    let (pane_x, pane_width) = pane;
    if peek.0 != f32::NEG_INFINITY {
        return (
            f32::INFINITY,
            card_width.min(pane_x + pane_width).min(peek.0 - card_left),
        );
    }
    (pane_x.max(peek.1 - card_left) + MARGIN, card_width)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOOLBAR: PageAnchor = PageAnchor {
        toolbar: Some(120.0),
        sidebar_right: false,
    };

    #[test]
    fn prompts_sit_under_the_address_field_and_panels_at_the_site_button() {
        assert_eq!(
            page_surface_left(TOOLBAR, PageSurface::Prompt, 1000.0, 300.0),
            120.0
        );
        // The site button is at the right: the panel clamps to the right margin.
        assert_eq!(
            page_surface_left(TOOLBAR, PageSurface::SiteButton, 1000.0, 300.0),
            692.0
        );
    }

    #[test]
    fn without_a_toolbar_surfaces_go_to_the_sidebar_edge() {
        let left = PageAnchor {
            toolbar: None,
            sidebar_right: false,
        };
        let right = PageAnchor {
            toolbar: None,
            sidebar_right: true,
        };
        assert_eq!(
            page_surface_left(left, PageSurface::SiteButton, 1000.0, 300.0),
            MARGIN
        );
        assert_eq!(
            page_surface_left(right, PageSurface::Prompt, 1000.0, 300.0),
            692.0
        );
        assert_eq!(history_menu_left(left, 400.0, 1000.0, 300.0), MARGIN);
        assert_eq!(history_menu_left(TOOLBAR, 400.0, 1000.0, 300.0), 400.0);
    }

    #[test]
    fn a_narrow_pane_keeps_the_left_margin() {
        assert_eq!(fit_left(500.0, 200.0, 300.0), MARGIN);
    }

    #[test]
    fn popovers_move_beside_a_peek() {
        // A peek from the right ends the room at its left edge.
        assert_eq!(
            beside_peek_span((700.0, f32::INFINITY), 100.0, 900.0, (0.0, 1000.0)),
            (f32::INFINITY, 600.0)
        );
        // A peek from the left starts the popovers after its right edge.
        assert_eq!(
            beside_peek_span((f32::NEG_INFINITY, 400.0), 100.0, 900.0, (0.0, 1000.0)),
            (308.0, 900.0)
        );
    }
}
