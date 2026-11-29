// Ported from ardia apps/browser/src/components/toolbar/AutoHideToolbar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `AutoHideToolbar`: the toolbar of a pane that hides while the page scrolls down. The bar lifts into a strip of
//! [`AUTO_HIDE_STRIP`] points that shows the host; a pointer on the strip peeks the bar, and a press reveals it.
//!
//! Changes from Ardia:
//! - The four `Animated.Value`s (`page`, `laid`, `bar`, `fade`) are the rest values of [`rest_step`], and Rune
//!   glides each drawn property to them over `TOOLBAR_MOTION.show` or `.hide` on `curve.enter`. Reduce Motion lands
//!   them at once (`motionStep` with `reduce`).
//! - The band translates and scales on Y to cover the strip; a flat fill does the same with one Y translation, so
//!   the band and its divider move by `-(H - STRIP)` together.
//! - The peek timers (`PEEK_DELAY` 150 ms, `UNPEEK_DELAY` 250 ms) are the delays of the peek glide: the store sets
//!   the peek at once and a newer glide cancels a delayed one, as `clearTimeout` does.
//! - `useMovedOnce` is not ported: a value at rest draws the same as no animation.

use rune::{Anim, AnimExt, El, Tx, el};

use super::state::{AUTO_HIDE_STRIP, address_field_shown_in, with_store, with_store_mut};
use crate::host::Host;
use crate::toolbar::bar::motion::{ToolbarMode, rest_step};
use crate::toolbar::bar::row::with_store_row;
use crate::toolbar::bar::state::Pane;
use crate::toolbar::bar::tokens::TOOLBAR_MOTION;
use crate::toolbar::bar::toolbar::{Geometry, pane_palette, toolbar};
use crate::ui::motion::curve;
use crate::ui::motion::source::reduce_motion;
use crate::ui::primitives::Text;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::shared::url::page_host_label;

/// `SHRINK` (AutoHideToolbar.tsx:25): the scale of the controls when the bar is away.
const SHRINK: f32 = 0.94;
/// `PEEK_DELAY` and `UNPEEK_DELAY` (AutoHideToolbar.tsx:23-24), in seconds.
const PEEK_DELAY: f32 = 0.15;
const UNPEEK_DELAY: f32 = 0.25;

/// The drawn values of a mode (`toolbarMotion` rest values): `page` 1 when the page is laid tall, `bar` 1 when the
/// bar is away, and `fade` the fade of the controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub page: f32,
    pub bar: f32,
    pub fade: f32,
}

/// The rest values of `mode` ([`rest_step`]).
pub fn drawn(mode: ToolbarMode) -> Drawn {
    let set = rest_step(mode).set;
    Drawn {
        page: set.page.unwrap_or(0.0),
        bar: set.bar.unwrap_or(0.0),
        fade: set.fade.unwrap_or(0.0),
    }
}

/// `Animated.interpolate` with clamped ends over the stops `(input, output)`.
pub fn interpolate(x: f32, stops: &[(f32, f32)]) -> f32 {
    let Some(&(first, out)) = stops.first() else {
        return x;
    };
    if x <= first {
        return out;
    }
    for pair in stops.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        if x <= x1 {
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    stops[stops.len() - 1].1
}

/// The opacity of the controls (AutoHideToolbar.tsx:197).
pub fn controls_opacity(fade: f32) -> f32 {
    interpolate(
        fade,
        &[(0.0, 1.0), (0.2, 0.45), (0.4, 0.15), (0.6, 0.0), (1.0, 0.0)],
    )
}

/// The opacity of the host label (AutoHideToolbar.tsx:198).
pub fn label_opacity(fade: f32) -> f32 {
    interpolate(fade, &[(0.0, 0.0), (0.5, 0.0), (1.0, 1.0)])
}

/// The glide to `mode`: `TOOLBAR_MOTION.show` when the bar comes back, else `.hide`, both on `curve.enter`; the
/// peek waits `PEEK_DELAY` and the end of a peek `UNPEEK_DELAY`. Reduce Motion lands at once.
fn glide(mode: ToolbarMode) -> Anim {
    if reduce_motion() == Some(true) {
        return Anim::INSTANT;
    }
    let ms = if mode == ToolbarMode::Collapsed {
        TOOLBAR_MOTION.hide
    } else {
        TOOLBAR_MOTION.show
    };
    let anim = Anim::from(curve::ENTER.tween(ms));
    match mode {
        ToolbarMode::Peeking => anim.delay(PEEK_DELAY),
        ToolbarMode::Collapsed => anim.delay(UNPEEK_DELAY),
        ToolbarMode::Shown => anim,
    }
}

/// `AutoHideToolbar` with its band (`AutoHideBackdrop`) and the page cover, over a sample page of `page_height`
/// points. `enabled` is `hideToolbarWhileScrolling`; `width` is the laid-out width of the row.
pub fn auto_hide<S: Host>(
    pane: &Pane,
    geometry: &Geometry,
    enabled: bool,
    width: Option<f32>,
    page_height: f32,
) -> El {
    let theme = use_theme();
    let palette = pane_palette(&theme, pane);
    let tab = pane.tab.clone();
    let mode = super::state::mode_of(&tab, enabled);
    let v = drawn(mode);
    let anim = glide(mode);
    let h = with_store_row(|r| r.height);
    let lift = -(h - AUTO_HIDE_STRIP) * v.bar;
    let cover = with_store(|s| s.page_cover(0.0));
    let cover_height = v.page * cover.per_page + v.bar * cover.per_bar;
    let cover_shift = interpolate(cover_height, &[(0.0, -cover.room), (cover.room, 0.0)]);
    let collapsed = mode == ToolbarMode::Collapsed;

    let band = el()
        .key(format!("auto-hide-band-{tab}"))
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(h)
        .fill(palette.background.unwrap_or(theme.card))
        .offset(0.0, lift)
        .offset_motion(anim)
        .inert();
    let divider = el()
        .key(format!("auto-hide-divider-{tab}"))
        .pin(Some(0.0), Some(h - 1.0), Some(0.0), None)
        .h(1.0)
        .fill(palette.divider)
        .offset(0.0, lift)
        .offset_motion(anim)
        .inert();
    let page_top = h - (h - AUTO_HIDE_STRIP) * v.page;
    let page = el()
        .key(format!("auto-hide-page-{tab}"))
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(page_height)
        .fill(theme.card)
        .offset(0.0, page_top)
        .offset_motion(anim)
        .inert();
    let page_cover = el()
        .key(format!("auto-hide-cover-{tab}"))
        .pin(Some(0.0), Some(AUTO_HIDE_STRIP), Some(0.0), None)
        .h(cover.room)
        .fill(theme.card)
        .offset(0.0, cover_shift)
        .offset_motion(anim)
        .inert();

    let leave_tab = tab.clone();
    let mut controls = el()
        .key(format!("auto-hide-controls-{tab}"))
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(h)
        .opacity(controls_opacity(v.fade))
        .opacity_motion(anim)
        .offset(
            0.0,
            interpolate(
                v.bar,
                &[(0.0, 0.0), (1.0, -((1.0 - SHRINK) * h) / 2.0 - 3.0)],
            ),
        )
        .offset_motion(anim)
        .scale(interpolate(v.bar, &[(0.0, 1.0), (1.0, SHRINK)]))
        .scale_motion(anim)
        .on_hover_change(move |_: &mut S, inside: bool, _: &mut Tx| {
            if !inside && super::state::mode_of(&leave_tab, true) == ToolbarMode::Peeking {
                with_store_mut(|s| s.set_peek(&leave_tab, false));
            }
        })
        .child(toolbar::<S>(
            pane,
            geometry,
            true,
            address_field_shown_in(mode),
            width,
        ));
    if collapsed {
        controls = controls.inert();
    }

    let host = page_host_label(&pane.url).unwrap_or_default();
    let (enter_tab, press_tab) = (tab.clone(), tab.clone());
    let mut label = el()
        .key(format!("auto-hide-label-{tab}"))
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(AUTO_HIDE_STRIP)
        .px(space::L)
        .center()
        .role("button")
        .label("Show Toolbar")
        .help("Show Toolbar")
        .opacity(label_opacity(v.fade))
        .opacity_motion(anim)
        .on_hover_change(move |_: &mut S, inside: bool, _: &mut Tx| {
            if inside && super::state::mode_of(&enter_tab, true) == ToolbarMode::Collapsed {
                with_store_mut(|s| s.set_peek(&enter_tab, true));
            }
        })
        .on_press_tx(move |_: &mut S, _: &mut Tx| with_store_mut(|s| s.reveal(&press_tab)))
        .child(
            Text::new(host)
                .size(TypeSize::Caption)
                .weight(WeightName::Medium)
                .color(palette.secondary)
                .lines(1)
                .build()
                .truncate_head(),
        );
    if !collapsed {
        label = label.inert();
    }

    el().key(format!("auto-hide-{tab}"))
        .w_full()
        .h(h + page_height)
        .clip_rounded(0.0)
        .child(page)
        .child(page_cover)
        .child(band)
        .child(divider)
        .child(controls)
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_values_follow_the_mode() {
        let shown = drawn(ToolbarMode::Shown);
        let collapsed = drawn(ToolbarMode::Collapsed);
        let peek = drawn(ToolbarMode::Peeking);
        assert_eq!((shown.page, shown.bar, shown.fade), (0.0, 0.0, 0.0));
        assert_eq!(
            (collapsed.page, collapsed.bar, collapsed.fade),
            (1.0, 1.0, 1.0)
        );
        assert_eq!((peek.page, peek.bar, peek.fade), (1.0, 0.0, 0.0));
    }

    #[test]
    fn the_controls_fade_before_the_label_shows() {
        assert_eq!(controls_opacity(0.0), 1.0);
        assert!((controls_opacity(0.2) - 0.45).abs() < 1e-6);
        assert!((controls_opacity(0.3) - 0.3).abs() < 1e-6);
        assert_eq!(controls_opacity(0.6), 0.0);
        assert_eq!(label_opacity(0.5), 0.0);
        assert!((label_opacity(0.75) - 0.5).abs() < 1e-6);
        assert_eq!(label_opacity(1.0), 1.0);
    }
}
