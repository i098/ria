// Ported from ardia apps/browser/src/components/onboarding/OptionCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `OptionCard`: a choice in three forms. A check row with an icon tile and a ring checkbox; a radio card with a
//! preview above its radio; a radio row, compact when `dense`.
//!
//! Changes from Ardia:
//! - `onHover` hears each hover change but not the first state, as Ria's hover tracking reports only changes.
//! - The hover and press state of a card lives under its `key` in the mounted step ([`super::parts::Local`]).

use std::rc::Rc;

use rune::{El, Tx, col, el, row};

use super::choice_card::{ChoiceCard, Outline};
use super::parts::{colors, hovered, pressing, track_hover};
use crate::ui::controls::{CheckLook, CheckSize, Checkbox, ClickModifiers, RadioLook, radio};
use crate::ui::primitives::{IconTile, Text, TileSize};
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, space, use_theme};

/// `DISABLED_OPACITY` (OptionCard.tsx:9).
const DISABLED_OPACITY: f32 = 0.5;
/// `RADIO_MIN_HEIGHT` (OptionCard.tsx:10).
const RADIO_MIN_HEIGHT: f32 = 56.0;

/// `control` (OptionCard.tsx:18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Radio,
    Check,
}

/// `OptionCard`'s props (OptionCard.tsx:12-37).
pub struct OptionCard<S> {
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    /// The symbol of the check row's icon tile.
    pub icon: Option<String>,
    pub control: Control,
    pub selected: bool,
    pub disabled: bool,
    pub on_hover: Option<Rc<dyn Fn(&mut S, bool)>>,
    /// The preview of a radio card.
    pub preview: Option<El>,
    pub dense: bool,
    pub subtitle_lines: usize,
}

impl<S: 'static> OptionCard<S> {
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        control: Control,
    ) -> OptionCard<S> {
        OptionCard {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            icon: None,
            control,
            selected: false,
            disabled: false,
            on_hover: None,
            preview: None,
            dense: false,
            subtitle_lines: 2,
        }
    }

    fn title_el(&self, size: TypeSize) -> El {
        Text::new(self.title.clone())
            .size(size)
            .weight(WeightName::Medium)
            .color(colors().title)
            .build()
    }

    fn subtitle_el(&self, size: TypeSize, lines: usize) -> Option<El> {
        self.subtitle.clone().map(|s| {
            Text::new(s)
                .size(size)
                .lines(lines)
                .color(colors().row_subtitle)
                .build()
        })
    }

    /// The check row (OptionCard.tsx:60-95): an icon tile, the text and a ring checkbox.
    fn check_row(&self, hover: bool) -> El {
        let c = colors();
        ChoiceCard::new(radius(RadiusName::Panel))
            .hovered(hover && !self.disabled)
            .raised(false)
            .build(row())
            .center_y()
            .gap(space::L)
            .py(space::M)
            .px(space::L)
            .children(self.icon.clone().map(|icon| {
                IconTile::new(TileSize::M)
                    .symbol(icon)
                    .fill(c.icon_container)
                    .glyph(c.title)
                    .build()
            }))
            .child(
                col()
                    .grow(1.0)
                    .gap(space::XXS)
                    .child(self.title_el(TypeSize::Body))
                    .children(self.subtitle_el(TypeSize::Small, self.subtitle_lines)),
            )
            .child(
                el().inert().child(
                    Checkbox::new(self.selected)
                        .look(CheckLook::Ring)
                        .size(CheckSize::M)
                        .build(&use_theme(), None::<fn(&mut S, bool, ClickModifiers)>),
                ),
            )
    }

    /// The radio card with a preview above its radio (OptionCard.tsx:97-120).
    fn preview_card(&self, hover: bool, preview: El) -> El {
        ChoiceCard::new(radius(RadiusName::Panel))
            .selected(self.selected)
            .hovered(hover)
            .build(col())
            .padding(space::ML)
            .gap(space::ML)
            .grow(1.0)
            .child(preview)
            .child(
                row()
                    .center_y()
                    .gap(space::M)
                    .child(radio(&use_theme(), self.selected, RadioLook::Ring))
                    .child(
                        col()
                            .grow(1.0)
                            .child(self.title_el(TypeSize::Small))
                            .children(self.subtitle_el(TypeSize::Caption, 1)),
                    ),
            )
    }

    /// The radio row, compact when dense (OptionCard.tsx:122-150).
    fn radio_row(&self, hover: bool) -> El {
        let card = ChoiceCard::new(radius(RadiusName::Panel))
            .selected(self.selected)
            .hovered(hover)
            .outline(Outline::Soft)
            .build(row())
            .center_y()
            .gap(space::L)
            .py(space::ML)
            .px(if self.dense { space::L } else { space::XL })
            .child(radio(&use_theme(), self.selected, RadioLook::Ring))
            .child(
                col()
                    .grow(1.0)
                    .gap(space::XXS)
                    .child(self.title_el(TypeSize::Body))
                    .children(self.subtitle_el(TypeSize::Small, 2)),
            );
        if self.dense {
            card
        } else {
            card.min_h(RADIO_MIN_HEIGHT)
        }
    }

    /// The card (OptionCard.tsx:38-150).
    pub fn build(mut self, on_press: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let hover = hovered(&self.key);
        let preview = self.preview.take();
        let scale = if preview.is_some() { 0.98 } else { 0.99 };
        let (card, role) = match (self.control, preview) {
            (Control::Check, _) => (self.check_row(hover), "checkbox"),
            (Control::Radio, Some(preview)) => (self.preview_card(hover, preview), "radio"),
            (Control::Radio, None) => (self.radio_row(hover), "radio"),
        };
        let enabled = !(self.control == Control::Check && self.disabled);
        let card = card
            .no_window_drag()
            .role(role)
            .checked(self.selected)
            .label(self.title.clone())
            .focusable(enabled)
            .disabled(!enabled);
        let card = if enabled {
            card.on_press_tx(on_press)
        } else {
            card.opacity(DISABLED_OPACITY)
        };
        track_hover::<S>(
            pressing(card, &self.key, enabled, scale),
            &self.key,
            self.on_hover,
        )
    }
}
