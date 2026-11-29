// Ported from ardia apps/browser/src/components/sidebar/SidebarField.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SidebarFieldFill` and `FieldSiteButton` (SidebarField.tsx): the fill behind the sidebar field and the
//! 24-point button at its leading edge.
//!
//! Changes from Ardia:
//! - The field passes its hover, because a Rune view has no component state.
//! - [`load_fill`] stands in for `FieldLoadFill` of the toolbar (`components/toolbar/FieldLoadFill.tsx`, issue
//!   #322): it fades in over 200 ms on `curve.enter` (A-100) and fills the share of the load progress. The
//!   progress sweep, the finish sequence and the native glow (A-101 to A-103) belong to #322.

use rune::{El, Spring, SpringPair, Transition, el};

use crate::sidebar::kit::geometry::sidebar_field;
use crate::sidebar::kit::tokens::sidebar_tokens;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconLook, IconPalette, Lit};
use crate::ui::floating::{GlassFill, GlassState, GlassSurface, use_glass};
use crate::ui::theme::Theme;
use crate::ui::theme::tokens::{concentric, hairline};

/// The box of the site button (SidebarField.tsx:9).
pub const FIELD_BUTTON_BOX: f32 = 24.0;

/// The inset of the site button from the leading edge (SidebarField.tsx:12-14).
pub fn field_button_inset() -> f32 {
    (sidebar_field::height() - FIELD_BUTTON_BOX) / 2.0
}

/// The radius of the site button, concentric with the field (SidebarField.tsx:15-17).
pub fn field_button_radius() -> f32 {
    concentric(sidebar_field::radius(), field_button_inset())
}

/// `SidebarFieldFill` (SidebarField.tsx:21-46): glass lit on hover when the controls draw glass, else the resting
/// pinned fill with its stroke, `tabHover` on hover. It spreads over its parent and never takes a press.
pub fn sidebar_field_fill(theme: &Theme, hovered: bool) -> El {
    let r = sidebar_field::radius();
    if use_glass(GlassSurface::Controls) {
        let state = if hovered {
            GlassState::Lit
        } else {
            GlassState::Rest
        };
        return GlassFill::new(r).state(state).build(theme);
    }
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(r)
        .border(hairline::PANEL, theme.pinned_resting_stroke)
        .fill(if hovered {
            theme.tab_hover
        } else {
            theme.pinned_resting
        })
        .inert()
}

/// `FieldSiteButton` (SidebarField.tsx:48-87): an icon button on the field button plate, `inset` from the leading
/// edge.
pub fn field_site_button<S: 'static>(
    theme: &Theme,
    icon: &'static str,
    tooltip: &str,
    active: bool,
    palette: IconPalette,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let button = IconButton::new(icon)
        .toolbar()
        .palette(palette)
        .look(IconLook::Field)
        .active(active)
        .tooltip(tooltip)
        .build(
            theme,
            &Lit::new(true),
            move |s: &mut S, _| on_press(s),
            None,
        );
    el().ml(field_button_inset())
        .size(FIELD_BUTTON_BOX, FIELD_BUTTON_BOX)
        .radius(field_button_radius())
        .fill(tokens.field_button_plate)
        .center()
        .child(button)
}

/// The show of the load fill: 200 ms on `curve.enter` (A-100), as a critically damped spring because Rune runs an
/// enter on a spring.
fn load_show() -> Transition {
    let spring = Spring::smooth(0.2, 0.0);
    Transition::opacity().springs(SpringPair::new(spring, spring))
}

/// The load fill of a field that loads: the accent at a low alpha over `progress` of the width.
pub fn load_fill(theme: &Theme, progress: f32) -> El {
    let r = sidebar_field::radius();
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(r)
        .clip_rounded(r)
        .inert()
        .child(
            el().h_full()
                .w_frac(progress.clamp(0.0, 1.0))
                .fill(theme.accent.alpha(0.18)),
        )
        .key("sidebar-field-load")
        .transition(load_show())
}
