// Ported from ardia apps/browser/src/components/ui/Badge.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Badge`: a small capsule with a count or a word.
//!
//! Changes from Ardia:
//! - A fitted badge measures its text in the same build (`rune::text::advance`), so there is no unmeasured state to hide (Badge.tsx:70-76).
//!   The fit rule itself is `ria_state::shared::badge_fit`.

use crate::ui::theme::ColorRoles;
use ria_state::shared::badge_fit::{BadgeFitInput, badge_fit};
use rune::{Color, El, el, text};

use crate::ui::theme::look::{TypeSize, WeightName, font, line_height, weight};
use crate::ui::theme::tokens::{TABULAR_NUMS, capsule, hairline, space};
use crate::ui::theme::use_theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeTone {
    #[default]
    Neutral,
    Accent,
    Chip,
    /// Red.
    Now,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeSize {
    /// 14 pt high, badge font, bold.
    S,
    /// 18 pt, tiny font, semibold.
    #[default]
    M,
}

impl BadgeSize {
    /// Badge.tsx:8-20: the height, the type size and the weight. The line height is `lineHeight` of the size (look.ts:5).
    fn metrics(self) -> (f32, TypeSize, WeightName) {
        match self {
            BadgeSize::S => (14.0, TypeSize::Badge, WeightName::Bold),
            BadgeSize::M => (18.0, TypeSize::Tiny, WeightName::Semibold),
        }
    }
}

/// The smallest scale a fitted badge shrinks its text to (Badge.tsx:25).
const FITTED_MIN_SCALE: f64 = 0.6;

/// Badge.tsx:28-37: the fill and the ink of a tone.
fn look(roles: &ColorRoles, tone: BadgeTone) -> (Color, Color) {
    match tone {
        BadgeTone::Accent => (roles.accent, roles.on_accent),
        BadgeTone::Now => (roles.destructive, roles.on_accent),
        BadgeTone::Chip => (roles.chip_fill, roles.text_secondary),
        BadgeTone::Neutral => (roles.badge_fill, roles.text_tab),
    }
}

/// Badge.tsx:70-76: the side padding and the text scale of a text `text_width` points wide in a `room`, or the roomy padding at full scale when there is none.
fn fitted(text_width: f32, room: Option<f32>) -> (f32, f32) {
    let roomy = space::XS;
    let Some(room) = room else {
        return (roomy, 1.0);
    };
    let fit = badge_fit(&BadgeFitInput {
        text_width: f64::from(text_width),
        room: f64::from(room),
        roomy_pad: f64::from(roomy),
        tight_pad: f64::from(space::XXS),
        min_scale: FITTED_MIN_SCALE,
    });
    (fit.pad as f32, fit.scale as f32)
}

/// Badge.tsx:42-66. Never takes a click.
#[derive(Clone, Debug)]
pub struct Badge {
    text: String,
    tone: BadgeTone,
    size: BadgeSize,
    outline: bool,
    ring: Option<Color>,
    fill: Option<Color>,
    color: Option<Color>,
    fit: Option<f32>,
}

impl Badge {
    pub fn new(text: impl ToString) -> Badge {
        Badge {
            text: text.to_string(),
            tone: BadgeTone::Neutral,
            size: BadgeSize::M,
            outline: false,
            ring: None,
            fill: None,
            color: None,
            fit: None,
        }
    }
    pub fn tone(mut self, tone: BadgeTone) -> Badge {
        self.tone = tone;
        self
    }
    pub fn size(mut self, size: BadgeSize) -> Badge {
        self.size = size;
        self
    }
    /// A hairline ring in the fill colour and no fill.
    pub fn outline(mut self) -> Badge {
        self.outline = true;
        self
    }
    pub fn ring(mut self, color: Color) -> Badge {
        self.ring = Some(color);
        self
    }
    pub fn fill(mut self, color: Color) -> Badge {
        self.fill = Some(color);
        self
    }
    pub fn color(mut self, color: Color) -> Badge {
        self.color = Some(color);
        self
    }
    /// Fit the badge into `room` points of width: 4 pt padding, else 2 pt, else a smaller font down to 0.6.
    pub fn fit(mut self, room: f32) -> Badge {
        self.fit = Some(room);
        self
    }

    pub fn build(self) -> El {
        let (tone_fill, tone_ink) = look(&use_theme().roles, self.tone);
        let ink = self
            .color
            .unwrap_or(if self.outline { tone_fill } else { tone_ink });
        let (height, size, w) = self.size.metrics();
        let mut style = font(size);
        style.line_height = line_height(size);
        style.weight = weight(w);
        style.features = TABULAR_NUMS;
        let (pad, scale) = fitted(rune::text::advance(&self.text, style), self.fit);
        style.size *= scale;
        let mut shape = el()
            .h(height)
            .min_w(height)
            .radius(capsule(height))
            .px(pad)
            .center()
            .inert();
        if self.outline {
            shape = shape.border(hairline::PANEL, ink);
        } else {
            shape = shape.fill(self.fill.unwrap_or(tone_fill));
            if let Some(ring) = self.ring {
                shape = shape.border(1.0, ring);
            }
        }
        shape.child(text(self.text).font(style).color(ink).truncate())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_without_a_room_keeps_the_roomy_padding() {
        assert_eq!(fitted(500.0, None), (4.0, 1.0));
    }

    #[test]
    fn a_tight_room_takes_the_small_padding_then_shrinks_the_text() {
        assert_eq!(fitted(13.0, Some(20.0)), (2.0, 1.0));
        let (pad, scale) = fitted(30.0, Some(20.0));
        assert_eq!(pad, 2.0);
        assert!((scale - 0.6).abs() < 1e-6, "the scale stops at the minimum");
    }
}
