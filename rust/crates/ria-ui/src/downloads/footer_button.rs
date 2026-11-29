// Ported from ardia apps/browser/src/components/downloads/FooterButton.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The footer row of the downloads panel: a title and a chevron on a menu-row plate that lights on hover and
//! press, with the spring press scale (A-276).
//!
//! Changes from Ardia:
//! - Rune draws the hover and press fills as element tracks ([`hover_fill`]); the plate is the menu-row fill in
//!   both looks, where Ardia swaps in a glass fill under glass.
//! - The title keeps the secondary tone: Rune text has no hover colour.

use rune::{El, el, row};

use crate::ui::controls::button::{hover_fill, press_scale};
use crate::ui::floating::menu_row_fill;
use crate::ui::floating::popover::panel::{ROW_HEIGHT, ROW_INSET, ROW_PADDING};
use crate::ui::floating::popover::row_radius;
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{WeightName, use_theme};

use super::tokens::list;

/// `FooterButton`.
pub fn footer_button<S: 'static>(title: &str, on_press: impl Fn(&mut S) + 'static) -> El {
    let theme = use_theme();
    let chevron = el()
        .size(list::CHEVRON_BOX, list::CHEVRON_BOX)
        .mr(-list::CHEVRON_BEARING)
        .center()
        .child(symbol(
            "chevron.right",
            list::CHEVRON_SIZE,
            WeightName::Semibold,
            theme.roles.text_tertiary,
        ));
    let plate = row()
        .h(ROW_HEIGHT)
        .px(ROW_PADDING)
        .radius(row_radius())
        .items_center()
        .child(
            el().grow(1.0)
                .child(Text::new(title).tone(|r| r.text_secondary).build()),
        )
        .child(chevron);
    let plate = hover_fill(
        plate,
        menu_row_fill(&theme, false),
        menu_row_fill(&theme, true),
    );
    let plate = press_scale(plate, true, button_motion::CONTROL_PRESS_SCALE)
        .role("button")
        .label(title.to_string())
        .on_press(on_press);
    el().px(ROW_INSET).child(plate)
}
