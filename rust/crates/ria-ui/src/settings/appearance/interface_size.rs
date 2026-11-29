// Ported from ardia apps/browser/src/components/settings/panes/InterfaceSize.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `InterfaceSizeControl`: the interface size pop-up, and a way back to 100 %.
//!
//! Changes from Ardia: `InterfaceSizePicker` is not ported, as no Ardia file uses it. The scale store is the
//! placeholder of `placeholder.rs`.

use std::sync::LazyLock;

use ria_state::shared::interface_scale::{
    INTERFACE_SCALE, INTERFACE_SCALE_STEPS, interface_scale_label, interface_scale_percent,
    same_interface_scale,
};
use rune::{El, row};

use super::placeholder::{choose_interface_scale, placeholder_interface_scale};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit, PickOption, PopUp};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// `SCALE_OPTIONS` (InterfaceSize.tsx:8): each step as its percent and its label.
// The kit `PopUp` takes static text, so the fifteen steps are leaked once.
static SCALE_OPTIONS: LazyLock<Vec<PickOption>> = LazyLock::new(|| {
    INTERFACE_SCALE_STEPS
        .iter()
        .map(|&scale| {
            PickOption::new(
                percent_text(scale).leak(),
                interface_scale_label(scale).leak(),
            )
        })
        .collect()
});

thread_local! {
    static BACK_TO_DEFAULT: Lit = Lit::new(false);
}

/// `String(interfaceScalePercent(scale))`.
fn percent_text(scale: f64) -> String {
    format!("{}", interface_scale_percent(scale))
}

/// `InterfaceSizeControl` (InterfaceSize.tsx:11-20).
pub fn interface_size_control<S: 'static>() -> El {
    let theme = use_theme();
    let scale = placeholder_interface_scale();
    let at_default = same_interface_scale(scale, INTERFACE_SCALE.default);
    let back = (!at_default).then(|| {
        IconButton::new("arrow.uturn.backward")
            .size(IconSize::M)
            .tooltip("Back to 100%")
            .build(
                &theme,
                &BACK_TO_DEFAULT.with(Lit::clone),
                |_: &mut S, _| choose_interface_scale(INTERFACE_SCALE.default),
                None,
            )
    });
    let current = percent_text(scale);
    let value = SCALE_OPTIONS
        .iter()
        .find(|option| option.value == current)
        .map_or("", |option| option.value);
    let size = PopUp::new("appearance-interface-size", value, SCALE_OPTIONS.clone())
        .min_width(90.0)
        .accessibility_label("Interface size")
        .build(&theme, |_: &mut S, percent| {
            if let Ok(percent) = percent.parse::<f64>() {
                choose_interface_scale(percent / 100.0);
            }
        });
    row()
        .gap(space::S)
        .items_center()
        .children(back)
        .child(size)
}
