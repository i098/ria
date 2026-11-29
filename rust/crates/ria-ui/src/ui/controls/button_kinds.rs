// Ported from ardia apps/browser/src/components/ui/ButtonKinds.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The button kinds of `ButtonKinds.tsx`: stepper, pill, close and push.
//!
//! Changes from Ardia:
//! - Each kind is a stateless builder; Rune's `hover` and `press` tracks draw the fill a kind swaps to.
//! - A push button of kind `plain` draws no underline on hover (ButtonKinds.tsx:210): Rune text has none.
//! - The HUD close button's `hudWindow` material is Rune's `SystemMaterial::Glass`.

use rune::{El, SystemMaterial, el, row, text};

use crate::ui::motion::press::button_motion;
use crate::ui::primitives::symbol;
use crate::ui::theme::look;
use crate::ui::theme::tokens::{capsule, close_on_art, opacity, pill_height, space, stepper_size};
use crate::ui::theme::{ColorRoles, Theme};

use super::button::{hover_fill, hover_swap, press_scale};

/// `StyleSheet.hairlineWidth * 2`.
// shortcut: 1 pt is two Retina hairlines; on a 1x display it is 1 pt where Ardia draws 2 pt, upgrade when a view can read the scale factor.
pub const HAIRLINE_X2: f32 = 1.0;

const CHIP_DIM: f32 = 0.85;
const PANEL_CLOSE_BOX: f32 = 22.0;
const HUD_CLOSE_BOX: f32 = 23.0;
const ART_CLOSE_BOX: f32 = 22.0;
/// The default tooltip of a close button (ButtonKinds.tsx:132).
pub const DISMISS: &str = "Dismiss";

/// `pillLook` (ButtonKinds.tsx:19-28): the fill and text of a pill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PillLook {
    pub fill: rune::Color,
    pub text: rune::Color,
    /// A primary chip dims under the pointer and under a press.
    pub dim: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillTone {
    Chip,
    Prompt,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PillSize {
    M,
    L,
    Xl,
    /// A prompt with no size: the prompt height with tile corners.
    #[default]
    Prompt,
}

pub fn pill_look(
    roles: &ColorRoles,
    tone: PillTone,
    primary: bool,
    pressed: bool,
    hovered: bool,
) -> PillLook {
    match (tone, primary) {
        (PillTone::Chip, true) => PillLook {
            fill: roles.text_primary,
            text: roles.on_primary,
            dim: pressed || hovered,
        },
        (PillTone::Chip, false) => PillLook {
            fill: if pressed {
                roles.toolbar_pressed
            } else if hovered {
                roles.toolbar_hover
            } else {
                roles.url_pill
            },
            text: roles.text_primary,
            dim: false,
        },
        (PillTone::Prompt, true) => PillLook {
            fill: if pressed {
                roles.go_button_pressed
            } else if hovered {
                roles.go_button_hover
            } else {
                roles.go_button
            },
            text: roles.on_primary,
            dim: false,
        },
        (PillTone::Prompt, false) => PillLook {
            fill: if pressed {
                roles.prompt_fill_pressed
            } else if hovered {
                roles.prompt_fill_hover
            } else {
                roles.prompt_fill
            },
            text: roles.text_primary,
            dim: false,
        },
    }
}

/// The pressable a kind wraps its plate in: role, label, tooltip, the disabled dim and the press scale.
fn pressable<S: 'static>(
    plate: El,
    label: String,
    tooltip: Option<String>,
    disabled: bool,
    scale: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let mut press = plate
        .role("button")
        .label(label)
        .focusable(!disabled)
        .disabled(disabled);
    if let Some(tip) = tooltip {
        press = press.help(tip);
    }
    if disabled {
        return press.opacity(opacity::DISABLED);
    }
    let press = press_scale(press, true, scale);
    if super::inert() {
        return press.no_window_drag();
    }
    press.on_press(on_press).no_window_drag()
}

/// `Button variant="stepper"` (ButtonKinds.tsx:30-53): 24 x 20, a two-hairline `controlBorder` and a 10 pt glyph.
pub struct Stepper {
    pub icon: &'static str,
    pub width: f32,
    pub height: f32,
    pub tooltip: String,
    pub disabled: bool,
}

impl Stepper {
    pub fn new(icon: &'static str, tooltip: impl Into<String>) -> Self {
        Stepper {
            icon,
            width: stepper_size::WIDTH,
            height: stepper_size::HEIGHT,
            tooltip: tooltip.into(),
            disabled: false,
        }
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn build<S: 'static>(self, theme: &Theme, on_press: impl Fn(&mut S) + 'static) -> El {
        let roles = &theme.roles;
        let glyph = el().size(12.0, 12.0).center().child(symbol(
            self.icon,
            10.0,
            look::WeightName::Regular,
            roles.icon,
        ));
        let plate = el()
            .size(self.width, self.height)
            .radius(look::radius(look::RadiusName::Control))
            .center()
            .border(HAIRLINE_X2, roles.control_border)
            .child(glyph);
        // A disabled stepper keeps its rest fill (HoverSwap is not shown).
        let plate = if self.disabled {
            plate.fill(roles.control)
        } else {
            hover_swap(
                plate,
                roles.control,
                roles.control_hover,
                roles.control_pressed,
            )
        };
        pressable(
            plate,
            self.tooltip.clone(),
            Some(self.tooltip),
            self.disabled,
            button_motion::ICON_PRESS_SCALE,
            on_press,
        )
    }
}

/// `Button variant="pill"` (ButtonKinds.tsx:59-128).
pub struct Pill {
    pub title: String,
    pub tone: PillTone,
    pub primary: bool,
    /// A chip's size; a prompt's size is `None` for tile corners (ButtonKinds.tsx:101).
    pub size: Option<PillSize>,
    pub icon: Option<&'static str>,
    /// A chip's height in place of its size's.
    pub height: Option<f32>,
    pub disabled: bool,
}

impl Pill {
    /// A chip: `urlPill` at rest, `textPrimary` when primary.
    pub fn chip(title: impl Into<String>) -> Self {
        Pill {
            title: title.into(),
            tone: PillTone::Chip,
            primary: false,
            size: None,
            icon: None,
            height: None,
            disabled: false,
        }
    }
    /// A prompt: `promptFill` at rest, the go button when primary.
    pub fn prompt(title: impl Into<String>) -> Self {
        Pill {
            title: title.into(),
            tone: PillTone::Prompt,
            primary: false,
            size: None,
            icon: None,
            height: None,
            disabled: false,
        }
    }
    pub fn primary(mut self, on: bool) -> Self {
        self.primary = on;
        self
    }
    pub fn size(mut self, size: PillSize) -> Self {
        self.size = Some(size);
        self
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// The pill's height (ButtonKinds.tsx:65, 96): its own, its size's, an `m` chip, or the prompt height.
    pub fn height(&self) -> f32 {
        self.height.unwrap_or(match self.size {
            Some(PillSize::M) => pill_height::M,
            Some(PillSize::L) => pill_height::L,
            Some(PillSize::Xl) => pill_height::XL,
            Some(PillSize::Prompt) => pill_height::PROMPT,
            None if matches!(self.tone, PillTone::Chip) => pill_height::M,
            None => pill_height::PROMPT,
        })
    }

    pub fn build<S: 'static>(self, theme: &Theme, on_press: impl Fn(&mut S) + 'static) -> El {
        let roles = &theme.roles;
        let tone = self.tone;
        let height = self.height();
        let rest = pill_look(roles, tone, self.primary, false, false);
        let hovered = pill_look(roles, tone, self.primary, false, true);
        let pressed = pill_look(roles, tone, self.primary, true, false);
        // A prompt with no size has tile corners; every other pill is a capsule (ButtonKinds.tsx:77, 120).
        let capsule_ = tone == PillTone::Chip || self.size.is_some();
        let corner = if capsule_ {
            capsule(height)
        } else {
            look::radius(look::RadiusName::Tile)
        };
        let (pad, font_size) = match tone {
            PillTone::Chip => (space::M, look::TypeSize::Small),
            PillTone::Prompt => (space::L, look::TypeSize::Body),
        };
        let mut content = row()
            .h(height)
            .center_y()
            .px(pad)
            .gap(space::XS)
            .radius(corner)
            .fill(rest.fill);
        if let Some(icon) = self.icon {
            content = content.child(el().size(14.0, 14.0).center().child(symbol(
                icon,
                10.5,
                look::WeightName::Regular,
                rest.text,
            )));
        }
        let content = content.child(
            text(self.title.clone())
                .font(super::font(font_size, look::WeightName::Medium))
                .color(rest.text),
        );
        // A disabled prompt never shows a hover or a press (ButtonKinds.tsx:116).
        let content = if self.disabled {
            content
        } else {
            hover_swap(content, rest.fill, hovered.fill, pressed.fill)
        };
        let content = if self.disabled {
            content.opacity(opacity::DISABLED)
        } else {
            // A primary chip dims under the pointer and under a press (ButtonKinds.tsx:76).
            content.opacity(if rest.dim { CHIP_DIM } else { 1.0 })
        };
        pressable(
            content,
            self.title.clone(),
            None,
            self.disabled,
            button_motion::CONTROL_PRESS_SCALE,
            on_press,
        )
    }
}

/// `Button variant="close"` (ButtonKinds.tsx:130-172).
pub struct Close {
    pub look: CloseLook,
    /// `art` only: the box, 22 by default.
    pub box_: Option<f32>,
    /// `art` only: the corner, a disc by default.
    pub radius: Option<f32>,
    pub tooltip: Option<String>,
    pub label: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseLook {
    Panel,
    Art,
    Hud,
}

/// The panel close button's box (ButtonKinds.tsx:174 `PANEL_CLOSE_SIZE`).
pub const PANEL_CLOSE_SIZE: f32 = PANEL_CLOSE_BOX;

impl Close {
    pub fn new(look: CloseLook) -> Self {
        Close {
            look,
            box_: None,
            radius: None,
            tooltip: None,
            label: None,
        }
    }
    pub fn box_(mut self, box_: f32) -> Self {
        self.box_ = Some(box_);
        self
    }
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }
    pub fn tooltip(mut self, tip: impl Into<String>) -> Self {
        self.tooltip = Some(tip.into());
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn build<S: 'static>(self, theme: &Theme, on_press: impl Fn(&mut S) + 'static) -> El {
        let roles = &theme.roles;
        let tooltip = self.tooltip.clone().unwrap_or_else(|| DISMISS.to_owned());
        // The panel close button has no accessibility label of its own (ButtonKinds.tsx:136).
        let label = match (self.look, &self.label) {
            (_, Some(label)) => label.clone(),
            (CloseLook::Panel, None) => String::new(),
            _ => tooltip.clone(),
        };
        let plate = match self.look {
            CloseLook::Panel => hover_fill(
                el().size(PANEL_CLOSE_BOX, PANEL_CLOSE_BOX)
                    .radius(look::radius(look::RadiusName::Control))
                    .center()
                    .child(el().size(14.0, 14.0).center().child(symbol(
                        "xmark",
                        9.0,
                        look::WeightName::Regular,
                        roles.text_secondary,
                    ))),
                roles.toolbar_hover,
                rune::Color::TRANSPARENT,
            ),
            CloseLook::Art => {
                let size = self.box_.unwrap_or(ART_CLOSE_BOX);
                hover_swap(
                    el().size(size, size)
                        .radius(self.radius.unwrap_or_else(|| capsule(size)))
                        .center()
                        .child(symbol(
                            "xmark",
                            11.0,
                            look::WeightName::Regular,
                            close_on_art::GLYPH,
                        )),
                    close_on_art::REST,
                    close_on_art::HOVER,
                    close_on_art::PRESSED,
                )
            }
            CloseLook::Hud => {
                let corner = capsule(HUD_CLOSE_BOX);
                let glass = el()
                    .size(HUD_CLOSE_BOX, HUD_CLOSE_BOX)
                    .absolute(0.0, 0.0)
                    .system_material(SystemMaterial::Glass)
                    .radius(corner);
                let fill = hover_fill(
                    el().size(HUD_CLOSE_BOX, HUD_CLOSE_BOX)
                        .absolute(0.0, 0.0)
                        .radius(corner)
                        .fill(roles.hud_close_fill)
                        .border(1.0, roles.hud_close_border),
                    roles.hud_close_hover,
                    rune::Color::TRANSPARENT,
                );
                el().size(HUD_CLOSE_BOX, HUD_CLOSE_BOX)
                    .radius(corner)
                    .center()
                    .child(glass)
                    .child(fill)
                    .child(
                        el().size(HUD_CLOSE_BOX, HUD_CLOSE_BOX)
                            .center()
                            .child(symbol(
                                "xmark",
                                10.0,
                                look::WeightName::Regular,
                                roles.hud_close_glyph,
                            )),
                    )
            }
        };
        let tip = Some(tooltip);
        pressable(
            plate,
            label,
            tip,
            false,
            button_motion::ICON_PRESS_SCALE,
            on_press,
        )
    }
}

/// `Button` of kind push (ButtonKinds.tsx:186-217).
pub struct Push {
    pub title: String,
    pub kind: PushKind,
    pub icon: Option<&'static str>,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PushKind {
    #[default]
    Default,
    Primary,
    Destructive,
    Plain,
}

impl Push {
    pub fn new(title: impl Into<String>) -> Self {
        Push {
            title: title.into(),
            kind: PushKind::Default,
            icon: None,
            disabled: false,
        }
    }
    pub fn kind(mut self, kind: PushKind) -> Self {
        self.kind = kind;
        self
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// The text and icon colour of the kind (ButtonKinds.tsx:191).
    pub fn ink(&self, roles: &ColorRoles) -> rune::Color {
        match self.kind {
            PushKind::Primary => roles.on_accent,
            PushKind::Destructive => roles.destructive,
            PushKind::Plain => roles.form_accent,
            PushKind::Default => roles.text_primary,
        }
    }

    pub fn build<S: 'static>(self, theme: &Theme, on_press: impl Fn(&mut S) + 'static) -> El {
        let roles = &theme.roles;
        let plain = self.kind == PushKind::Plain;
        let primary = self.kind == PushKind::Primary;
        let ink = self.ink(roles);
        let mut content = row().center_y();
        // A plain push button has no plate: no height, no padding and no border (ButtonKinds.tsx:198-207).
        let (height, pad, gap) = if plain {
            (None, 0.0, 0.0)
        } else {
            (Some(22.0), space::ML, space::XS)
        };
        if let Some(height) = height {
            content = content.h(height);
        }
        content = content.px(pad).gap(gap);
        if let Some(icon) = self.icon {
            content = content.child(el().size(13.0, 13.0).center().child(symbol(
                icon,
                11.0,
                look::WeightName::Regular,
                ink,
            )));
        }
        // shortcut: a plain push button's underline on hover (ButtonKinds.tsx:210) is not drawn; Rune text has no underline.
        content = content.child(
            text(self.title.clone())
                .font(super::font(look::TypeSize::Body, look::WeightName::Regular))
                .color(ink),
        );
        if plain {
            content = content.radius(0.0);
        } else {
            content = content.radius(look::radius(look::RadiusName::Control));
            if primary {
                // A primary button fills with the accent; a press darkens it (ButtonKinds.tsx:202).
                content = content
                    .fill(roles.form_accent)
                    .press(roles.form_accent_pressed)
                    .radius(look::radius(look::RadiusName::Control));
            } else {
                content = content.border(HAIRLINE_X2, roles.control_border);
                if !self.disabled {
                    content = hover_swap(
                        content,
                        roles.control,
                        roles.control_hover,
                        roles.control_pressed,
                    );
                } else {
                    content = content.fill(roles.control);
                }
            }
        }
        let scale = button_motion::CONTROL_PRESS_SCALE;
        pressable(
            content,
            self.title.clone(),
            None,
            self.disabled,
            scale,
            on_press,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles() -> ColorRoles {
        crate::ui::theme::DARK_ROLES
    }

    #[test]
    fn pill_height_follows_tone_size_and_override() {
        assert_eq!(Pill::chip("a").height(), pill_height::M);
        assert_eq!(Pill::chip("a").size(PillSize::Xl).height(), pill_height::XL);
        let mut pill = Pill::chip("a").size(PillSize::Xl);
        pill.height = Some(18.0);
        assert_eq!(pill.height(), 18.0);
        assert_eq!(Pill::prompt("a").height(), pill_height::PROMPT);
        assert_eq!(Pill::prompt("a").size(PillSize::L).height(), pill_height::L);
    }

    #[test]
    fn a_primary_chip_dims_only_under_the_pointer_or_a_press() {
        let r = roles();
        assert!(!pill_look(&r, PillTone::Chip, true, false, false).dim);
        assert!(pill_look(&r, PillTone::Chip, true, false, true).dim);
        assert!(pill_look(&r, PillTone::Chip, true, true, false).dim);
        assert!(!pill_look(&r, PillTone::Chip, false, true, true).dim);
        assert!(!pill_look(&r, PillTone::Prompt, true, true, true).dim);
    }

    #[test]
    fn a_chip_fills_from_the_toolbar_roles_and_a_prompt_from_its_own() {
        let r = roles();
        assert_eq!(
            pill_look(&r, PillTone::Chip, false, false, false).fill,
            r.url_pill
        );
        assert_eq!(
            pill_look(&r, PillTone::Chip, false, false, true).fill,
            r.toolbar_hover
        );
        assert_eq!(
            pill_look(&r, PillTone::Chip, false, true, false).fill,
            r.toolbar_pressed
        );
        assert_eq!(
            pill_look(&r, PillTone::Prompt, false, true, false).fill,
            r.prompt_fill_pressed
        );
        assert_eq!(
            pill_look(&r, PillTone::Prompt, true, false, true).fill,
            r.go_button_hover
        );
        assert_eq!(
            pill_look(&r, PillTone::Prompt, true, false, false).text,
            r.on_primary
        );
        assert_eq!(
            pill_look(&r, PillTone::Prompt, false, false, false).text,
            r.text_primary
        );
    }

    #[test]
    fn push_ink_follows_the_kind() {
        let r = roles();
        assert_eq!(Push::new("a").ink(&r), r.text_primary);
        assert_eq!(Push::new("a").kind(PushKind::Primary).ink(&r), r.on_accent);
        assert_eq!(
            Push::new("a").kind(PushKind::Destructive).ink(&r),
            r.destructive
        );
        assert_eq!(Push::new("a").kind(PushKind::Plain).ink(&r), r.form_accent);
    }
}
