// Ported from ardia apps/browser/src/components/ntp/Personalize.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PersonalizeButton` and `PersonalizePanel`: the paint palette button at the bottom right of the New Tab page,
//! and the panel it opens with the theme swatches and the tab layout picker.
//!
//! Changes from Ardia:
//! - The swatches are the `ThemePicker` of `settings::theme`, and the layout cards are `tab_layout_picker` of
//!   `onboarding::layout` (`TabLayoutPicker`, issue #420); both write their own stores, as in Ardia.
//! - The press dip scales the whole button, not only the glyph: Rune's press scale belongs to the element that
//!   takes the press.
//! - `closePersonalizePanelOf(windowId)` on unmount has no window lifecycle to run on yet; the panel closes on a
//!   second press, on a press outside it, or with the window's fixture.

use rune::{El, SpringPair, Transition, col, el};

use super::{Cards, act, hovered, set_hovered};
use crate::ntp::page::tokens::personalize_panel;
use crate::onboarding::layout::tab_picker::tab_layout_picker;
use crate::settings::theme::theme_editor::ThemePicker;
use crate::ui::floating::Panel;
use crate::ui::motion::motion_allowed;
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::tokens::shadow;
use crate::ui::theme::{TypeSize, WeightName, space, use_theme};

/// `PERSONALIZE_COPY` (`components/onboarding/Personalize.tsx:11-16`).
pub mod copy {
    pub const TITLE: &str = "Make it yours";
    pub const SUBTITLE: &str = "Pick the theme color and layout that feel right for you.";
    pub const LAYOUTS: &str = "Choose how you would like to view your tabs:";
    pub const BUTTON: &str = "Personalize";
    pub const CLOSE: &str = "Close Personalize";
}

const INSET: f32 = space::XL;
const BUTTON: f32 = 30.0;
const GLYPH_DROP: f32 = 1.5;
pub const PANEL_WIDTH: f32 = 432.0;
const KEY: &str = "ntp-personalize";
/// The rise and the scale the panel springs in from (`Personalize.tsx:73-74`).
const RISE: f32 = 8.0;
const FROM_SCALE: f32 = 0.97;

/// `PersonalizeButton` (`Personalize.tsx:17-55`): the panel when it is open, then the button.
pub fn personalize<S: 'static>(cards: &dyn Cards, window: &str) -> Vec<El> {
    let theme = use_theme();
    let open = cards.personalize(window).is_some();
    let hover = hovered(KEY);
    let lit = hover || open;
    let id = window.to_owned();
    let mut button = el()
        .key(KEY)
        .pin(None, None, Some(INSET), Some(INSET - GLYPH_DROP))
        .size(BUTTON, BUTTON)
        .radius(BUTTON / 2.0)
        .center()
        .press(theme.roles.toolbar_pressed)
        .press_scale(button_motion::ICON_PRESS_SCALE)
        .role("button")
        .label(copy::BUTTON)
        .help(copy::BUTTON)
        .expanded(open)
        .focusable(true)
        .child(symbol(
            "paintpalette",
            14.0,
            WeightName::Regular,
            if lit {
                theme.roles.icon
            } else {
                theme.roles.text_tertiary
            },
        ))
        .on_hover_change(|_: &mut S, on, _| set_hovered(KEY, on))
        .on_press(move |_: &mut S| {
            let next = if open { None } else { Some(id.as_str()) };
            act(|h| h.set_personalize(next));
        })
        .no_window_drag();
    if lit {
        button = button.fill(theme.roles.toolbar_hover);
    }
    let mut out = Vec::new();
    if open {
        out.extend(panel::<S>(window));
    }
    out.push(button);
    out
}

/// `PersonalizePanel` (`Personalize.tsx:59-99`): a press catcher over the page and the panel above the button.
fn panel<S: 'static>(window: &str) -> [El; 2] {
    let close = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .label(copy::CLOSE)
        .on_press(|_: &mut S| act(|h| h.set_personalize(None)));
    let heading = col()
        .gap(space::XS)
        .child(
            Text::new(copy::TITLE)
                .size(TypeSize::Title)
                .weight(WeightName::Semibold)
                .build(),
        )
        .child(
            Text::new(copy::SUBTITLE)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .line_height(prose_line_height::small())
                .build(),
        );
    let layouts = col()
        .gap(space::M)
        .child(
            Text::new(copy::LAYOUTS)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        )
        .child(tab_layout_picker::<S>());
    let body = col()
        .padding(space::XL)
        .gap(space::XL)
        .child(heading)
        .children(
            ThemePicker::<S>::new(window)
                .size(28.0)
                .gap(space::XS)
                .build(),
        )
        .child(layouts);
    let panel = Panel::new(personalize_panel::radius())
        .shadow(shadow::DIALOG)
        .build()
        .key(format!("{KEY}-panel"))
        .pin(None, None, Some(INSET), Some(INSET + BUTTON + space::M))
        .w(PANEL_WIDTH)
        .child(body)
        .transition(entrance());
    [close, panel]
}

/// The panel springs in with opacity, an 8 pt rise and a 0.97 scale, and closes at once (`Personalize.tsx`).
fn entrance() -> Transition {
    if !motion_allowed() {
        return Transition::none();
    }
    let spring = personalize_panel::SPRING.rune();
    Transition::asymmetric(
        Transition::opacity()
            .combined(Transition::offset(0.0, RISE))
            .combined(Transition::scale(FROM_SCALE))
            .springs(SpringPair::new(spring, spring)),
        Transition::none(),
    )
}
