// Ported from ardia apps/browser/src/components/ui/Switch.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Toggle` (Switch.tsx): the form switch, the native-form switch and the panel toggle.
//!
//! Changes from Ardia:
//! - Ardia's `Animated.Value` is a `rune::Live` track the screen keeps in a [`Knob`], so the slide runs on its own
//!   whatever caused the frame: a press, a poll, a screen that sets its value later.
//! - Ardia slides a change that comes within 2 s of a press and jumps to a later one. A view has no clock, so a
//!   press stays pending until the screen's value next changes, and that change slides.

use std::cell::Cell;
use std::rc::Rc;

use rune::{Color, El, Live, el, live::Binding};

use crate::ui::motion::{curve, duration};
use crate::ui::theme::Theme;
use crate::ui::theme::tokens::{capsule, ink, opacity};
use crate::ui::theme::use_native_form;

use super::button_kinds::HAIRLINE_X2;

/// `StyleSheet.hairlineWidth`: the knob's border.
const HAIRLINE: f32 = HAIRLINE_X2 / 2.0;
/// `SWITCH_HIT_SLOP` (Switch.tsx:82).
const HIT_SLOP: f32 = 6.0;

/// The track and the knob of one switch (Switch.tsx:8-18).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchLook {
    pub width: f32,
    pub height: f32,
    pub knob: f32,
    pub inset: f32,
    pub off: Color,
    pub on: Color,
    /// The knob's border; the panel toggle's knob has none.
    pub knob_border: Option<Color>,
}

impl SwitchLook {
    /// How far the knob travels from its off place to its on place (Switch.tsx:56).
    pub fn travel(&self) -> f32 {
        self.width - self.knob - self.inset * 2.0
    }
}

/// Which switch a screen asks for (`Toggle`'s `look`, Switch.tsx:88).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitchKind {
    /// 32 x 18 with a bordered knob; a change the screen makes on its own lands at once.
    #[default]
    Form,
    /// 30 x 17 on the accent; a change the screen makes on its own slides.
    Panel,
}

impl SwitchKind {
    pub fn resolve(self, roles: &crate::ui::theme::ColorRoles) -> SwitchLook {
        match self {
            SwitchKind::Panel => SwitchLook {
                width: 30.0,
                height: 17.0,
                knob: 14.0,
                inset: 1.5,
                off: roles.toggle_off,
                on: roles.accent,
                knob_border: None,
            },
            SwitchKind::Form => {
                let (width, height, knob, inset) = if use_native_form() {
                    (26.0, 15.0, 13.0, 1.0)
                } else {
                    (32.0, 18.0, 15.0, 1.5)
                };
                SwitchLook {
                    width,
                    height,
                    knob,
                    inset,
                    off: roles.switch_off,
                    on: roles.form_accent,
                    knob_border: Some(roles.knob_border),
                }
            }
        }
    }
}

/// What `value` asks of the knob on a frame (Switch.tsx:41-55).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    /// It is already where the value says.
    Still,
    /// It slides there.
    Slide,
    /// It lands there at once.
    Jump,
}

/// The first frame places the knob. Then a press waiting for the screen slides when the value settles it, any other
/// change slides when the screen animates external changes and lands at once otherwise.
fn plan(first: bool, asked: Option<bool>, at: f32, value: bool, animate_external: bool) -> Move {
    if at == f32::from(value) {
        return Move::Still;
    }
    if first {
        return Move::Jump;
    }
    if asked.is_some() || animate_external {
        Move::Slide
    } else {
        Move::Jump
    }
}

/// Where one switch's knob is headed, and the press waiting for the screen's value (Switch.tsx:38-41). A screen
/// keeps one for each of its switches; a clone shares it.
#[derive(Clone)]
pub struct Knob(Rc<KnobMemory>);

struct KnobMemory {
    /// How far the track's on fill shows: 0 off, 1 on.
    fill: Live<f32>,
    /// The knob's shift from its off place: along the track, then across it.
    slide: Live<[f32; 2]>,
    travel: Cell<f32>,
    /// The value the last press asked for, until the screen's value settles it.
    asked: Cell<Option<bool>>,
    placed: Cell<bool>,
}

impl Default for Knob {
    fn default() -> Self {
        Self::new()
    }
}

impl Knob {
    pub fn new() -> Knob {
        Knob(Rc::new(KnobMemory {
            fill: Live::new(0.0),
            slide: Live::new([0.0, 0.0]),
            travel: Cell::new(0.0),
            asked: Cell::new(None),
            placed: Cell::new(false),
        }))
    }

    /// The track's on fill, sliding on `curve.enter` over `duration.base`.
    pub fn fill(&self) -> Binding<f32> {
        self.0.fill.smooth_with(curve::ENTER.tween(duration::BASE))
    }

    /// The knob's shift, on the same slide.
    pub fn slide(&self) -> Binding<[f32; 2]> {
        self.0.slide.smooth_with(curve::ENTER.tween(duration::BASE))
    }

    /// Where the knob is headed: 0 off, 1 on.
    pub fn at(&self) -> f32 {
        self.0.fill.get()
    }

    /// Follow the screen's `value` for this frame; `travel` is how far the knob moves (Switch.tsx:53).
    pub fn step(&self, value: bool, animate_external: bool, travel: f32) {
        let memory = &self.0;
        memory.travel.set(travel);
        let asked = memory.asked.get();
        let first = !memory.placed.replace(true);
        let target = f32::from(value);
        match plan(first, asked, self.at(), value, animate_external) {
            Move::Still => {
                if asked == Some(value) {
                    memory.asked.set(None);
                }
            }
            Move::Slide => {
                memory.asked.set(None);
                self.move_to(target, false);
            }
            Move::Jump => {
                memory.asked.set(None);
                self.move_to(target, true);
            }
        }
    }

    /// A press (Switch.tsx:68-74): the knob slides to the other place at once, unless the screen sets its value
    /// after the handler returns (`asks_first`), when it waits. Returns the value the screen is asked for.
    pub fn pressed(&self, asks_first: bool) -> bool {
        let next = self.at() < 0.5;
        self.0.asked.set(Some(next));
        if !asks_first {
            self.move_to(f32::from(next), false);
        }
        next
    }

    fn move_to(&self, place: f32, jump: bool) {
        let shift = [self.0.travel.get() * place, 0.0];
        if jump {
            self.0.fill.snap(place);
            self.0.slide.snap(shift);
        } else {
            self.0.fill.set(place);
            self.0.slide.set(shift);
        }
    }
}

/// `Toggle` (Switch.tsx:86-130).
#[derive(Clone)]
pub struct Switch {
    pub value: bool,
    pub kind: SwitchKind,
    pub disabled: bool,
    pub label: Option<String>,
    /// The screen sets the value after its handler returns, so the knob waits for it (Switch.tsx:34 `asksFirst`).
    pub asks_first: bool,
}

impl Switch {
    pub fn new(value: bool) -> Self {
        Switch {
            value,
            kind: SwitchKind::Form,
            disabled: false,
            label: None,
            asks_first: false,
        }
    }
    pub fn kind(mut self, kind: SwitchKind) -> Self {
        self.kind = kind;
        self
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn asks_first(mut self) -> Self {
        self.asks_first = true;
        self
    }

    /// Build the switch. `knob` is the screen's handle for it; `on_change` gets the value the press asks for.
    pub fn build<S: 'static>(
        self,
        theme: &Theme,
        knob: &Knob,
        on_change: impl Fn(&mut S, bool) + 'static,
    ) -> El {
        let look = self.kind.resolve(&theme.roles);
        // The form switch lands a change the screen makes on its own; the panel toggle slides it (Switch.tsx:53, 127).
        knob.step(self.value, self.kind == SwitchKind::Panel, look.travel());
        let radius = capsule(look.height);
        let fill = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(look.on)
            .live_opacity(knob.fill());
        let mut knob_el = el()
            .size(look.knob, look.knob)
            .radius(capsule(look.knob))
            .fill(ink::WHITE)
            .absolute(look.inset, look.inset);
        if let Some(border) = look.knob_border {
            knob_el = knob_el.border(HAIRLINE, border);
        }
        let track = el()
            .size(look.width, look.height)
            .radius(radius)
            .clip_corners([radius; 4])
            .fill(look.off)
            .child(fill)
            .child(knob_el.live_offset(knob.slide()));
        let mut press = el()
            .padding(HIT_SLOP)
            .role("switch")
            .checked(self.value)
            .focusable(!self.disabled)
            .disabled(self.disabled)
            .child(track);
        if let Some(label) = self.label.clone() {
            press = press.label(label);
        }
        if !self.disabled && !super::inert() {
            let knob = knob.clone();
            let asks_first = self.asks_first;
            press = press.on_press(move |s: &mut S| on_change(s, knob.pressed(asks_first)));
        }
        if self.disabled {
            press = press.opacity(opacity::DISABLED);
        }
        press
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_frame_places_the_knob_where_the_value_is() {
        assert_eq!(plan(true, None, 0.0, false, true), Move::Still);
        assert_eq!(plan(true, None, 0.0, true, true), Move::Jump);
    }

    #[test]
    fn a_form_switch_lands_an_external_change_and_a_panel_toggle_slides_it() {
        assert_eq!(plan(false, None, 0.0, true, false), Move::Jump);
        assert_eq!(plan(false, None, 0.0, true, true), Move::Slide);
        assert_eq!(plan(false, None, 1.0, true, true), Move::Still);
    }

    #[test]
    fn a_press_slides_the_knob_and_the_screen_agreeing_settles_it() {
        let knob = Knob::new();
        knob.step(false, false, 15.0);
        assert!(knob.pressed(false));
        assert_eq!((knob.at(), knob.0.slide.get()), (1.0, [15.0, 0.0]));
        knob.step(true, false, 15.0);
        assert_eq!((knob.at(), knob.0.asked.get()), (1.0, None));
    }

    #[test]
    fn a_refused_press_slides_the_knob_back() {
        let knob = Knob::new();
        knob.step(false, false, 15.0);
        assert!(knob.pressed(false));
        knob.step(false, false, 15.0);
        assert_eq!((knob.at(), knob.0.slide.get()), (0.0, [0.0, 0.0]));
    }

    #[test]
    fn an_asks_first_press_waits_for_the_screen_and_slides_when_it_agrees() {
        let knob = Knob::new();
        knob.step(false, false, 15.0);
        assert!(knob.pressed(true));
        assert_eq!(knob.at(), 0.0);
        knob.step(true, false, 15.0);
        assert_eq!(knob.at(), 1.0);
    }

    #[test]
    fn an_asks_first_press_the_screen_refuses_leaves_the_knob_alone() {
        let knob = Knob::new();
        knob.step(false, false, 15.0);
        assert!(knob.pressed(true));
        knob.step(false, false, 15.0);
        assert_eq!(knob.at(), 0.0);
    }

    #[test]
    fn a_press_mid_flight_turns_the_knob_back() {
        let knob = Knob::new();
        assert!(knob.pressed(false));
        assert!(!knob.pressed(false));
        assert_eq!(knob.at(), 0.0);
    }

    #[test]
    fn the_knob_travels_its_track() {
        let roles = &crate::ui::theme::DARK_ROLES;
        assert_eq!(SwitchKind::Form.resolve(roles).travel(), 32.0 - 15.0 - 3.0);
        assert_eq!(SwitchKind::Panel.resolve(roles).travel(), 30.0 - 14.0 - 3.0);
    }
}
