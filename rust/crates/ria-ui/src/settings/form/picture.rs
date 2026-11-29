// Ported from ardia apps/browser/src/components/settings/PictureChoice.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PictureChoice`: one choice of a set, drawn as a picture over its title and caption.
//!
//! Changes from Ardia:
//! - The hover lives under a key that the caller gives, as Rune keeps no hover state for a view.

use rune::{Align, El, col, el, row};

use super::form::{hovered, track_hover};
use super::selectable::SelectableCard;
use super::tokens::picture_choice;
use crate::ui::controls::button::press_scale;
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, use_theme};

/// The size of a picture choice (PictureChoice.tsx:26).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureSize {
    M,
    L,
    Icon,
}

/// `PictureChoice` (PictureChoice.tsx:12-66).
#[derive(Clone, Debug)]
pub struct PictureChoice {
    title: String,
    caption: Option<String>,
    selected: bool,
    tooltip: Option<String>,
    size: PictureSize,
}

impl PictureChoice {
    pub fn new(title: impl Into<String>, selected: bool, size: PictureSize) -> Self {
        PictureChoice {
            title: title.into(),
            caption: None,
            selected,
            tooltip: None,
            size,
        }
    }
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Build the choice around `picture`. `key` names its hover and is unique in the window.
    pub fn build<S: 'static>(
        self,
        key: impl Into<String>,
        picture: El,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        let key = key.into();
        let roles = &use_theme().roles;
        let icon = self.size == PictureSize::Icon;
        let card = SelectableCard::new(self.selected)
            .hovered(hovered(&key))
            .no_fill()
            .radius(if icon {
                RadiusName::Sheet
            } else {
                RadiusName::Panel
            });
        let picture = if icon {
            picture
                .size(picture_choice::ICON, picture_choice::ICON)
                .center()
        } else {
            let height = if self.size == PictureSize::L {
                picture_choice::L
            } else {
                picture_choice::M
            };
            picture.w_full().h(height)
        };
        let framed = el().child(card.build(picture));
        let framed = if icon {
            framed.w(picture_choice::ICON)
        } else {
            framed.w_full()
        };
        // Press scale 0.985 (A-197).
        let framed = press_scale(framed, true, button_motion::CONTROL_PRESS_SCALE);

        let mut title = row().gap(space::XS).center_y();
        if self.selected {
            title = title.child(el().size(14.0, 14.0).center().child(symbol(
                "checkmark.circle.fill",
                12.0,
                WeightName::Regular,
                roles.form_accent,
            )));
        }
        let tone: crate::ui::primitives::Role = if self.selected {
            |r| r.text_primary
        } else {
            |r| r.text_secondary
        };
        title = title.child(
            Text::new(self.title.clone())
                .size(TypeSize::Small)
                .tone(tone)
                .lines(1)
                .build(),
        );
        let mut labels = col().gap(space::XXS).items_center().child(title);
        if let Some(caption) = &self.caption {
            labels = labels.child(
                Text::new(caption.clone())
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_tertiary)
                    .lines(2)
                    .build()
                    .align(Align::Center),
            );
        }

        let mut choice = col()
            .gap(space::M)
            .items_center()
            .child(framed)
            .child(labels)
            .role("radio")
            .checked(self.selected)
            .label(self.title)
            .on_press(on_press);
        if let Some(caption) = self.caption {
            choice = choice.description(caption);
        }
        if let Some(tooltip) = self.tooltip {
            choice = choice.help(tooltip);
        }
        // The choice is the flex item itself, so the picture fills its share and does not take the width of its text.
        let choice = if icon {
            choice.w(picture_choice::ICON_WIDTH)
        } else {
            choice.grow(1.0)
        };
        track_hover::<S>(choice, key)
    }
}
