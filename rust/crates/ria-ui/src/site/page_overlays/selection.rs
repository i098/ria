// Ported from ardia apps/browser/src/components/site/SelectionPopover.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The selection search bar: a glass Search chip above or below the selected text.
//!
//! Changes from Ardia: the chip is the kit chip pill at the site footer height, because `ChipButton` of the site
//! controls (#304) is not on main; the show delay is Rune's enter delay on a bar keyed by the selection rectangle,
//! so a new selection starts a new delay.

use rune::{El, Spring, SpringPair, Transition, Vec2, el};

use super::fixture::{self, ClickModifiers, PageOverlays, Rect};
use crate::ui::controls::Pill;
use crate::ui::floating::{popover_surface, timing_spring};
use crate::ui::motion::duration;
use crate::ui::theme::{space, use_theme};

/// The press of the Search chip (`SelectionPopover.tsx:80`): the selected text and the click modifiers.
pub fn search(text: &str, modifiers: ClickModifiers) {
    fixture::with(|o| o.search(text, modifiers));
}

/// The tab view unmounts: clear its selection (`SelectionPopover.tsx:23`).
pub fn unmount() {
    fixture::with(|o| o.selection = None);
}

/// `selectionBar.showDelay` (`site/tokens.ts:51`), in milliseconds.
pub const SHOW_DELAY_MS: f32 = 150.0;
/// `SITE_PANEL.footerControl`.
const FOOTER_CONTROL: f32 = 26.0;
/// `SITE_PANEL.footerControl + 2 * space.xs`.
pub const HEIGHT: f32 = FOOTER_CONTROL + 2.0 * space::XS;
const GAP: f32 = 6.0;
/// The start scale of the open motion.
pub const START_SCALE: f32 = 0.94;
/// The start offset of the open motion, away from the anchor.
pub const START_SHIFT: f32 = 3.0;

/// The open motion (`SelectionPopover.tsx:37`, `:55-60`), A-204: `POPOVER_MOTION.open`, a fade and a scale from
/// 0.94 about the edge nearest the selection, moving 3 points in from the anchor side. It has no exit motion.
pub fn bar_transition(above: bool) -> Transition {
    Transition::scale_anchor(START_SCALE, Vec2::new(0.5, if above { 1.0 } else { 0.0 }))
        .combined(Transition::offset(
            0.0,
            if above { START_SHIFT } else { -START_SHIFT },
        ))
        .springs(SpringPair::new(timing_spring(duration::BASE), Spring::NONE))
}

/// `SelectionPopover` and `Bar` (`SelectionPopover.tsx:13-68`): the bar over the page area of `o`, or nothing.
pub fn bar<S: 'static>(o: &PageOverlays) -> Option<El> {
    let selection = o
        .selection_search
        .then_some(o.selection.as_ref())
        .flatten()?;
    let place = place(selection.rect, o.zoom, o.viewport, o.bar_width)?;
    let r = selection.rect;
    let text = selection.text.clone();
    let chip = Pill {
        height: Some(FOOTER_CONTROL),
        ..Pill::chip("Search").icon("magnifyingglass")
    }
    .build(&use_theme(), |_: &mut S| {})
    .help(tooltip(&o.engine, &text))
    .label(format!("Search {}", o.engine))
    .on_press_tx(move |_: &mut S, tx| search(&text, tx.mods()));
    let surface = popover_surface(true, || {
        el().h(HEIGHT).padding(space::XS).center_y().child(chip)
    });
    Some(
        el().key(format!("selection-bar-{},{}", r.x, r.y))
            .absolute(place.x, place.y)
            .opacity(if o.bar_width > 0.0 { 1.0 } else { 0.0 })
            .on_layout(|_: &mut S, [_, _, w, _]| {
                fixture::with(|o| {
                    if o.bar_width != w {
                        o.bar_width = w;
                    }
                })
            })
            .child(surface)
            .enter_delay(SHOW_DELAY_MS / 1000.0)
            .transition(bar_transition(place.above)),
    )
}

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
