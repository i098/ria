// Ported from ardia apps/browser/src/components/ui/Field.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pickers of `Field.tsx`: `PopUp`, `Checkbox` and `RingCheck`.
//!
//! Changes from Ardia:
//! - A pop-up takes an `id`, unique in its window: Rune opens a menu over an element by its key.
//! - Ardia's `POP_UP_CHROME` is a constant (`accentUpDown`, platformChrome.ts:24), so both forms of a pop-up draw
//!   the up-down chevron and the boxed title takes the spare width.
//! - A boxed check reads as `checkbox` with its state. Ardia gives that role to the ring check only.
//! - A check ring's fade and scale are Rune's property motion, which follows what caused the frame: a change a poll
//!   brings lands at once, where Ardia fades every change.

use std::rc::Rc;

use rune::{El, PopupItem, PopupMenu, Tx, el, row, text};

use crate::ui::motion::press::button_motion;
use crate::ui::motion::{curve, duration};
use crate::ui::primitives::symbol;
use crate::ui::theme::Theme;
use crate::ui::theme::look;
use crate::ui::theme::tokens::{capsule, opacity, space};

use super::{
    button::{ClickModifiers, hover_fill, press_scale},
    button_kinds::HAIRLINE_X2,
};

const POP_UP_HEIGHT: f32 = 22.0;
const INDICATOR: f32 = 16.0;
const INDICATOR_GLYPH: f32 = 8.0;
/// `PLAIN_POPUP` of the native form (Field.tsx:274).
const PLAIN_MAX_WIDTH: f32 = 260.0;
const PLAIN_GLYPH: f32 = 9.0;
const PLAIN_GLYPH_BOX: (f32, f32) = (10.0, 14.0);
const CHECK_BOX: f32 = 14.0;
const CHECK_GLYPH: f32 = 9.0;
/// `CHECK_RING_BORDER` (Field.tsx:278).
const RING_BORDER: f32 = 1.5;

/// One choice of a pop-up (`Option`, Field.tsx:198).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickOption {
    pub value: &'static str,
    pub title: &'static str,
    /// The choice's menu item starts with a separator.
    pub separator_before: bool,
}

impl PickOption {
    pub fn new(value: &'static str, title: &'static str) -> Self {
        PickOption {
            value,
            title,
            separator_before: false,
        }
    }
    pub fn separator(mut self) -> Self {
        self.separator_before = true;
        self
    }
}

/// The title a pop-up shows: the chosen option's (Field.tsx:226).
pub fn current_title(options: &[PickOption], value: &str) -> Option<&'static str> {
    options
        .iter()
        .find(|option| option.value == value)
        .map(|option| option.title)
}

/// The menu of a pop-up (Field.tsx:232-237): the current choice checked, a separator where an option asks for one.
pub fn menu(options: &[PickOption], value: &str) -> PopupMenu {
    let mut menu = PopupMenu::new();
    for option in options {
        if option.separator_before {
            menu = menu.separator();
        }
        menu = menu.item(PopupItem::new(option.value, option.title).checked(option.value == value));
    }
    menu
}

/// `PopUp` (Field.tsx:198-271): a button that opens a menu of choices.
#[derive(Clone)]
pub struct PopUp {
    /// Unique in its window.
    pub id: &'static str,
    pub value: &'static str,
    pub options: Vec<PickOption>,
    pub min_width: f32,
    pub disabled: bool,
    pub accessibility_label: Option<String>,
}

impl PopUp {
    pub fn new(id: &'static str, value: &'static str, options: Vec<PickOption>) -> Self {
        PopUp {
            id,
            value,
            options,
            min_width: 120.0,
            disabled: false,
            accessibility_label: None,
        }
    }
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Build the pop-up. `on_change` gets the picked value; no pick, an unknown one or the current one changes
    /// nothing (Field.tsx:241).
    pub fn build<S: 'static>(
        self,
        theme: &Theme,
        on_change: impl Fn(&mut S, &'static str) + 'static,
    ) -> El {
        let roles = &theme.roles;
        let native = crate::ui::theme::use_native_form();
        let title = current_title(&self.options, self.value)
            .unwrap_or_default()
            .to_owned();
        let label = text(title.clone())
            .font(super::font(look::TypeSize::Body, look::WeightName::Regular))
            .color(roles.text_primary)
            .truncate();
        // The native form is a plain row that grows to its title, right-aligned (Field.tsx:245-248).
        let plate = if native {
            row()
                .max_w(PLAIN_MAX_WIDTH)
                .h(POP_UP_HEIGHT)
                .radius(look::radius(look::RadiusName::Control))
                .pl(space::S)
                .pr(space::XXS)
                .gap(space::XS)
                .items_center()
                .child(el().grow(1.0))
                .child(label.shrink())
                .child(
                    el().size(PLAIN_GLYPH_BOX.0, PLAIN_GLYPH_BOX.1)
                        .center()
                        .child(symbol(
                            "chevron.up.chevron.down",
                            PLAIN_GLYPH,
                            look::WeightName::Regular,
                            roles.text_secondary,
                        )),
                )
        } else {
            let indicator = el()
                .size(INDICATOR, INDICATOR)
                .radius(look::radius(look::RadiusName::Control))
                .fill(roles.form_accent)
                .center()
                .child(symbol(
                    "chevron.up.chevron.down",
                    INDICATOR_GLYPH,
                    look::WeightName::Regular,
                    roles.on_accent,
                ));
            row()
                .min_w(self.min_width)
                .h(POP_UP_HEIGHT)
                .radius(look::radius(look::RadiusName::Control))
                .pl(space::M)
                .pr(space::XS)
                .gap(space::S)
                .items_center()
                .border(HAIRLINE_X2, roles.control_border)
                .child(label.grow(1.0))
                .child(indicator)
        };
        // The native form rests on no fill of its own (Field.tsx:244).
        let plate = if native {
            hover_fill(plate, roles.control_hover, roles.control_pressed)
        } else {
            hover_fill(
                plate.fill(roles.control),
                roles.control_hover,
                roles.control_pressed,
            )
        };
        let mut press = el()
            .key(self.id)
            .role("button")
            .focusable(!self.disabled)
            .disabled(self.disabled)
            .child(plate);
        if let Some(label) = self.accessibility_label.clone() {
            press = press.label(label).a11y_value(title);
        }
        // The native form and a disabled pop-up keep their press scale off (Field.tsx:217).
        let mut press = press_scale(
            press,
            !self.disabled && !native,
            button_motion::CONTROL_PRESS_SCALE,
        );
        if !self.disabled && !super::inert() {
            let options = self.options.clone();
            let value = self.value;
            let on_change = Rc::new(on_change);
            let id = self.id;
            press = press.on_press_tx(move |_: &mut S, tx: &mut Tx| {
                let known = options.clone();
                let on_change = Rc::clone(&on_change);
                tx.popup_menu(
                    menu(&options, value),
                    id,
                    move |s, picked: Option<&str>, _| {
                        if let Some(picked) = picked
                            .and_then(|picked| known.iter().find(|option| option.value == picked))
                            && picked.value != value
                        {
                            on_change(s, picked.value);
                        }
                    },
                );
            });
        }
        if self.disabled {
            press = press.opacity(opacity::DISABLED);
        }
        press
    }
}

/// The `look` of a check (Field.tsx:302): a boxed check with a label, or a ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckLook {
    #[default]
    Form,
    Ring,
}

/// The `size` of a ring check (`CHECK_RING`, Field.tsx:276).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckSize {
    /// A 14 pt ring with an 8 pt check.
    S,
    /// An 18 pt ring with a 10 pt check.
    #[default]
    M,
}

impl CheckSize {
    fn ring(self) -> (f32, f32) {
        match self {
            CheckSize::S => (14.0, 8.0),
            CheckSize::M => (18.0, 10.0),
        }
    }
}

/// `Checkbox` (Field.tsx:296-353). `on_change` is `None` for a check that only shows a value.
pub struct Checkbox {
    pub value: bool,
    /// The check stands for some of a set: off, it shows a dash.
    pub mixed: bool,
    pub look: CheckLook,
    pub size: CheckSize,
    pub label: Option<String>,
    pub disabled: bool,
}

impl Checkbox {
    pub fn new(value: bool) -> Self {
        Checkbox {
            value,
            mixed: false,
            look: CheckLook::Form,
            size: CheckSize::M,
            label: None,
            disabled: false,
        }
    }
    pub fn mixed(mut self) -> Self {
        self.mixed = true;
        self
    }
    pub fn look(mut self, look: CheckLook) -> Self {
        self.look = look;
        self
    }
    pub fn size(mut self, size: CheckSize) -> Self {
        self.size = size;
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Build the check. `on_change` gets the next value and, for a boxed check, the modifiers held at the click.
    pub fn build<S: 'static>(
        self,
        theme: &Theme,
        on_change: Option<impl Fn(&mut S, bool, ClickModifiers) + 'static>,
    ) -> El {
        let roles = &theme.roles;
        let on = self.value || self.mixed;
        // A ring with nothing to change is a plain mark (Field.tsx:308).
        if self.look == CheckLook::Ring && on_change.is_none() {
            return ring_check(theme, on, self.size);
        }
        let on_change = on_change.map(Rc::new);
        let value = self.value;
        let pressable = on_change.is_some() && !self.disabled;
        let mut press = if self.look == CheckLook::Ring {
            let (ring, _) = self.size.ring();
            let frame = press_scale(
                el().size(ring, ring)
                    .child(ring_check(theme, on, self.size)),
                pressable,
                button_motion::ICON_PRESS_SCALE,
            );
            let mut press = el().role("checkbox").child(frame);
            if let Some(on_change) = on_change.as_ref().filter(|_| !super::inert()) {
                let on_change = Rc::clone(on_change);
                press = press
                    .on_press(move |s: &mut S| on_change(s, !value, ClickModifiers::default()));
            }
            press
        } else {
            let glyph = if self.mixed && !self.value {
                "minus"
            } else {
                "checkmark"
            };
            let mut box_ = el()
                .size(CHECK_BOX, CHECK_BOX)
                .radius(look::radius(look::RadiusName::Control));
            if on {
                box_ = box_.fill(roles.form_accent).child(symbol(
                    glyph,
                    CHECK_GLYPH,
                    look::WeightName::Regular,
                    roles.on_accent,
                ));
            } else {
                box_ = box_
                    .fill(roles.control)
                    .border(HAIRLINE_X2, roles.control_border);
            }
            let mut press = row()
                .items_center()
                .gap(space::M)
                .role("checkbox")
                .child(press_scale(
                    box_,
                    pressable,
                    button_motion::ICON_PRESS_SCALE,
                ));
            if let Some(label) = self.label.clone() {
                press = press.child(
                    text(label)
                        .font(super::font(look::TypeSize::Body, look::WeightName::Regular))
                        .color(roles.text_primary),
                );
            }
            if let Some(on_change) = on_change.as_ref().filter(|_| !super::inert()) {
                let on_change = Rc::clone(on_change);
                press = press
                    .on_press_tx(move |s: &mut S, tx: &mut Tx| on_change(s, !value, tx.mods()));
            }
            press
        };
        press = press
            .checked(value)
            .focusable(pressable)
            .disabled(!pressable);
        if self.disabled {
            press = press.opacity(opacity::DISABLED);
        }
        press
    }
}

/// `RingCheck` (Field.tsx:357-397): a ring that fills with a check, fading and growing from 0.6 over `duration.base`
/// on `curve.enter`.
pub fn ring_check(theme: &Theme, on: bool, size: CheckSize) -> El {
    let roles = &theme.roles;
    let (ring, glyph) = size.ring();
    let corner = capsule(ring);
    el().size(ring, ring)
        .radius(corner)
        .fill(roles.ring_radio_fill)
        .border(RING_BORDER, roles.ring_radio_border)
        .clip_corners([corner; 4])
        .child(
            el().size(ring, ring)
                .radius(corner)
                .fill(roles.ring_radio_on)
                .absolute(-RING_BORDER, -RING_BORDER)
                .opacity(if on { 1.0 } else { 0.0 })
                .opacity_motion(curve::ENTER.tween(duration::BASE))
                .scale(if on { 1.0 } else { 0.6 })
                .scale_motion(curve::ENTER.tween(duration::BASE))
                .center()
                .child(symbol(
                    "checkmark",
                    glyph,
                    look::WeightName::Regular,
                    roles.on_primary,
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Vec<PickOption> {
        vec![
            PickOption::new("system", "System"),
            PickOption::new("light", "Light").separator(),
            PickOption::new("dark", "Dark"),
        ]
    }

    #[test]
    fn a_menu_checks_the_current_choice_and_separates_where_asked() {
        assert_eq!(
            menu(&options(), "light"),
            PopupMenu::new()
                .item(PopupItem::new("system", "System"))
                .separator()
                .item(PopupItem::new("light", "Light").checked(true))
                .item(PopupItem::new("dark", "Dark")),
        );
    }

    #[test]
    fn a_pop_up_shows_its_choice_and_nothing_for_an_unknown_one() {
        assert_eq!(current_title(&options(), "dark"), Some("Dark"));
        assert_eq!(current_title(&options(), "nope"), None);
    }

    #[test]
    fn a_ring_check_scales_with_its_size() {
        assert_eq!(CheckSize::S.ring(), (14.0, 8.0));
        assert_eq!(CheckSize::M.ring(), (18.0, 10.0));
    }
}
