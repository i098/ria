// Ported from ardia apps/browser/src/components/onboarding/SetupLines.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SetupLines`: the app icon over a 260 pt card with a heading and one checked ring per line.
//!
//! Changes from Ardia:
//! - `assets/app-icon.png` is not bundled yet: [`app_icon`] draws a rounded tile of the accent with a globe.
//!   shortcut: drawn placeholder icon, use the real app icon when the build lane bundles assets.

use rune::{El, col, el, row};

use super::browser_icons::icon_radius;
use crate::onboarding::frame::choice_card::ChoiceCard;
use crate::onboarding::frame::parts::colors;
use crate::ui::controls::{CheckLook, CheckSize, Checkbox, ClickModifiers};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, ink, line_height, radius, space, use_theme,
};

/// `CARD_WIDTH` (SetupLines.tsx:10).
const CARD_WIDTH: f32 = 260.0;
/// The side of the icon above the card (SetupLines.tsx:16).
const ICON: f32 = 72.0;

/// The Ria app icon at `size` points (`require("assets/app-icon.png")`).
pub fn app_icon(size: f32) -> El {
    let theme = use_theme();
    el().size(size, size)
        .radius(icon_radius(size))
        .continuous_corners()
        .fill(theme.accent)
        .center()
        .child(symbol("globe", size * 0.5, WeightName::Regular, ink::WHITE))
}

/// `SetupLines` (SetupLines.tsx:12-31).
pub fn setup_lines<S: 'static>(heading: &str, lines: &[String]) -> El {
    let c = colors();
    let theme = use_theme();
    let card = ChoiceCard::new(radius(RadiusName::Sheet))
        .plain(true)
        .fill(c.card)
        .build(col())
        .w(CARD_WIDTH)
        .padding(space::XL)
        .gap(space::M)
        .child(
            Text::new(heading)
                .size(TypeSize::Caption)
                .color(c.subtitle)
                .line_height(line_height(TypeSize::Caption))
                .build(),
        )
        .children(lines.iter().map(|line| {
            row()
                .w_full()
                .items_start()
                .gap(space::M)
                .child(
                    Checkbox::new(true)
                        .look(CheckLook::Ring)
                        .size(CheckSize::S)
                        .build(&theme, None::<fn(&mut S, bool, ClickModifiers)>),
                )
                .child(
                    Text::new(line.clone())
                        .size(TypeSize::Small)
                        .color(c.title)
                        .line_height(prose_line_height::small())
                        .build()
                        .grow(1.0)
                        .shrink(),
                )
        }));
    col()
        .items_center()
        .gap(space::XXXL)
        .child(app_icon(ICON))
        .child(card)
}
