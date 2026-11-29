// Ported from ardia apps/browser/src/components/ui/Panel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports OverPage.tsx and EdgeFadeMask.tsx.

//! The panel every floating surface stands on: a filled, bordered, rounded box with a shadow, a material or
//! pane glass; and the click-through surface over a page.
//!
//! Changes from Ardia:
//! - `build` returns the panel's box; the caller adds its children, padding and size, as a `Surface`'s style does.
//! - A material is the panel's own `system_material`, not a child effect view. On macOS in a transparent window the
//!   material replaces the fill (Rune draws one of them); elsewhere the fill draws.
//! - `PanelShadow` with a fixed opacity is a [`ShadowLevel`] whose dark and light opacity are that number.
//! - `borderColors` has no port: a Rune border has one colour on every side.
//! - `EdgeFadeMask` re-exports the native edge fade; in Rune that is `El::clip_fade` and `El::scroll_edge_fade`,
//!   so there is nothing to port.

use rune::{Color, El, Shadow, SystemMaterial, el};

use super::glass::{GlassFill, GlassSurface, use_glass};
use crate::ui::theme::tokens::hairline;
use crate::ui::theme::{ShadowLevel, Theme, shadow_opacity_of, use_theme};

/// The Rune shadow of a shadow level in `theme`. `blur` is twice the level's radius, the CSS blur of a
/// `CALayer.shadowRadius`.
pub fn shadow_of(level: &ShadowLevel, theme: &Theme) -> Shadow {
    Shadow {
        x: level.offset[0],
        y: level.offset[1],
        blur: 2.0 * level.radius,
        spread: 0.0,
        color: level.color.alpha(shadow_opacity_of(level, theme)),
        inset: false,
    }
}

/// `Panel` (`Panel.tsx:19-47`).
#[derive(Clone, Copy, Debug)]
pub struct Panel {
    fill: Option<Color>,
    radius: f32,
    /// `None`: the theme's panel border. `Some(None)`: no border.
    border: Option<Option<Color>>,
    border_width: f32,
    shadow: Option<ShadowLevel>,
    material: Option<SystemMaterial>,
    glass: bool,
}

impl Panel {
    pub fn new(radius: f32) -> Panel {
        Panel {
            fill: None,
            radius,
            border: None,
            border_width: hairline::PANEL,
            shadow: None,
            material: None,
            glass: false,
        }
    }
    /// The fill; the theme's `panel` by default.
    pub fn fill(mut self, fill: Color) -> Panel {
        self.fill = Some(fill);
        self
    }
    /// The border colour; `None` draws no border. The theme's `panelBorder` by default.
    pub fn border(mut self, border: Option<Color>) -> Panel {
        self.border = Some(border);
        self
    }
    pub fn border_width(mut self, points: f32) -> Panel {
        self.border_width = points;
        self
    }
    pub fn shadow(mut self, level: ShadowLevel) -> Panel {
        self.shadow = Some(level);
        self
    }
    pub fn material(mut self, material: SystemMaterial) -> Panel {
        self.material = Some(material);
        self
    }
    /// Pane glass in place of the fill, border and shadow, when the glass look turns pane glass on.
    pub fn glass(mut self, on: bool) -> Panel {
        self.glass = on;
        self
    }

    pub fn build(self) -> El {
        let theme = use_theme();
        let fill = self.fill.unwrap_or(theme.panel);
        let surface = el().radius(self.radius);
        if self.glass && use_glass(GlassSurface::Panes) {
            return surface.child(GlassFill::new(self.radius).panel_fill(fill).build(&theme));
        }
        let mut surface = surface.fill(fill);
        if let Some(color) = self.border.unwrap_or(Some(theme.panel_border)) {
            surface = surface.border(self.border_width, color);
        }
        if let Some(level) = &self.shadow {
            surface = surface.box_shadow(shadow_of(level, &theme));
        }
        if let Some(material) = self.material {
            surface = surface.system_material(material);
        }
        surface
    }
}

/// `OverPage` (`OverPage.tsx:4-6`): a surface over the whole page at `radius` that every click passes through.
pub fn over_page(radius: f32) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(radius)
        .inert()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{shadow, theme_for};

    #[test]
    fn a_shadow_doubles_its_radius_and_takes_the_theme_opacity() {
        let dark = theme_for("plum:dark", None);
        let light = theme_for("plum:light", None);
        let d = shadow_of(&shadow::POPOVER, &dark);
        let l = shadow_of(&shadow::POPOVER, &light);
        assert_eq!((d.x, d.y, d.blur), (0.0, 8.0, 36.0));
        assert!((d.color.a - 0.45).abs() < 1e-6 && (l.color.a - 0.16).abs() < 1e-6);
        let card = shadow_of(&shadow::CARD, &dark);
        assert!((card.color.a - dark.panel_shadow_opacity * 0.8).abs() < 1e-6);
    }
}
