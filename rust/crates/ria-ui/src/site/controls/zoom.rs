// Ported from ardia apps/browser/src/components/site/ZoomControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The zoom of a page: the toolbar indicator, the 236-point zoom popover and the stepper that the popover and
//! the More rows of Site Controls share.
//!
//! Changes from Ardia:
//! - The zoom steps the fixture tab ([`Fixture::zoom_step`]), not a web view.
//! - The bubble closes on the fixture's clock: a hover change asks for a frame at the close time, and the view
//!   hides a bubble whose time ran out.

use std::time::Instant;

use rune::{El, Tx, row, text};

use super::fixture::{BUBBLE_CLOSE, Fixture, Tab, update};
use super::parts::field_button;
use crate::commands::catalog::Cmd;
use crate::commands::shortcuts::with_shortcut;
use crate::ui::controls::{Pill, Stepper};
use crate::ui::floating::popover::panel as metrics;
use crate::ui::floating::{Popover, PopoverWidth};
use crate::ui::theme::tokens::TABULAR_NUMS;
use crate::ui::theme::{Theme, ToolbarPalette, TypeSize, font, space};

/// `ZOOM_POPOVER_WIDTH` (ZoomControls.tsx:32).
pub const ZOOM_POPOVER_WIDTH: f32 = 236.0;
/// `ZOOM_BAR` (ZoomControls.tsx:50).
const ZOOM_BAR: f32 = 48.0;
/// The width of the inline percent of the stepper.
const PERCENT_W: f32 = 44.0;

/// `Math.abs(zoom - 1) < 0.001`.
pub fn actual_size(zoom: f32) -> bool {
    (zoom - 1.0).abs() < 0.001
}

/// `Math.round(zoom * 100)%`.
pub fn percent(zoom: f32) -> String {
    format!("{}%", (zoom * 100.0).round() as i32)
}

/// Whether the indicator shows (ZoomControls.tsx:15): off at actual size or in a quiet field, unless open.
pub fn indicator_shown(zoom: f32, quiet: bool, open: bool) -> bool {
    open || !(actual_size(zoom) || quiet)
}

/// The glyph of the indicator (ZoomControls.tsx:21).
pub fn indicator_icon(zoom: f32) -> &'static str {
    if actual_size(zoom) {
        "magnifyingglass"
    } else if zoom > 1.0 {
        "plus.magnifyingglass"
    } else {
        "minus.magnifyingglass"
    }
}

/// Whether the popover of `f` is open and not a bubble that ran out at `now`.
pub fn popover_open(f: &Fixture, now: Instant) -> bool {
    f.zoom.open && !(f.zoom.bubble && f.zoom.closes_at.is_some_and(|at| now >= at))
}

/// `ZoomIndicator` (ZoomControls.tsx:13-30). `None` when it does not show.
pub fn zoom_indicator<S: 'static>(
    theme: &Theme,
    palette: &ToolbarPalette,
    tab: &Tab,
    open: bool,
    quiet: bool,
) -> Option<El> {
    if !indicator_shown(tab.zoom, quiet, open) {
        return None;
    }
    Some(field_button(
        theme,
        "zoom",
        indicator_icon(tab.zoom),
        palette,
        open,
        None,
        format!("Zoom: {}", percent(tab.zoom)),
        |_: &mut S| {
            update(|f| {
                f.expire_bubble(Instant::now());
                if !f.closed_by_this_press(Instant::now()) {
                    f.toggle_zoom();
                }
            })
        },
        None,
    ))
}

/// `ZoomPanel` (ZoomControls.tsx:36-48): the zoom popover at `top`, `left` points from the leading edge. A bubble
/// is not modal, and a hover holds it open.
pub fn zoom_panel<S: 'static>(theme: &Theme, tab: &Tab, bubble: bool, top: f32, left: f32) -> El {
    let mut popover = Popover::<S>::new(PopoverWidth::Points(ZOOM_POPOVER_WIDTH), top).left(left);
    if !bubble {
        popover = popover.on_dismiss(|_: &mut S, _| update(|f| f.dismiss_zoom(Instant::now())));
    }
    let (id, zoom) = (tab.id.clone(), tab.zoom);
    popover.build("site-zoom", move || {
        let mut style = font(TypeSize::Body);
        style.features = TABULAR_NUMS;
        let reset = {
            let id = id.clone();
            Pill::chip("Reset").build(theme, move |_: &mut S| update(|f| f.zoom_step(&id, 0)))
        };
        row()
            .h(ZOOM_BAR)
            .pl(metrics::INSET)
            .pr((ZOOM_BAR - 28.0) / 2.0)
            .gap(space::M)
            .items_center()
            .on_hover_change(|_: &mut S, over, tx: &mut Tx| {
                update(|f| f.hover_zoom(over, Instant::now()));
                if !over {
                    tx.wake_after(BUBBLE_CLOSE);
                }
            })
            .child(
                text(format!("Zoom: {}", percent(zoom)))
                    .font(style)
                    .color(theme.roles.text_primary)
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(zoom_stepper::<S>(theme, &id, zoom, false))
            .child(reset)
    })
}

/// `ZoomStepper` (ZoomControls.tsx:54-72): minus and plus with their shortcut hints, and with `percent` the
/// percent between them, which resets on a press.
pub fn zoom_stepper<S: 'static>(theme: &Theme, tab: &str, zoom: f32, percent_shown: bool) -> El {
    let step = |by: i32| {
        let tab = tab.to_string();
        move |_: &mut S| update(|f| f.zoom_step(&tab, by))
    };
    let hint = |cmd: Cmd| cmd.spec().keys.first().copied();
    let minus =
        Stepper::new("minus", with_shortcut("Zoom Out", hint(Cmd::ZoomOut))).build(theme, step(-1));
    let plus =
        Stepper::new("plus", with_shortcut("Zoom In", hint(Cmd::ZoomIn))).build(theme, step(1));
    let mut stepper = row()
        .gap(if percent_shown { space::XXS } else { space::XS })
        .items_center()
        .child(minus);
    if percent_shown {
        let mut style = font(TypeSize::Small);
        style.features = TABULAR_NUMS;
        let tone = if actual_size(zoom) {
            theme.roles.text_secondary
        } else {
            theme.roles.text_primary
        };
        stepper = stepper.child(
            text(percent(zoom))
                .font(style)
                .color(tone)
                .align(rune::Align::Center)
                .w(PERCENT_W)
                .role("button")
                .label("Reset to 100%")
                .help("Reset to 100%")
                .on_press(step(0)),
        );
    }
    stepper.child(plus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indicator_hides_at_actual_size_unless_open() {
        assert!(!indicator_shown(1.0, false, false));
        assert!(indicator_shown(1.0, false, true));
        assert!(indicator_shown(1.25, false, false));
        assert!(!indicator_shown(1.25, true, false));
        assert_eq!(indicator_icon(1.0), "magnifyingglass");
        assert_eq!(indicator_icon(1.25), "plus.magnifyingglass");
        assert_eq!(indicator_icon(0.5), "minus.magnifyingglass");
        assert_eq!(percent(0.67), "67%");
    }

    #[test]
    fn a_bubble_past_its_time_is_closed() {
        let now = Instant::now();
        let mut f = super::super::fixture::site_controls_fixture();
        f.panel_open = false;
        f.zoom_changed_by_user(now);
        assert!(popover_open(&f, now));
        assert!(!popover_open(&f, now + BUBBLE_CLOSE));
        f.hover_zoom(true, now);
        assert!(popover_open(&f, now + BUBBLE_CLOSE));
    }
}
