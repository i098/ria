// Ported from ardia apps/browser/src/components/ui/motion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Press feedback (`motion.ts:79-99`, `:151-214`) and `Squish.tsx`: a pressed control dips,
//! and on release springs back, after the shortest dip a press shows.
//!
//! Changes from Ardia:
//! - The state is a [`PressScale`] a view keeps in an `Rc<RefCell<..>>` ([`Press`]); [`press_scale`]
//!   attaches it to an element with `El::on_drag_any`, which Rune calls at pointer down and at
//!   release (also a release outside the element). Rune runs the springs: the state only names
//!   a target scale and the [`Anim`] to reach it.
//! - Ardia's release timer is a `setTimeout`. Here the release is an animation with a delay
//!   (`Anim::delay`): Rune keeps the dip running through the delay and starts the spring back
//!   from where the dip is. The press-motion setting is read when the press ends, not when the
//!   delay is over; Ardia reads it again at the end of the delay.
//! - Every press spring starts from rest (`Velocity::Zero`), as an Animated spring restarts.
//!   [INFERENCE] Rune skips an animation whose final target did not change unless a velocity
//!   is given, so without it a second quick press would not restart.

use std::cell::RefCell;
use std::rc::Rc;

use rune::{Anim, AnimExt, El, Phase, Velocity};

use super::motion::springs;
use super::source::{PressMotion, bounce_on, press_motion};

/// `buttonMotion` (`motion.ts:79-82`): the still-mode dip of a glyph and of a control.
pub mod button_motion {
    pub const ICON_PRESS_SCALE: f32 = 0.96;
    pub const CONTROL_PRESS_SCALE: f32 = 0.985;
}

/// `bouncePressMotion` (`motion.ts:84-91`).
pub mod bounce_press_motion {
    pub const ICON_PRESS_SCALE: f32 = 0.9;
    pub const CONTROL_PRESS_SCALE: f32 = 0.97;
    pub const ROW_PRESS_SCALE: f32 = 0.975;
    pub const TILE_PRESS_SCALE: f32 = 0.94;
    /// The shortest a dip lasts, in milliseconds.
    pub const SHORTEST_MS: f32 = 90.0;
}

/// `pressReleaseDelay` (`motion.ts:93`): how long a release waits so the dip shows.
pub fn press_release_delay(held_ms: f32) -> f32 {
    (bounce_press_motion::SHORTEST_MS - held_ms).max(0.0)
}

/// `bounceDip` (`motion.ts:95-99`): how far a bounce press dips.
pub fn bounce_dip(pressed_scale: f32) -> f32 {
    if pressed_scale == button_motion::ICON_PRESS_SCALE {
        bounce_press_motion::ICON_PRESS_SCALE
    } else if pressed_scale == button_motion::CONTROL_PRESS_SCALE {
        bounce_press_motion::CONTROL_PRESS_SCALE
    } else {
        pressed_scale
    }
}

/// The state of one pressable element: a press in progress, and what its scale is heading for.
#[derive(Debug)]
pub struct PressScale {
    enabled: bool,
    pressed_scale: f32,
    /// The clock (seconds, `Tx::clock`) at the press that is held now.
    pressed_at: f64,
    target: f32,
    anim: Anim,
}

/// A press state shared between a view and its handlers.
pub type Press = Rc<RefCell<PressScale>>;

impl PressScale {
    /// `usePressScaleMotion(enabled, pressedScale)` (`motion.ts:151`).
    pub fn new(enabled: bool, pressed_scale: f32) -> Press {
        Rc::new(RefCell::new(PressScale {
            enabled,
            pressed_scale,
            pressed_at: 0.0,
            target: 1.0,
            anim: Anim::INSTANT,
        }))
    }

    /// The scale to draw now: what the press is heading for.
    pub fn scale(&self) -> f32 {
        self.target
    }

    /// How Rune reaches [`PressScale::scale`].
    pub fn anim(&self) -> Anim {
        self.anim
    }

    /// `enabled` and `pressedScale` change with the view. Turning it off puts the scale back at
    /// once (`motion.ts:165-170`).
    pub fn configure(&mut self, enabled: bool, pressed_scale: f32) {
        self.pressed_scale = pressed_scale;
        if self.enabled && !enabled {
            self.target = 1.0;
            self.anim = Anim::INSTANT;
        }
        self.enabled = enabled;
    }

    /// `onPressIn` (`motion.ts:197-203`): cancel a release that waits, and dip.
    pub fn press_in(&mut self, now: f64) {
        if !self.enabled {
            return;
        }
        self.pressed_at = now;
        self.settle(true, 0.0);
    }

    /// `onPressOut` (`motion.ts:204-212`): spring back, once the dip has shown for the
    /// shortest time.
    pub fn press_out(&mut self, now: f64) {
        if !self.enabled {
            return;
        }
        let held_ms = ((now - self.pressed_at) * 1000.0) as f32;
        let wait = if bounce_on() {
            press_release_delay(held_ms)
        } else {
            0.0
        };
        self.settle(false, wait);
    }

    /// `settle` and `still` (`motion.ts:174-195`).
    fn settle(&mut self, pressed: bool, wait_ms: f32) {
        let (target, spec) = if bounce_on() {
            (
                if pressed {
                    bounce_dip(self.pressed_scale)
                } else {
                    1.0
                },
                if pressed {
                    springs::PRESS
                } else {
                    springs::RELEASE
                },
            )
        } else {
            (
                if pressed { self.pressed_scale } else { 1.0 },
                springs::SNAPPY,
            )
        };
        self.target = target;
        self.anim = spec.anim().velocity(Velocity::Zero).delay(wait_ms / 1000.0);
    }
}

/// Make `el` dip while it is pressed and spring back when the press ends.
pub fn press_scale(el: El, press: &Press) -> El {
    let handle = Rc::clone(press);
    let (scale, anim) = {
        let p = press.borrow();
        (p.scale(), p.anim())
    };
    el.scale(scale)
        .scale_motion(anim)
        .on_drag_any(move |drag, tx| {
            let mut p = handle.borrow_mut();
            match drag.phase {
                Phase::Down => p.press_in(tx.clock()),
                Phase::Up => p.press_out(tx.clock()),
                Phase::Move => return,
            }
            tx.animated();
        })
}

/// What `Squish` squishes (`Squish.tsx:6`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquishKind {
    Row,
    Tile,
}

impl SquishKind {
    /// `SQUISH_SCALE` (`Squish.tsx:8`).
    pub fn pressed_scale(self) -> f32 {
        match self {
            SquishKind::Row => bounce_press_motion::ROW_PRESS_SCALE,
            SquishKind::Tile => bounce_press_motion::TILE_PRESS_SCALE,
        }
    }
}

/// `useSquish` and `Squish` (`Squish.tsx:10-17`): rows and tiles squish only in bounce mode;
/// in still mode `el` comes back untouched, with no wrapper.
pub fn squish(el: El, kind: Option<SquishKind>, press: &Press) -> El {
    let on = press_motion() == PressMotion::Bounce && kind.is_some();
    press
        .borrow_mut()
        .configure(on, kind.map_or(1.0, SquishKind::pressed_scale));
    if on { press_scale(el, press) } else { el }
}

#[cfg(test)]
mod tests {
    use super::super::source::{set_press_motion, set_reduce_motion};
    use super::*;

    #[test]
    fn a_release_waits_out_the_shortest_dip() {
        assert_eq!(press_release_delay(30.0), 60.0);
        assert_eq!(press_release_delay(200.0), 0.0);
    }

    #[test]
    fn only_a_glyph_and_a_control_dip_further_in_bounce_mode() {
        assert_eq!(bounce_dip(button_motion::ICON_PRESS_SCALE), 0.9);
        assert_eq!(bounce_dip(button_motion::CONTROL_PRESS_SCALE), 0.97);
        assert_eq!(bounce_dip(0.94), 0.94);
    }

    fn bounce() {
        set_reduce_motion(Some(false));
        set_press_motion(PressMotion::Bounce);
    }

    #[test]
    fn a_bounce_press_released_early_keeps_dipping_then_springs_back() {
        bounce();
        let press = PressScale::new(true, button_motion::ICON_PRESS_SCALE);
        press.borrow_mut().press_in(10.0);
        let dip = press.borrow().anim();
        assert_eq!(press.borrow().scale(), 0.9);
        assert_eq!(dip.delay, 0.0);
        press.borrow_mut().press_out(10.03);
        let release = press.borrow().anim();
        assert_eq!(press.borrow().scale(), 1.0);
        assert!(
            (release.delay - 0.06).abs() < 1e-4,
            "the release waits {}",
            release.delay
        );
        assert_eq!(release.curve, springs::RELEASE.rune().into());
    }

    #[test]
    fn a_long_press_springs_back_at_once_and_a_still_press_never_bounces() {
        bounce();
        let press = PressScale::new(true, button_motion::ICON_PRESS_SCALE);
        press.borrow_mut().press_in(10.0);
        press.borrow_mut().press_out(10.2);
        assert_eq!(press.borrow().anim().delay, 0.0);
        set_press_motion(PressMotion::Still);
        press.borrow_mut().press_in(11.0);
        assert_eq!(
            press.borrow().scale(),
            0.96,
            "still mode dips to the pressed scale"
        );
        press.borrow_mut().press_out(11.01);
        let release = press.borrow().anim();
        assert_eq!(
            (release.delay, release.curve),
            (0.0, springs::SNAPPY.rune().into())
        );
    }

    #[test]
    fn a_disabled_press_does_nothing_and_disabling_puts_the_scale_back() {
        bounce();
        let press = PressScale::new(false, 0.9);
        press.borrow_mut().press_in(1.0);
        assert_eq!(press.borrow().scale(), 1.0);
        press.borrow_mut().configure(true, 0.9);
        press.borrow_mut().press_in(1.0);
        assert_eq!(press.borrow().scale(), 0.9);
        press.borrow_mut().configure(false, 0.9);
        assert_eq!(
            (press.borrow().scale(), press.borrow().anim()),
            (1.0, Anim::INSTANT)
        );
    }
}

/// The real Rune runtime, headless: a press dips the element and the release springs it back.
#[cfg(test)]
mod headless {
    use rune::{Cx, Env, Runtime};

    use super::super::source::{set_press_motion, set_reduce_motion};
    use super::*;

    thread_local! {
        static PRESS: Press = PressScale::new(true, button_motion::ICON_PRESS_SCALE);
    }

    fn view(_: &(), _: &mut Cx<()>) -> El {
        PRESS.with(|p| press_scale(rune::el().key("btn").w(100.0).h(40.0), p))
    }

    fn scale(rt: &Runtime<()>) -> f32 {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("btn"))
            .expect("the button is built")
            .scale
    }

    fn run(rt: &mut Runtime<()>, seconds: f64) {
        for _ in 0..(seconds * 60.0) as usize {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn a_bounce_press_dips_holds_the_shortest_dip_then_springs_back() {
        set_reduce_motion(Some(false));
        set_press_motion(PressMotion::Bounce);
        let mut rt = Runtime::new((), view, (200.0, 100.0), Env::new(true, 1.0));
        run(&mut rt, 0.1);
        assert_eq!(scale(&rt), 1.0);
        rt.pointer_down(20.0, 20.0);
        run(&mut rt, 0.25);
        assert!(
            (scale(&rt) - 0.9).abs() < 0.01,
            "the dip lands near 0.9, got {}",
            scale(&rt)
        );
        rt.pointer_up(20.0, 20.0);
        run(&mut rt, 0.03);
        assert!(
            scale(&rt) < 0.95,
            "a release a moment after the dip keeps dipping, got {}",
            scale(&rt)
        );
        run(&mut rt, 1.5);
        assert!(
            (scale(&rt) - 1.0).abs() < 0.002,
            "the release rests at 1, got {}",
            scale(&rt)
        );
    }
}
