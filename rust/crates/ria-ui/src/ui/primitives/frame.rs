// Ported from ardia apps/browser/src/components/ui/Box.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Frame` (Ardia's `Box`), `Divider` and `Dot`.
//!
//! Changes from Ardia:
//! - `Box` is `Frame`, because `box` is a Rust keyword. Children go in with `.child(..)` on the result.
//! - A frame is a column unless `row` is set, as a React Native `View` is.
//! - A border takes room inside the frame, round its padding, as a React Native border does. A Rune ring takes no room.
//! - `Dot` takes no animated style. Rune animates an element's opacity and scale (`El::opacity_motion`, `El::scale_motion`), so a caller chains those on the result.

use rune::{Color, El, col, el};

use super::text::Role;
use crate::ui::theme::look::{RadiusName, radius};
use crate::ui::theme::tokens::{capsule, hairline};
use crate::ui::theme::use_theme;

/// The width of a border or a thick divider: 2 hairlines (Box.tsx:36, Divider.tsx:20).
pub const THICK: f32 = hairline::PANEL * 2.0;

/// Box.tsx:8-17. A space is a `theme::space` constant, as `space::M` is 8.
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pad: Option<f32>,
    pad_x: Option<f32>,
    pad_y: Option<f32>,
    gap: Option<f32>,
    fill: Option<Role>,
    border: Option<Role>,
    radius: Option<RadiusName>,
    row: bool,
    center: bool,
}

impl Frame {
    pub fn new() -> Frame {
        Frame::default()
    }
    pub fn pad(mut self, points: f32) -> Frame {
        self.pad = Some(points);
        self
    }
    pub fn pad_x(mut self, points: f32) -> Frame {
        self.pad_x = Some(points);
        self
    }
    pub fn pad_y(mut self, points: f32) -> Frame {
        self.pad_y = Some(points);
        self
    }
    pub fn gap(mut self, points: f32) -> Frame {
        self.gap = Some(points);
        self
    }
    pub fn fill(mut self, role: Role) -> Frame {
        self.fill = Some(role);
        self
    }
    /// A border of 2 hairlines in the role.
    pub fn border(mut self, role: Role) -> Frame {
        self.border = Some(role);
        self
    }
    pub fn radius(mut self, name: RadiusName) -> Frame {
        self.radius = Some(name);
        self
    }
    pub fn row(mut self) -> Frame {
        self.row = true;
        self
    }
    pub fn center(mut self) -> Frame {
        self.center = true;
        self
    }

    pub fn build(self) -> El {
        let roles = &use_theme().roles;
        let mut e = if self.row { el() } else { col() };
        // A React Native border is inside the layout box, round the padding. Rune's ring takes no layout space.
        let b = if self.border.is_some() { THICK } else { 0.0 };
        let x = self.pad_x.unwrap_or(self.pad.unwrap_or(0.0));
        let y = self.pad_y.unwrap_or(self.pad.unwrap_or(0.0));
        e = e.padding(self.pad.unwrap_or(0.0) + b).px(x + b).py(y + b);
        if let Some(g) = self.gap {
            e = e.gap(g);
        }
        if let Some(role) = self.fill {
            e = e.fill(role(roles));
        }
        if let Some(role) = self.border {
            e = e.border(THICK, role(roles));
        }
        if let Some(name) = self.radius {
            e = e.radius(radius(name));
        }
        if self.center { e.center() } else { e }
    }
}

/// Divider.tsx:5-27. A hairline that never takes a click.
#[derive(Clone, Copy, Default)]
pub struct Divider {
    vertical: bool,
    length: Option<f32>,
    inset: Option<f32>,
    color: Option<Color>,
    thick: bool,
}

impl Divider {
    pub fn new() -> Divider {
        Divider::default()
    }
    pub fn vertical(mut self) -> Divider {
        self.vertical = true;
        self
    }
    pub fn length(mut self, points: f32) -> Divider {
        self.length = Some(points);
        self
    }
    /// The margin on both ends across the line's length.
    pub fn inset(mut self, points: f32) -> Divider {
        self.inset = Some(points);
        self
    }
    pub fn color(mut self, c: Color) -> Divider {
        self.color = Some(c);
        self
    }
    /// 2 hairlines.
    pub fn thick(mut self) -> Divider {
        self.thick = true;
        self
    }

    pub fn build(self) -> El {
        let thickness = if self.thick { THICK } else { hairline::PANEL };
        let margin = self.inset.unwrap_or(0.0);
        let line = el()
            .fill(self.color.unwrap_or(use_theme().roles.divider))
            .inert();
        match (self.vertical, self.length) {
            (true, Some(len)) => line.size(thickness, len).my(margin),
            (true, None) => line.w(thickness).self_stretch().my(margin),
            (false, Some(len)) => line.size(len, thickness).mx(margin),
            // A horizontal line without a length stretches across the room it is given, between its margins.
            (false, None) => line.h(thickness).self_stretch().mx(margin),
        }
    }
}

/// Dot.tsx:5-31: a circle of `size` points in `color`, with an optional ring and width and an optional centred child.
pub fn dot(size: f32, color: Color, ring: Option<(Color, f32)>, child: Option<El>) -> El {
    let mut e = el().size(size, size).radius(capsule(size)).fill(color);
    if let Some((ring_color, width)) = ring {
        e = e.border(width, ring_color);
    }
    match child {
        Some(c) => e.center().child(c),
        None => e,
    }
}
