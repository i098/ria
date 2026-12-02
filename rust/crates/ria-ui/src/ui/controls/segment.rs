// Ported from ardia apps/browser/src/components/ui/Segmented.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Segmented` (Segmented.tsx): a row of mutually exclusive segments with a thumb under the chosen one.
//!
//! Changes from Ardia:
//! - Ardia measures each segment and moves one `SlidingThumb` between the slots. The thumb here fills the chosen
//!   segment, and Rune's shared-element flight (`El::matched`) springs it to the next one: no measuring, no state.
//! - A segment reads as `radio` in a `radiogroup`: Rune has no `selected` state for a button.
//! - The control takes an `id`, unique among the segmented controls of a window: Rune matches a flight by it.

use std::rc::Rc;

use rune::{El, el, row, text};

use crate::ui::motion::press::button_motion;
use crate::ui::motion::springs;
use crate::ui::primitives::symbol;
use crate::ui::theme::Theme;
use crate::ui::theme::look;
use crate::ui::theme::tokens::{concentric, space};

use super::{button::press_scale, button_kinds::HAIRLINE_X2};

const SEGMENT_HEIGHT: f32 = 20.0;
const IMAGE_WIDTH: f32 = 30.0;
const GLYPH: f32 = 11.0;
const GLYPH_BOX: f32 = 14.0;

/// One choice (`SegmentOption`, Segmented.tsx:10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentOption {
    pub value: &'static str,
    pub title: &'static str,
    /// An image in place of the title.
    pub image: Option<&'static str>,
}

impl SegmentOption {
    pub fn new(value: &'static str, title: &'static str) -> Self {
        SegmentOption {
            value,
            title,
            image: None,
        }
    }
    pub fn image(mut self, image: &'static str) -> Self {
        self.image = Some(image);
        self
    }
}

/// `Segmented` (Segmented.tsx:16).
#[derive(Clone)]
pub struct Segmented {
    /// Unique among the segmented controls of one window.
    pub id: &'static str,
    pub options: Vec<SegmentOption>,
    pub value: &'static str,
    /// Text segments share the width the control is given.
    pub fill: bool,
}

impl Segmented {
    pub fn new(id: &'static str, options: Vec<SegmentOption>, value: &'static str) -> Self {
        Segmented {
            id,
            options,
            value,
            fill: false,
        }
    }
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    pub fn build<S: 'static>(
        self,
        theme: &Theme,
        on_change: impl Fn(&mut S, &'static str) + 'static,
    ) -> El {
        let roles = &theme.roles;
        let on_change = Rc::new(on_change);
        let count = self.options.len();
        let mut segments = row().role("radiogroup");
        for (index, option) in self.options.iter().copied().enumerate() {
            let selected = option.value == self.value;
            let ink = |rest: rune::Color| if selected { roles.on_accent } else { rest };
            let mut segment = el()
                .h(SEGMENT_HEIGHT)
                .center_y()
                .role("radio")
                .checked(selected)
                .label(option.title)
                .position_in_set(index + 1, count)
                .focusable(true);
            if selected {
                segment = segment.child(thumb(self.id, roles.form_accent));
            }
            segment = match option.image {
                Some(image) => segment.w(IMAGE_WIDTH).help(option.title).child(
                    el().size(GLYPH_BOX, GLYPH_BOX).center().child(symbol(
                        image,
                        GLYPH,
                        look::WeightName::Regular,
                        ink(roles.icon),
                    )),
                ),
                None => {
                    let label = text(option.title)
                        .font(super::font(
                            look::TypeSize::Small,
                            look::WeightName::Regular,
                        ))
                        .color(ink(roles.text_primary));
                    let mut segment = segment.px(space::M).child(label);
                    if self.fill {
                        segment = segment.grow(1.0);
                    }
                    segment
                }
            };
            let on_change = Rc::clone(&on_change);
            let value = option.value;
            let segment = press_scale(segment, true, button_motion::CONTROL_PRESS_SCALE);
            segments = segments.child(if super::inert() {
                segment
            } else {
                segment.on_press(move |s: &mut S| on_change(s, value))
            });
        }
        el().radius(look::radius(look::RadiusName::Control))
            .fill(roles.control)
            .border(HAIRLINE_X2, roles.control_border)
            .padding(HAIRLINE_X2)
            .child(segments)
    }
}

/// The thumb under the chosen segment (`SlidingThumb`): it fills that segment and springs to the next one. Its
/// corner is `SEGMENT_RADIUS` (Segmented.tsx:14).
// shortcut: in flight the thumb draws above the labels it passes (Ardia's draws under them), and it scales with a press on the chosen segment; measured slots fix both when that shows.
fn thumb(id: &'static str, color: rune::Color) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(concentric(
            look::radius(look::RadiusName::Control),
            HAIRLINE_X2,
        ))
        .fill(color)
        .a11y_hidden()
        .matched(id)
        .motion(springs::SNAPPY.rune())
}
