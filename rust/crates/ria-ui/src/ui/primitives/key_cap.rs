// Ported from ardia apps/browser/src/components/ui/KeyCap.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `KeyCap` and `IconTile`.

use rune::{Color, El, el};

use super::frame::THICK;
use super::symbol::symbol;
use super::text::Text;
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, radius};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{ColorRoles, use_theme, with_alpha};

/// KeyCap.tsx:6: the cap's height, its least width, and the ring and fill of the editing state.
mod cap {
    pub const HEIGHT: f32 = 24.0;
    pub const MIN_WIDTH: f32 = 38.0;
    pub const EDITING_RING: f32 = 1.5;
    pub const EDITING_FILL: f32 = 0.2;
}

/// KeyCap.tsx:8-29: keys joined in a cap. `scale` multiplies every size.
#[derive(Clone)]
pub struct KeyCap {
    keys: String,
    editing: bool,
    empty: bool,
    hovered: bool,
    scale: f32,
}

impl KeyCap {
    pub fn new<S: AsRef<str>>(keys: &[S]) -> KeyCap {
        KeyCap {
            keys: keys.iter().map(AsRef::as_ref).collect(),
            editing: false,
            empty: false,
            hovered: false,
            scale: 1.0,
        }
    }
    /// Waiting for a key: an accent ring, a 20% accent fill and accent text.
    pub fn editing(mut self, editing: bool) -> KeyCap {
        self.editing = editing;
        self
    }
    /// No shortcut yet: tertiary text.
    pub fn empty(mut self, empty: bool) -> KeyCap {
        self.empty = empty;
        self
    }
    pub fn hovered(mut self, hovered: bool) -> KeyCap {
        self.hovered = hovered;
        self
    }
    pub fn scale(mut self, scale: f32) -> KeyCap {
        self.scale = scale;
        self
    }

    pub fn build(self) -> El {
        let roles = &use_theme().roles;
        let s = self.scale;
        let (fill, border, ring) = if self.editing {
            (
                with_alpha(roles.form_accent, cap::EDITING_FILL),
                roles.form_accent,
                cap::EDITING_RING,
            )
        } else if self.hovered {
            (roles.control_hover, roles.control_border, THICK)
        } else {
            (roles.control, roles.control_border, THICK)
        };
        let tone = if self.editing {
            |r: &ColorRoles| r.form_accent
        } else if self.empty {
            |r: &ColorRoles| r.text_tertiary
        } else {
            |r: &ColorRoles| r.text_primary
        };
        el().min_w(cap::MIN_WIDTH * s)
            .h(cap::HEIGHT * s)
            .px(space::M * s)
            .radius(radius(RadiusName::Control) * s)
            .center()
            .fill(fill)
            .border(ring, border)
            .child(
                Text::new(self.keys)
                    .size(TypeSize::Small)
                    .weight(WeightName::Medium)
                    .tone(tone)
                    .lines(1)
                    .scale(s)
                    .build(),
            )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileSize {
    S,
    #[default]
    M,
    L,
}

/// IconTile.tsx:7 (`TILE`): the box and the glyph of each size.
const TILE: [(&str, f32, f32); 3] = [("s", 26.0, 13.0), ("m", 28.0, 13.0), ("l", 36.0, 18.0)];

impl TileSize {
    fn metrics(self) -> (f32, f32) {
        let i = match self {
            TileSize::S => 0,
            TileSize::M => 1,
            TileSize::L => 2,
        };
        (TILE[i].1, TILE[i].2)
    }
}

/// IconTile.tsx:9-17: a tile of a symbol, or of any child.
#[derive(Clone)]
pub struct IconTile {
    size: TileSize,
    symbol: Option<String>,
    child: Option<El>,
    fill: Option<Color>,
    glyph: Option<Color>,
}

impl IconTile {
    pub fn new(size: TileSize) -> IconTile {
        IconTile {
            size,
            symbol: None,
            child: None,
            fill: None,
            glyph: None,
        }
    }
    pub fn symbol(mut self, name: impl Into<String>) -> IconTile {
        self.symbol = Some(name.into());
        self
    }
    pub fn child(mut self, child: El) -> IconTile {
        self.child = Some(child);
        self
    }
    pub fn fill(mut self, color: Color) -> IconTile {
        self.fill = Some(color);
        self
    }
    pub fn glyph(mut self, color: Color) -> IconTile {
        self.glyph = Some(color);
        self
    }

    pub fn build(self) -> El {
        let roles = &use_theme().roles;
        let (side, glyph) = self.size.metrics();
        let content = match (&self.symbol, self.child) {
            (Some(name), _) => Some(symbol(
                name,
                glyph,
                WeightName::Regular,
                self.glyph.unwrap_or(roles.icon),
            )),
            (None, child) => child,
        };
        let tile = el()
            .size(side, side)
            .radius(radius(RadiusName::Tile))
            .fill(self.fill.unwrap_or(roles.prompt_fill))
            .center();
        match content {
            Some(c) => tile.child(c),
            None => tile,
        }
    }
}
