// Ported from ardia apps/browser/src/components/settings/SelectableCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SelectableCard`: a card that shows whether it is chosen.
//!
//! Changes from Ardia:
//! - The caller passes the card element with its children and its `style` already on it, and the card adds its
//!   radius, border, fill and clip.

use rune::{Color, El};

use super::colors::use_settings_colors;
use super::form::{hovered, track_hover};
use super::tokens::selectable_card;
use crate::ui::primitives::frame::THICK;
use crate::ui::theme::{RadiusName, radius, use_theme};

/// The dash and the gap of a dashed border, in points.
// shortcut: React Native's dash pattern is native and not in Ardia; 4 on 3 looks alike, measure it on the Mac when a pane shows one.
const DASH: (f32, f32) = (4.0, 3.0);

/// `SelectableCard` (SelectableCard.tsx:7-66).
#[derive(Clone, Debug)]
pub struct SelectableCard {
    selected: bool,
    hovered: bool,
    tooltip: Option<String>,
    dashed: bool,
    fill: bool,
    radius: RadiusName,
}

impl SelectableCard {
    pub fn new(selected: bool) -> Self {
        SelectableCard {
            selected,
            hovered: false,
            tooltip: None,
            dashed: false,
            fill: true,
            radius: RadiusName::Panel,
        }
    }
    /// The hover of a card without a press of its own: its parent tracks it (SelectableCard.tsx:31).
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }
    /// No fill at rest and no accent tint when selected (`fill={false}`).
    pub fn no_fill(mut self) -> Self {
        self.fill = false;
        self
    }
    pub fn radius(mut self, radius: RadiusName) -> Self {
        self.radius = radius;
        self
    }

    /// The fill of the card (SelectableCard.tsx:32-40).
    fn background(&self, hovered: bool) -> Option<Color> {
        let roles = &use_theme().roles;
        if self.selected {
            self.fill
                .then(|| roles.form_accent.alpha(selectable_card::SELECTED_ALPHA))
        } else if hovered {
            Some(roles.row_hover)
        } else {
            (self.fill && !self.dashed).then_some(roles.group_fill)
        }
    }

    fn style(&self, card: El, hovered: bool) -> El {
        let roles = &use_theme().roles;
        let corner = radius(self.radius);
        let width = if self.selected || self.dashed {
            selectable_card::SELECTED_BORDER
        } else {
            THICK
        };
        let edge = if self.selected {
            roles.form_accent
        } else if self.dashed {
            use_settings_colors().dashed_border
        } else {
            roles.group_border
        };
        let mut card = card.radius(corner).border(width, edge).clip_rounded(corner);
        if self.dashed {
            card = card.border_dash(DASH.0, DASH.1);
        }
        match self.background(hovered) {
            Some(fill) => card.fill(fill),
            None => card,
        }
    }

    /// A static card: its hover comes from the parent.
    pub fn build(self, card: El) -> El {
        let hovered = self.hovered;
        self.style(card, hovered)
    }

    /// A card that takes presses and tracks its own hover under `key`, with its tooltip.
    pub fn build_pressable<S: 'static>(
        self,
        key: impl Into<String>,
        card: El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        let key = key.into();
        let mut pressable = self.style(card, hovered(&key)).on_press(on_press);
        if let Some(tooltip) = self.tooltip {
            pressable = pressable.help(tooltip);
        }
        track_hover::<S>(pressable, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{theme_for, with_theme_override};

    #[test]
    fn the_fill_follows_selection_hover_and_dash() {
        with_theme_override(theme_for("plum:light", None), || {
            let roles = &use_theme().roles;
            let tint = roles.form_accent.alpha(selectable_card::SELECTED_ALPHA);
            assert_eq!(SelectableCard::new(true).background(true), Some(tint));
            assert_eq!(SelectableCard::new(true).no_fill().background(false), None);
            assert_eq!(
                SelectableCard::new(false).background(true),
                Some(roles.row_hover)
            );
            assert_eq!(
                SelectableCard::new(false).background(false),
                Some(roles.group_fill)
            );
            assert_eq!(SelectableCard::new(false).dashed().background(false), None);
            assert_eq!(SelectableCard::new(false).no_fill().background(false), None);
        });
    }
}
