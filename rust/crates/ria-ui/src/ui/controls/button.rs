// Ported from ardia apps/browser/src/components/ui/Button.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Button`: the dispatcher, the icon button and the text button (Button.tsx).
//!
//! Changes from Ardia:
//! - Rune draws hover and press as element tracks, so each button is a stateless builder: a screen builds it each
//!   frame and Rune fades the hover fill (50 ms in, 200 ms out, `curve.fade`) and springs the press scale.
//! - Ardia swaps a plate's hover fill for its pressed fill; Rune stacks the two overlays, so [`hover_fill`] converts
//!   the press colour ([`press_over`]). [`press_scale`] applies the press-motion setting (A-001).
//! - The "lit" flag (Button.tsx:143, 231) is a [`Lit`] the screen keeps, because a Rune view has no component state.
//! - A toolbar button's long press (Button.tsx:56 `onLongPress`) is not built: Rune reports a press when the pointer
//!   releases and has no hook for a held mouse press. Its context menu is [`El::on_secondary_press`].
//! - A link's underline on hover (Button.tsx:238) and a text button's `hoverTone` are not drawn: Rune's hover track
//!   draws fills and Rune text has no underline.
//! - `TextLook` lives here; the plate, height and tone of each look are [`text_look`]'s rows (Button.tsx:197-201).

use std::rc::Rc;

use rune::{El, Tx, col, el, text};

use crate::ui::motion::press::button_motion;
use crate::ui::motion::{PressMotion, bounce_dip, hover_anim, press_motion, reduce_motion};
use crate::ui::primitives::symbol;
use crate::ui::theme::Theme;
use crate::ui::theme::look;
use crate::ui::theme::tokens::{capsule, icon_button, opacity, space};
use crate::ui::theme::{ToolbarRow, use_toolbar_row};

/// The menu a button opens on a secondary click, and where the click landed.
pub type ContextMenu<S> = Rc<dyn Fn(&mut S, rune::PointerPress, &mut Tx)>;

const ROW_GLYPH: f32 = 13.0;
const EXTENSION_GLYPH: f32 = 14.0;

/// `Button` (Button.tsx:90-105): the variant a screen asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Icon,
    Text,
    Pill,
    Stepper,
    Close,
    Push,
}

/// The modifiers held at a click (`lib/keys` `ClickModifiers`); Rune gives them as [`rune::Mods`].
pub type ClickModifiers = rune::Mods;

/// An `absolute` plate inside a larger press area (Button.tsx:13).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonHit {
    pub width: f32,
    pub height: f32,
    pub plate_x: f32,
    pub plate_y: f32,
    pub box_: Option<f32>,
    pub radius: Option<f32>,
}

/// The four fills of an icon button that does not use the toolbar roles (Button.tsx:15).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconPalette {
    pub icon: rune::Color,
    pub icon_disabled: rune::Color,
    pub hover: rune::Color,
    pub pressed: rune::Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconSize {
    Xs,
    S,
    M,
    L,
    #[default]
    Toolbar,
}

/// `look` of an icon button tied to the toolbar row (Button.tsx:22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconLook {
    Field,
    Row,
    Extension,
}

/// The icon button's box, glyph and radius (Button.tsx:113-121).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconMetrics {
    pub box_: f32,
    pub glyph: f32,
    pub radius: f32,
}

pub fn icon_metrics(
    look: Option<IconLook>,
    size: IconSize,
    row: &ToolbarRow,
    box_: Option<f32>,
    glyph: Option<f32>,
    radius: Option<f32>,
) -> IconMetrics {
    let (default_box, default_glyph, default_radius) = match look {
        Some(IconLook::Field) => (row.field_button, ROW_GLYPH, row.field_button_radius),
        Some(IconLook::Row) => (row.button, ROW_GLYPH, row.button_radius),
        Some(IconLook::Extension) => (row.extension_button, EXTENSION_GLYPH, row.button_radius),
        None => {
            let step = match size {
                IconSize::Xs => icon_button::XS,
                IconSize::S => icon_button::S,
                IconSize::M => icon_button::M,
                IconSize::L => icon_button::L,
                IconSize::Toolbar => icon_button::TOOLBAR,
            };
            (
                step.box_,
                step.glyph,
                if size == IconSize::Toolbar {
                    look::radius(look::RadiusName::Toolbar)
                } else {
                    look::radius(look::RadiusName::Control)
                },
            )
        }
    };
    IconMetrics {
        box_: box_.unwrap_or(default_box),
        glyph: glyph.unwrap_or(default_glyph),
        radius: radius.unwrap_or(default_radius),
    }
}

/// The plate's box and radius, and its place inside the press area (Button.tsx:128-157).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub box_: f32,
    pub radius: f32,
    pub x: f32,
    pub y: f32,
    /// The press area; the plate's box when there is no [`ButtonHit`].
    pub press_width: f32,
    pub press_height: f32,
}

pub fn plate(
    hit: Option<ButtonHit>,
    metrics: IconMetrics,
    capsule_: bool,
    radius: Option<f32>,
) -> Plate {
    let box_ = hit.and_then(|h| h.box_).unwrap_or(metrics.box_);
    let radius = hit
        .and_then(|h| h.radius)
        .or(radius)
        .unwrap_or(if capsule_ {
            capsule(box_)
        } else {
            metrics.radius
        });
    match hit {
        Some(h) => Plate {
            box_,
            radius,
            x: h.plate_x,
            y: h.plate_y,
            press_width: h.width,
            press_height: h.height,
        },
        None => Plate {
            box_,
            radius,
            x: 0.0,
            y: 0.0,
            press_width: box_,
            press_height: box_,
        },
    }
}

/// Whether a button shows its hover fill. A button is unlit until it is hovered or pressed, then lit for good
/// (Button.tsx:143, 231; rust/ANIMATIONS.md A-005). A clone shares the flag, so the screen's handle and the
/// button's handlers light the same button.
#[derive(Clone, Default)]
pub struct Lit(Rc<std::cell::Cell<bool>>);

impl Lit {
    pub fn new(on: bool) -> Lit {
        Lit(Rc::new(std::cell::Cell::new(on)))
    }
    pub fn get(&self) -> bool {
        self.0.get()
    }
}

/// The press overlay that, over the hover overlay Rune already shows, gives `pressed` over the fill: Ardia swaps
/// the hover fill for the pressed one (Button.tsx:151), Rune stacks the two overlays.
pub fn press_over(hover: rune::Color, pressed: rune::Color) -> rune::Color {
    if hover.a >= 0.999 {
        return pressed;
    }
    // Same hue overlays (black or white ramps) composite exactly; mixed hues come out close.
    pressed.alpha(((pressed.a - hover.a) / (1.0 - hover.a)).clamp(0.0, 1.0))
}

/// The hover fill of a plate (HoverFill.tsx; motion.ts `hoverFade`): the hover fill under the pointer and the
/// pressed fill under a press, fading in over 50 ms and out over 200 ms on `curve.fade`, at once under Reduce
/// Motion (A-003).
pub fn hover_fill(plate: El, hover: rune::Color, pressed: rune::Color) -> El {
    let (enter, exit) = (hover_anim(true, false), hover_anim(false, false));
    plate
        .hover(hover)
        .press(press_over(hover, pressed))
        .hover_motion(enter, exit)
}

/// `HoverSwap` (HoverFill.tsx:11-22): a plate that rests on `rest`, shows the hover fill under the pointer and the
/// pressed fill under a press.
pub fn hover_swap(plate: El, rest: rune::Color, hover: rune::Color, pressed: rune::Color) -> El {
    hover_fill(plate.fill(rest), hover, pressed)
}

/// `El::press_scale` as Ardia's press scale (motion.ts `usePressScaleMotion`, A-001): a disabled control and Reduce
/// Motion keep scale 1, the bounce setting dips to [`bounce_dip`], else the control dips to `scale`.
// shortcut: Rune's press track stands in for the stateful `Press` of the motion module; the 90 ms shortest hold and Ardia's press and release springs in bounce mode are not built, upgrade with `motion::press_scale` when a screen can own a `Press`.
pub fn press_scale(el: El, enabled: bool, scale: f32) -> El {
    let scale = match (enabled, reduce_motion(), press_motion()) {
        (true, Some(false), PressMotion::Bounce) => bounce_dip(scale),
        (true, Some(false), PressMotion::Still) => scale,
        _ => 1.0,
    };
    el.press_scale(scale)
}

/// `Button variant="icon"` (Button.tsx:111-195).
#[derive(Clone)]
pub struct IconButton {
    pub icon: Option<&'static str>,
    pub disabled: bool,
    pub active: bool,
    pub size: IconSize,
    pub glyph: Option<f32>,
    pub look: Option<IconLook>,
    pub capsule: bool,
    pub glyph_box: Option<f32>,
    pub box_: Option<f32>,
    pub radius: Option<f32>,
    pub tooltip: Option<String>,
    pub palette: Option<IconPalette>,
    pub color: Option<rune::Color>,
    pub hit: Option<ButtonHit>,
    /// A toolbar button reports the click modifiers and takes no window drag (Button.tsx:56, 176).
    pub toolbar: bool,
    pub badge: Option<El>,
    pub child: Option<El>,
}

impl IconButton {
    pub fn new(icon: &'static str) -> Self {
        IconButton {
            icon: Some(icon),
            disabled: false,
            active: false,
            size: IconSize::Toolbar,
            glyph: None,
            look: None,
            capsule: false,
            glyph_box: None,
            box_: None,
            radius: None,
            tooltip: None,
            palette: None,
            color: None,
            hit: None,
            toolbar: false,
            badge: None,
            child: None,
        }
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }
    pub fn size(mut self, size: IconSize) -> Self {
        self.size = size;
        self
    }
    pub fn look(mut self, look: IconLook) -> Self {
        self.look = Some(look);
        self
    }
    pub fn capsule(mut self) -> Self {
        self.capsule = true;
        self
    }
    pub fn tooltip(mut self, tip: impl Into<String>) -> Self {
        self.tooltip = Some(tip.into());
        self
    }
    pub fn palette(mut self, palette: IconPalette) -> Self {
        self.palette = Some(palette);
        self
    }
    pub fn color(mut self, color: rune::Color) -> Self {
        self.color = Some(color);
        self
    }
    pub fn hit(mut self, hit: ButtonHit) -> Self {
        self.hit = Some(hit);
        self
    }
    pub fn toolbar(mut self) -> Self {
        self.toolbar = true;
        self
    }
    pub fn badge(mut self, badge: El) -> Self {
        self.badge = Some(badge);
        self
    }
    /// A custom face in place of the icon (Button.tsx:28 `children`).
    pub fn child(mut self, child: El) -> Self {
        self.child = Some(child);
        self
    }

    /// Build the button (Button.tsx:125-195). `lit` is the screen's handle for this button. `on_press` gets the
    /// modifiers held at the click of a toolbar button, or none for any other.
    pub fn build<S: 'static>(
        self,
        theme: &Theme,
        lit: &Lit,
        on_press: impl Fn(&mut S, ClickModifiers) + 'static,
        on_context_menu: Option<ContextMenu<S>>,
    ) -> El {
        let roles = &theme.roles;
        let row = use_toolbar_row();
        let metrics = icon_metrics(
            self.look,
            self.size,
            &row,
            self.box_,
            self.glyph,
            self.radius,
        );
        let plate = plate(self.hit, metrics, self.capsule, self.radius);
        let hover = self.palette.map_or(roles.toolbar_hover, |p| p.hover);
        let pressed_fill = self.palette.map_or(roles.toolbar_pressed, |p| p.pressed);
        let ink = self.color.unwrap_or(match (self.disabled, self.palette) {
            (true, Some(p)) => p.icon_disabled,
            (true, None) => roles.icon_disabled,
            (false, Some(p)) => p.icon,
            (false, None) => roles.icon,
        });
        let face = self.face(ink, metrics.glyph, plate.box_);
        let badge = self.badge.clone().unwrap_or_else(col);
        let plate_el = el()
            .size(plate.box_, plate.box_)
            .radius(plate.radius)
            .center()
            .child(face)
            .child(badge);
        // The fill is drawn once the button is lit: an active button is lit from its first frame and shows the pressed
        // fill at once with no fade; any other lights on its first hover and then shows the hover fill under the
        // pointer and the pressed fill under a press (Button.tsx:143, 151-153).
        let plate_el = if self.active {
            plate_el.fill(pressed_fill)
        } else if lit.get() {
            hover_fill(plate_el, hover, pressed_fill)
        } else {
            plate_el
        };
        let press_area = if self.hit.is_some() {
            el().size(plate.press_width, plate.press_height)
                .child(el().absolute(plate.x, plate.y).child(plate_el))
        } else {
            plate_el
        };
        let tip = self.tooltip.clone().unwrap_or_default();
        let mut press = press_area
            .role("button")
            .label(tip.clone())
            .focusable(!self.disabled)
            .disabled(self.disabled);
        if !tip.is_empty() {
            press = press.help(tip);
        }
        if self.disabled {
            return press.opacity(opacity::DISABLED);
        }
        // The first hover lights the button for good.
        let lit_hover = lit.clone();
        let toolbar = self.toolbar;
        let mut press = press_scale(press, true, button_motion::ICON_PRESS_SCALE)
            .on_hover_change_any(move |inside, _| {
                if inside {
                    lit_hover.0.set(true);
                }
            });
        if !super::inert() {
            press = press.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                on_press(
                    s,
                    if toolbar {
                        tx.mods()
                    } else {
                        rune::Mods::default()
                    },
                )
            });
        }
        if self.toolbar {
            press = press.no_window_drag();
        }
        if let Some(menu) = on_context_menu.filter(|_| !super::inert()) {
            press = press.on_secondary_press(move |s: &mut S, at, tx| menu(s, at, tx));
        }
        press
    }

    fn face(&self, ink: rune::Color, glyph: f32, box_: f32) -> El {
        if let Some(child) = self.child.clone() {
            return child;
        }
        match self.icon {
            Some(name) => {
                let frame = self.glyph_box.unwrap_or(box_);
                el().size(frame, frame).center().child(symbol(
                    name,
                    glyph,
                    look::WeightName::Regular,
                    ink,
                ))
            }
            None => el(),
        }
    }
}

/// The three text looks (Button.tsx:54).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextLook {
    Toolbar,
    Panel,
    Link,
}

/// The scale a held press draws an icon button at (A-001).
pub const ICON_SCALE: f32 = button_motion::ICON_PRESS_SCALE;

/// `Button variant="text"` (Button.tsx:198-249).
#[derive(Clone)]
pub struct TextButton {
    pub title: String,
    pub look: Option<TextLook>,
    pub plate: Option<TextPlate>,
    pub height: Option<f32>,
    pub pad: f32,
    pub pad_y: Option<f32>,
    pub size: Option<look::TypeSize>,
    pub weight: Option<look::WeightName>,
    pub tone: Option<rune::Color>,
    pub hover_tone: Option<rune::Color>,
    pub label: Option<String>,
    pub disabled: bool,
}

/// The plate a text button draws under its title (Button.tsx:50).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextPlate {
    #[default]
    Toolbar,
    Hover,
    None,
}

/// The tone role of a text look (`ColorRole`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    TextPrimary,
    TextSecondary,
    Accent,
}

/// The parts of a text look (Button.tsx:197-201 `TEXT_LOOKS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLookParts {
    pub plate: TextPlate,
    /// `None` for a link, which has no plate and so no height.
    pub height: Option<f32>,
    pub size: look::TypeSize,
    pub weight: look::WeightName,
    pub tone: Tone,
}

pub fn text_look(look: TextLook) -> TextLookParts {
    match look {
        TextLook::Toolbar => TextLookParts {
            plate: TextPlate::Toolbar,
            height: Some(26.0),
            size: look::TypeSize::Small,
            weight: look::WeightName::Medium,
            tone: Tone::TextPrimary,
        },
        TextLook::Panel => TextLookParts {
            plate: TextPlate::Hover,
            height: Some(22.0),
            size: look::TypeSize::Small,
            weight: look::WeightName::Regular,
            tone: Tone::TextSecondary,
        },
        TextLook::Link => TextLookParts {
            plate: TextPlate::None,
            height: None,
            size: look::TypeSize::Small,
            weight: look::WeightName::Medium,
            tone: Tone::Accent,
        },
    }
}

impl TextButton {
    pub fn new(title: impl Into<String>) -> Self {
        TextButton {
            title: title.into(),
            look: None,
            plate: None,
            height: None,
            pad: space::M,
            pad_y: None,
            size: None,
            weight: None,
            tone: None,
            hover_tone: None,
            label: None,
            disabled: false,
        }
    }
    pub fn look(mut self, look: TextLook) -> Self {
        self.look = Some(look);
        self
    }
    pub fn plate(mut self, plate: TextPlate) -> Self {
        self.plate = Some(plate);
        self
    }
    pub fn tone(mut self, tone: rune::Color) -> Self {
        self.tone = Some(tone);
        self
    }
    pub fn hover_tone(mut self, tone: rune::Color) -> Self {
        self.hover_tone = Some(tone);
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Build the button (Button.tsx:207-249). `lit` is the screen's handle for this button; a plate draws its hover
    /// fill only once lit (Button.tsx:231).
    pub fn build<S: 'static>(
        self,
        theme: &Theme,
        lit: &Lit,
        on_press: impl Fn(&mut S) + 'static,
    ) -> El {
        let roles = &theme.roles;
        let base = self.look.map(text_look);
        let plate = self.plate.or(base.map(|b| b.plate)).unwrap_or_default();
        let height = self.height.or(base.and_then(|b| b.height)).unwrap_or(26.0);
        let size = self
            .size
            .or(base.map(|b| b.size))
            .unwrap_or(look::TypeSize::Small);
        let weight = self
            .weight
            .or(base.map(|b| b.weight))
            .unwrap_or(look::WeightName::Medium);
        let tone = self.tone.unwrap_or(match base.map(|b| b.tone) {
            Some(Tone::TextSecondary) => roles.text_secondary,
            Some(Tone::TextPrimary) => roles.text_primary,
            Some(Tone::Accent) | None => roles.accent,
        });
        // shortcut: `hoverTone` on a hovered button (Button.tsx:229, 245) is not drawn: Rune's hover track draws fills, not text colours, and a link's underline (Button.tsx:238) is not drawn: Rune text has no underline. Upgrade when #221's Text gains a hover colour and a decoration.
        let label = text(self.title.clone())
            .font(super::font(size, weight))
            .color(if self.disabled {
                roles.icon_disabled
            } else {
                tone
            });
        let label = match self.pad_y {
            Some(y) => label.py(y),
            None => label,
        };
        let button = if plate == TextPlate::None {
            el().child(label)
        } else {
            let plate_el = el()
                .h(height)
                .px(self.pad)
                .center_y()
                .radius(look::radius(look::RadiusName::Control));
            let plate_el = if lit.get() {
                hover_fill(plate_el, roles.toolbar_hover, roles.toolbar_pressed)
            } else {
                plate_el
            };
            plate_el.child(label)
        };
        let button = button
            .role("button")
            .label(self.label.unwrap_or(self.title.clone()));
        if self.disabled {
            return button
                .disabled(true)
                .focusable(false)
                .opacity(opacity::DISABLED);
        }
        // The first hover lights a plate for good; a link has no plate to light.
        let lit_hover = lit.clone();
        press_scale(
            button
                .focusable(true)
                .on_hover_change_any(move |inside, _| {
                    if inside {
                        lit_hover.0.set(true);
                    }
                })
                .on_press(on_press)
                .no_window_drag(),
            true,
            button_motion::CONTROL_PRESS_SCALE,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_metrics_follow_the_look_then_the_size() {
        let row = crate::ui::theme::ToolbarRowKind::Regular.row();
        assert_eq!(
            icon_metrics(Some(IconLook::Field), IconSize::L, &row, None, None, None),
            IconMetrics {
                box_: 24.0,
                glyph: 13.0,
                radius: 5.0
            }
        );
        assert_eq!(
            icon_metrics(
                Some(IconLook::Extension),
                IconSize::L,
                &row,
                None,
                None,
                None
            ),
            IconMetrics {
                box_: 28.0,
                glyph: 14.0,
                radius: 7.0
            }
        );
        assert_eq!(
            icon_metrics(None, IconSize::S, &row, None, None, None),
            IconMetrics {
                box_: 22.0,
                glyph: 10.0,
                radius: look::radius(look::RadiusName::Control)
            }
        );
        assert_eq!(
            icon_metrics(None, IconSize::Toolbar, &row, None, None, None),
            IconMetrics {
                box_: 30.0,
                glyph: 15.0,
                radius: look::radius(look::RadiusName::Toolbar)
            }
        );
    }

    #[test]
    fn explicit_metrics_win_over_the_look() {
        let row = crate::ui::theme::ToolbarRowKind::Compact.row();
        let m = icon_metrics(
            Some(IconLook::Row),
            IconSize::Toolbar,
            &row,
            Some(40.0),
            Some(9.0),
            Some(3.0),
        );
        assert_eq!((m.box_, m.glyph, m.radius), (40.0, 9.0, 3.0));
    }

    #[test]
    fn a_hit_places_the_plate_and_sizes_the_press_area() {
        let m = IconMetrics {
            box_: 30.0,
            glyph: 15.0,
            radius: 7.0,
        };
        let hit = ButtonHit {
            width: 44.0,
            height: 30.0,
            plate_x: 7.0,
            plate_y: 0.0,
            box_: None,
            radius: None,
        };
        assert_eq!(
            plate(Some(hit), m, false, None),
            Plate {
                box_: 30.0,
                radius: 7.0,
                x: 7.0,
                y: 0.0,
                press_width: 44.0,
                press_height: 30.0
            }
        );
    }

    #[test]
    fn without_a_hit_the_plate_is_the_press_area_at_the_origin() {
        let m = IconMetrics {
            box_: 24.0,
            glyph: 11.0,
            radius: 4.0,
        };
        assert_eq!(
            plate(None, m, false, None),
            Plate {
                box_: 24.0,
                radius: 4.0,
                x: 0.0,
                y: 0.0,
                press_width: 24.0,
                press_height: 24.0
            }
        );
    }

    #[test]
    fn a_capsule_plate_takes_half_its_box_as_radius() {
        let m = IconMetrics {
            box_: 24.0,
            glyph: 11.0,
            radius: 4.0,
        };
        assert_eq!(plate(None, m, true, None).radius, 12.0);
    }

    #[test]
    fn text_looks_pick_plate_height_weight_and_tone() {
        let toolbar = text_look(TextLook::Toolbar);
        assert_eq!(
            (toolbar.plate, toolbar.height, toolbar.weight, toolbar.tone),
            (
                TextPlate::Toolbar,
                Some(26.0),
                look::WeightName::Medium,
                Tone::TextPrimary
            )
        );
        let panel = text_look(TextLook::Panel);
        assert_eq!(
            (panel.plate, panel.height, panel.weight, panel.tone),
            (
                TextPlate::Hover,
                Some(22.0),
                look::WeightName::Regular,
                Tone::TextSecondary
            )
        );
        let link = text_look(TextLook::Link);
        assert_eq!(
            (link.plate, link.height, link.weight, link.tone),
            (
                TextPlate::None,
                None,
                look::WeightName::Medium,
                Tone::Accent
            )
        );
    }
}
