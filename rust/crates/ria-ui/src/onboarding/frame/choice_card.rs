// Ported from ardia apps/browser/src/components/onboarding/ChoiceCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ChoiceCard`: the surface of every onboarding choice. Glass behind the content when the glass look is on, or the
//! row fill; the button fill when selected or hovered; a 1.5 pt border when selected, a hairline at rest; a dashed
//! and a plain variant.
//!
//! Changes from Ardia:
//! - The card is a builder whose [`ChoiceCard::build`] styles the container the caller passes (`row()` or
//!   `col()`), as a Rune element has no direction setter; the caller adds its children and layout after it.
//! - `StyleSheet.hairlineWidth * 2` is two of the kit's hairlines.

use rune::{Color, El, el};

use super::tokens::colors_of;
use crate::ui::floating::glass::{GlassFill, GlassState, GlassSurface, use_glass};
use crate::ui::theme::{hairline, ink, use_theme};

/// `CARD_BORDER` (ChoiceCard.tsx:7): two hairlines.
pub const CARD_BORDER: f32 = hairline::PANEL * 2.0;
/// `SELECTED_BORDER` (ChoiceCard.tsx:8).
pub const SELECTED_BORDER: f32 = 1.5;
/// `DASHED_BORDER` (ChoiceCard.tsx:9).
const DASHED_BORDER: f32 = 1.0;
/// The dash and the gap of a dashed card, the pattern of a 1 pt CSS `dashed` border.
const DASH: (f32, f32) = (3.0, 3.0);

/// `outline` (ChoiceCard.tsx:19): the border of a selected card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outline {
    /// The title colour at 1.5 pt.
    #[default]
    Strong,
    /// The checkbox border at a hairline.
    Soft,
}

/// `ChoiceCardProps` (ChoiceCard.tsx:11-23).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceCard {
    radius: f32,
    selected: bool,
    hovered: bool,
    raised: Option<bool>,
    dashed: bool,
    plain: bool,
    outline: Outline,
    fill: Option<Color>,
    /// `None`: the default border. `Some(None)`: no border.
    border: Option<Option<Color>>,
}

impl ChoiceCard {
    pub fn new(radius: f32) -> ChoiceCard {
        ChoiceCard {
            radius,
            selected: false,
            hovered: false,
            raised: None,
            dashed: false,
            plain: false,
            outline: Outline::Strong,
            fill: None,
            border: None,
        }
    }
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }
    /// The glass state: active when raised. Raised follows `selected` unless set.
    pub fn raised(mut self, on: bool) -> Self {
        self.raised = Some(on);
        self
    }
    pub fn dashed(mut self, on: bool) -> Self {
        self.dashed = on;
        self
    }
    /// No glass: the fill draws.
    pub fn plain(mut self, on: bool) -> Self {
        self.plain = on;
        self
    }
    pub fn outline(mut self, outline: Outline) -> Self {
        self.outline = outline;
        self
    }
    pub fn fill(mut self, fill: Color) -> Self {
        self.fill = Some(fill);
        self
    }
    /// The border colour; `None` draws no border.
    pub fn border(mut self, border: Option<Color>) -> Self {
        self.border = Some(border);
        self
    }

    /// The width and the colour of the border (ChoiceCard.tsx:43-44).
    pub fn border_of(
        &self,
        title: Color,
        checkbox_border: Color,
        row_border: Color,
    ) -> (f32, Color) {
        let strong = self.selected && self.outline == Outline::Strong;
        let width = match self.border {
            Some(None) => 0.0,
            _ if self.dashed => DASHED_BORDER,
            _ if strong => SELECTED_BORDER,
            _ => CARD_BORDER,
        };
        let color = match self.border {
            Some(Some(color)) => color,
            Some(None) => ink::CLEAR,
            None if self.selected && strong => title,
            None if self.selected => checkbox_border,
            None => row_border,
        };
        (width, color)
    }

    /// Styles `base` as the card (ChoiceCard.tsx:39-73).
    pub fn build(self, base: El) -> El {
        let theme = use_theme();
        let c = colors_of(&theme);
        let glass = use_glass(GlassSurface::Controls) && !self.plain && !self.dashed;
        let lit = self.selected || self.hovered;
        let (width, color) = self.border_of(c.title, c.checkbox_border, c.row_border);
        let surface = self.fill.unwrap_or(if lit { c.button } else { c.row });
        let mut card = base
            .radius(self.radius)
            .continuous_corners()
            .fill(if glass { ink::CLEAR } else { surface });
        if width > 0.0 {
            card = card.border(width, color);
        }
        if self.dashed {
            card = card.border_dash(DASH.0, DASH.1);
        }
        if !glass {
            return card;
        }
        let raised = self.raised.unwrap_or(self.selected);
        card = card.child(
            GlassFill::new(self.radius)
                .border(width)
                .state(if raised {
                    GlassState::Active
                } else {
                    GlassState::Rest
                })
                .build(&theme),
        );
        if lit {
            card = card.child(
                el().pin(Some(-width), Some(-width), Some(-width), Some(-width))
                    .radius(self.radius)
                    .continuous_corners()
                    .fill(c.outlined_hover)
                    .inert(),
            );
        }
        card
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Color = ink::WHITE;
    const C: Color = ink::BLACK;
    const R: Color = ink::CLEAR;

    #[test]
    fn the_border_follows_selection_outline_and_variant() {
        let card = ChoiceCard::new(10.0);
        assert_eq!(card.border_of(T, C, R), (CARD_BORDER, R));
        assert_eq!(card.selected(true).border_of(T, C, R), (SELECTED_BORDER, T));
        assert_eq!(
            card.selected(true)
                .outline(Outline::Soft)
                .border_of(T, C, R),
            (CARD_BORDER, C)
        );
        assert_eq!(card.dashed(true).border_of(T, C, R), (DASHED_BORDER, R));
        assert_eq!(card.border(None).border_of(T, C, R).0, 0.0);
    }
}
