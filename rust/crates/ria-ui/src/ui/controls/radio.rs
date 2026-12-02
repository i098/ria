// Ported from ardia apps/browser/src/components/ui/Radio.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Radio` (Radio.tsx): the on/off mark of a radio row.
//!
//! Changes from Ardia:
//! - None in behaviour. The radio is a mark only: the row around it is the pressable, as in Ardia.

use rune::{El, el};

use crate::ui::primitives::{dot, symbol};
use crate::ui::theme::tokens::capsule;
use crate::ui::theme::{Theme, look};

/// The ring look's box, its on border and its off border (Radio.tsx:8).
const RING: (f32, f32, f32) = (16.0, 5.0, 1.5);
/// The compact look's box, glyph and glyph box (Radio.tsx:9).
const COMPACT: (f32, f32, f32) = (14.0, 6.0, 8.0);
/// The form look's box and dot (Radio.tsx:10).
const FORM: (f32, f32) = (16.0, 6.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadioLook {
    #[default]
    Form,
    Compact,
    Ring,
}

/// Draw the mark (Radio.tsx:12-48).
pub fn radio(theme: &Theme, on: bool, look: RadioLook) -> El {
    let roles = &theme.roles;
    match look {
        RadioLook::Ring => {
            let (box_, on_border, off_border) = RING;
            el().size(box_, box_)
                .radius(capsule(box_))
                .fill(roles.ring_radio_fill)
                .border(
                    if on { on_border } else { off_border },
                    if on {
                        roles.ring_radio_on
                    } else {
                        roles.ring_radio_border
                    },
                )
        }
        RadioLook::Compact => {
            let (box_, glyph, glyph_box) = COMPACT;
            let mark = el()
                .size(box_, box_)
                .radius(capsule(box_))
                .fill(if on { roles.form_accent } else { roles.control })
                .border(if on { 0.0 } else { 1.0 }, roles.field_border)
                .center();
            match on {
                true => mark.child(el().size(glyph_box, glyph_box).center().child(symbol(
                    "circle.fill",
                    glyph,
                    look::WeightName::Regular,
                    roles.on_accent,
                ))),
                false => mark,
            }
        }
        RadioLook::Form => {
            let (box_, dot_size) = FORM;
            let mark = el()
                .size(box_, box_)
                .radius(capsule(box_))
                .fill(if on { roles.form_accent } else { roles.control })
                .border(if on { 0.0 } else { 1.0 }, roles.control_border)
                .center();
            match on {
                true => mark.child(dot(dot_size, roles.on_accent, None, None)),
                false => mark,
            }
        }
    }
}
