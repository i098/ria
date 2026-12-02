// Ported from ardia apps/browser/src/components/settings/panes/FrameSlider.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `FrameSlider` and `TabCornersSlider`: an amount slider with its value at the trailing edge.
//!
//! Changes from Ardia: the leading child is an `Option<El>`; the stores are the placeholders of `placeholder.rs`.

use ria_state::kernel::Number;
use ria_state::shared::tab_corners::{TAB_CORNERS, tab_corners_control};
use rune::{Align, El, el, row};

use super::placeholder::{
    AppearanceSettingsSource, placeholder_appearance_settings, placeholder_theme_corner_radius,
    update_settings,
};
use crate::settings::theme::amount_slider;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, use_theme};

/// `FRAME_SLIDER_WIDTH` (FrameSlider.tsx:10).
const FRAME_SLIDER_WIDTH: f32 = 160.0;
/// `FRAME_VALUE_WIDTH` (FrameSlider.tsx:11).
const FRAME_VALUE_WIDTH: f32 = 36.0;

thread_local! {
    static FOLLOW_THEME: Lit = Lit::new(false);
}

/// `FrameSlider` (FrameSlider.tsx:14-26): `leading`, a slider of `position` from 0 to 1, and `label`.
pub fn frame_slider<S: 'static>(
    position: f64,
    tooltip: String,
    label: String,
    leading: Option<El>,
    on_change: impl Fn(&mut S, f64) + 'static,
) -> El {
    row()
        .gap(space::M)
        .items_center()
        .children(leading)
        .child(el().w(FRAME_SLIDER_WIDTH).child(amount_slider::<S>(
            position,
            Some(tooltip),
            move |s, v, _| on_change(s, v),
        )))
        .child(
            Text::new(label)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build()
                .align(Align::End)
                .w(FRAME_VALUE_WIDTH),
        )
}

/// `TabCornersSlider` (FrameSlider.tsx:28-37): the tab corners in force, and a way back to the theme's.
pub fn tab_corners_slider<S: 'static>() -> El {
    let chosen = placeholder_appearance_settings()
        .settings()
        .tab_corner_radius
        .map(|n| n.0);
    // `withTabCorners`: a chosen radius replaces the theme's.
    let in_force = chosen.unwrap_or_else(placeholder_theme_corner_radius);
    let control = tab_corners_control(in_force, chosen);
    let follow = (!control.follows_theme).then(|| {
        let lit = FOLLOW_THEME.with(Lit::clone);
        IconButton::new("arrow.uturn.backward")
            .size(IconSize::M)
            .tooltip("Follow the Theme")
            .build(
                &use_theme(),
                &lit,
                |_: &mut S, _| update_settings(|s| s.tab_corner_radius = None),
                None,
            )
    });
    frame_slider::<S>(
        control.position,
        format!("{in_force} pt"),
        control.label,
        follow,
        |_, v| {
            let corners = (v * TAB_CORNERS.max).round();
            update_settings(|s| s.tab_corner_radius = Some(Number(corners)));
        },
    )
}
