// Ported from ardia apps/browser/src/components/ui/Glass.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Liquid Glass: the gate that turns glass on per surface, the tint of a glass control or pane, and the glass
//! fill that draws it.
//!
//! Changes from Ardia:
//! - The fill is Rune's `SystemMaterial::Glass` under the tint. Rune has one glass style, so a control's `clear`
//!   glass and a pane's `regular` glass draw alike, and the material takes no light or dark appearance (`dark`).
//! - `GlassGroup` has no port: Rune has no glass container (`NSGlassEffectContainerView`), so a group of
//!   controls is a plain row in both modes, and each control's fill draws its own material.
//! - `GlassLookContext` is the placeholder of `source.rs`, read through [`use_glass_look`]; no view overrides
//!   it for a subtree.

use rune::{Color, El, SystemMaterial, el};

use super::source::glass_look;
use crate::ui::theme::Theme;
use crate::ui::theme::tokens::{from_srgb, srgb};

const PROFILE_SHARE: f32 = 0.15;
const TINT_LIFT_PER_SHARE: f32 = 0.25;
const CONTROL_FILL_SHARE: f32 = 0.15;
const CONTROL_GLASS_STRENGTH: f32 = 0.5;
const PANEL_TINT_SHARE: f32 = 0.85;
const PANEL_GLASS_STRENGTH: f32 = 0.5;

/// The state of a glass control; its gain multiplies the control fill share (`Glass.tsx:16`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassState {
    #[default]
    Rest,
    Lit,
    Pressed,
    Active,
}

impl GlassState {
    pub fn gain(self) -> f32 {
        match self {
            GlassState::Rest => 1.0,
            GlassState::Lit => 2.0,
            GlassState::Pressed => 3.0,
            GlassState::Active => 6.0,
        }
    }
}

/// Which surfaces draw glass, and how far a tint lifts it (`Glass.tsx:20`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassLook {
    pub controls: bool,
    pub panes: bool,
    pub tint: f32,
}

/// The kind of surface the glass gate decides for (`Glass.tsx:26`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassSurface {
    Controls,
    Panes,
}

/// `useGlassLook` (`Glass.tsx:24`).
pub fn use_glass_look() -> GlassLook {
    glass_look()
}

/// `useGlass` (`Glass.tsx:26-28`): whether `surface` draws glass.
pub fn use_glass(surface: GlassSurface) -> bool {
    let look = use_glass_look();
    match surface {
        GlassSurface::Controls => look.controls,
        GlassSurface::Panes => look.panes,
    }
}

/// `profileTinted` (`Glass.tsx:30-36`): `color` moved `share` of the way toward `toward`, alpha kept.
fn profile_tinted(color: Color, tinted: bool, share: f32, toward: Color) -> Color {
    let (c, p) = (srgb(color), srgb(toward));
    if !tinted {
        return from_srgb(c.map(f32::round), color.a);
    }
    from_srgb(
        [0, 1, 2].map(|i| (c[i] + (p[i] - c[i]) * share).round()),
        color.a,
    )
}

/// `controlGlassTint` (`Glass.tsx:38-42`): the pinned resting fill at the state's share, lifted and moved toward
/// the accent by the tint.
pub fn control_glass_tint(theme: &Theme, state: GlassState, tint: f32) -> Color {
    let base = theme.pinned_resting;
    let alpha = (base.a * CONTROL_FILL_SHARE * state.gain() + tint * TINT_LIFT_PER_SHARE).min(1.0);
    profile_tinted(base.alpha(alpha), tint > 0.0, tint, theme.accent)
}

/// `panelGlassTint` (`Glass.tsx:44-48`): a pane's fill, made more opaque the less glassy the fill is.
pub fn panel_glass_tint(theme: &Theme, fill: Color, tint: f32) -> Color {
    let glassy = 1.0 - (fill.a * PANEL_TINT_SHARE).min(1.0);
    profile_tinted(
        fill.alpha(1.0 - glassy * PANEL_GLASS_STRENGTH),
        tint > 0.0,
        PROFILE_SHARE,
        theme.backdrop.tint_color,
    )
}

/// `GlassFill` (`Glass.tsx:50-84`): the glass behind a control or a pane, spread over its parent and `border`
/// points past each edge. It never takes a click.
pub struct GlassFill {
    radius: f32,
    border: f32,
    state: GlassState,
    panel_fill: Option<Color>,
    child: Option<El>,
}

impl GlassFill {
    pub fn new(radius: f32) -> GlassFill {
        GlassFill {
            radius,
            border: 0.0,
            state: GlassState::Rest,
            panel_fill: None,
            child: None,
        }
    }
    pub fn border(mut self, points: f32) -> GlassFill {
        self.border = points;
        self
    }
    pub fn state(mut self, state: GlassState) -> GlassFill {
        self.state = state;
        self
    }
    /// The fill of the pane under the glass: the glass of a pane, not of a control.
    pub fn panel_fill(mut self, fill: Color) -> GlassFill {
        self.panel_fill = Some(fill);
        self
    }
    /// Content centred on the glass.
    pub fn child(mut self, child: El) -> GlassFill {
        self.child = Some(child);
        self
    }

    pub fn build(self, theme: &Theme) -> El {
        let tint = use_glass_look().tint;
        let fill = match self.panel_fill {
            Some(panel) => panel_glass_tint(theme, panel, tint),
            None => control_glass_tint(theme, self.state, tint),
        };
        let b = -self.border;
        let glass = el()
            .pin(Some(b), Some(b), Some(b), Some(b))
            .radius(self.radius)
            .fill(fill)
            .system_material(SystemMaterial::Glass)
            .inert();
        match (self.child, self.panel_fill) {
            (Some(child), _) => glass.center().child(child),
            (None, None) => glass.opacity(CONTROL_GLASS_STRENGTH),
            (None, Some(_)) => glass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::theme_for;

    fn rgba(c: Color) -> [u8; 4] {
        let [r, g, b] = srgb(c);
        [r, g, b, c.a * 255.0].map(|v| v.round() as u8)
    }

    #[test]
    fn a_control_tint_grows_with_its_state_and_lifts_toward_the_accent() {
        let theme = theme_for("plum:dark", None);
        let a = theme.pinned_resting.a;
        let rest = control_glass_tint(&theme, GlassState::Rest, 0.0);
        let active = control_glass_tint(&theme, GlassState::Active, 0.0);
        assert!((rest.a - a * 0.15).abs() < 1e-4);
        assert!((active.a - (a * 0.9).min(1.0)).abs() < 1e-4);
        assert_eq!(rgba(rest)[..3], rgba(theme.pinned_resting)[..3]);
        let tinted = control_glass_tint(&theme, GlassState::Rest, 1.0);
        assert!((tinted.a - (a * 0.15 + 0.25).min(1.0)).abs() < 1e-4);
        assert_eq!(
            rgba(tinted)[..3],
            rgba(theme.accent)[..3],
            "a full tint is the accent"
        );
    }

    #[test]
    fn a_pane_tint_is_more_opaque_the_more_opaque_its_fill() {
        let theme = theme_for("plum:light", None);
        let opaque = panel_glass_tint(&theme, from_srgb([128.0; 3], 1.0), 0.0);
        assert!(
            (opaque.a - 0.925).abs() < 1e-4,
            "1 - 0.15 * 0.5, got {}",
            opaque.a
        );
        let clear = panel_glass_tint(&theme, from_srgb([128.0; 3], 0.0), 0.0);
        assert!((clear.a - 0.5).abs() < 1e-4);
    }
}
