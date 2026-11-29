// Ported from ardia apps/browser/src/components/site/SelectionPopover.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The selection search bar: a glass Search chip above or below the selected text.
//!
//! Not built yet: the glass `PopoverSurface` (#226) and the `ChipButton` of the site controls (#304), not on main.

use super::fixture::{self, ClickModifiers, PageSelection, Rect};

/// The selection the bar shows for: none when selection search is off (`SelectionPopover.tsx:14-15`).
pub fn shown_selection() -> Option<PageSelection> {
    fixture::with(|o| o.selection_search.then(|| o.selection.clone()).flatten())
}

/// The press of the Search chip (`SelectionPopover.tsx:80`): the selected text and the click modifiers.
pub fn search(text: &str, modifiers: ClickModifiers) {
    fixture::with(|o| o.search(text, modifiers));
}

/// The tab view unmounts: clear its selection (`SelectionPopover.tsx:23`).
pub fn unmount() {
    fixture::with(|o| o.selection = None);
}

/// `selectionBar.showDelay` (`site/tokens.ts:51`), in milliseconds.
pub const SHOW_DELAY_MS: u64 = 150;
/// `SITE_PANEL.footerControl + 2 * space.xs`.
pub const HEIGHT: f32 = 26.0 + 2.0 * 4.0;
const GAP: f32 = 6.0;
/// The start scale of the open motion.
pub const START_SCALE: f32 = 0.94;
/// The start offset of the open motion, away from the anchor.
pub const START_SHIFT: f32 = 3.0;

/// Where the bar draws (`SelectionPopover.tsx:39-46`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub above: bool,
}

/// The place of a bar `width` wide for the selection `r` at `zoom` in an `area`; `None` when the selection is
/// outside the viewport.
pub fn place(r: Rect, zoom: f32, area: (f32, f32), width: f32) -> Option<Place> {
    let top = r.y * zoom;
    let bottom = (r.y + r.height) * zoom;
    if bottom < 0.0 || top > area.1 {
        return None;
    }
    let above = top - GAP - HEIGHT >= 4.0;
    let y = if above {
        top - GAP - HEIGHT
    } else {
        (bottom + GAP).min(area.1 - HEIGHT - 4.0)
    };
    let center = (r.x + r.width / 2.0) * zoom;
    let x = (center - width / 2.0).min(area.0 - width - 8.0).max(8.0);
    Some(Place { x, y, above })
}

/// The tooltip of the Search chip (`SelectionPopover.tsx:72-78`).
pub fn tooltip(engine: &str, text: &str) -> String {
    let quoted = match text.char_indices().nth(40) {
        Some((cut, _)) => format!("{}…", text[..cut].trim_end()),
        None => text.to_owned(),
    };
    let normal = quoted.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("Search {engine} for “{normal}”")
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rect = Rect {
        x: 100.0,
        y: 100.0,
        width: 200.0,
        height: 20.0,
    };

    #[test]
    fn places_above_below_and_clamps() {
        let p = place(R, 1.0, (800.0, 600.0), 120.0).unwrap();
        assert_eq!(
            p,
            Place {
                x: 140.0,
                y: 60.0,
                above: true
            }
        );
        // No room above: below, under the zoomed bottom.
        let near = Rect { y: 10.0, ..R };
        assert_eq!(
            place(near, 2.0, (800.0, 600.0), 120.0).unwrap(),
            Place {
                x: 340.0,
                y: 66.0,
                above: false
            }
        );
        // Left and right edges clamp to 8.
        assert_eq!(
            place(
                Rect {
                    x: 0.0,
                    width: 10.0,
                    ..R
                },
                1.0,
                (800.0, 600.0),
                120.0
            )
            .unwrap()
            .x,
            8.0
        );
        assert_eq!(
            place(Rect { x: 790.0, ..R }, 1.0, (800.0, 600.0), 120.0)
                .unwrap()
                .x,
            672.0
        );
        // Outside the viewport: hidden.
        assert_eq!(
            place(Rect { y: -50.0, ..R }, 1.0, (800.0, 600.0), 120.0),
            None
        );
        assert_eq!(
            place(Rect { y: 700.0, ..R }, 1.0, (800.0, 600.0), 120.0),
            None
        );
    }

    #[test]
    fn tooltip_shortens_and_normalizes() {
        assert_eq!(tooltip("Google", "a  b\nc"), "Search Google for “a b c”");
        let long = "x".repeat(39) + " tail of the text";
        assert_eq!(
            tooltip("Bing", &long),
            format!("Search Bing for “{}…”", "x".repeat(39))
        );
    }
}
