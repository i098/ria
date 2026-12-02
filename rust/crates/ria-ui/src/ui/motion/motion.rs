// Ported from ardia apps/browser/src/components/ui/motion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Ardia's shared motion values: curves, durations, springs, looped timings and gates
//! (`motion.ts:6-16`, `:37-77`, `:126-149`).
//!
//! Changes from Ardia:
//! - Curves are an [`Ease`] that evaluates the React Native formula exactly and hands Rune a
//!   [`rune::Easing`]: a bezier curve stays a cubic bezier; the others become a 64-step
//!   piecewise-linear table, because Rune's tweens take only CSS timing functions.
//! - `useGated` and `gatedNode` combine plain numbers; Rune samples the source value, so no
//!   animated node graph is needed. `currentValue`, `releaseNativeValue`, `keepAttached` and
//!   `animating` reach into React Native's animated nodes and have no Rune counterpart.
//! - `nativeLoop` returns a [`NativeLoop`] that the caller samples at clock time; Rune's own
//!   loops drive only opacity, rotation and slides (`rune_motion::LoopKind`).

use std::sync::LazyLock;

use rune::{Anim, Curve, Easing, Spring};

use super::source::{self, PressMotion};

/// A timing curve of Ardia's `curve` table (`motion.ts:6-16`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    Linear,
    /// `Easing.out(Easing.cubic)`: `1 - (1 - t)^3`.
    OutCubic,
    /// `Easing.in(Easing.quad)`: `t^2`.
    InQuad,
    /// `Easing.inOut(Easing.quad)`.
    InOutQuad,
    /// `Easing.inOut(Easing.sin)`.
    InOutSine,
    /// `Easing.out(Easing.exp)`: `1 - 2^(-10 t)`.
    OutExpo,
    /// `Easing.bezier(x1, y1, x2, y2)`.
    Bezier(f32, f32, f32, f32),
}

/// Ardia's named curves (`motion.ts:6-16`).
pub mod curve {
    use super::Ease;

    pub const LINEAR: Ease = Ease::Linear;
    pub const ENTER: Ease = Ease::OutCubic;
    pub const EXIT: Ease = Ease::InQuad;
    pub const MOVE: Ease = Ease::InOutQuad;
    pub const PULSE: Ease = Ease::InOutSine;
    pub const OUT_EXPO: Ease = Ease::OutExpo;
    pub const FADE: Ease = Ease::Bezier(0.25, 0.46, 0.45, 0.94);
    pub const CSS_EASE: Ease = Ease::Bezier(0.25, 0.1, 0.25, 1.0);
    pub const CSS_EASE_OUT: Ease = Ease::Bezier(0.0, 0.0, 0.58, 1.0);
}

const TABLE_STEPS: usize = 64;

type Table = [[f32; 2]; TABLE_STEPS + 1];

fn table(ease: Ease) -> Table {
    std::array::from_fn(|i| {
        let x = i as f32 / TABLE_STEPS as f32;
        [x, ease.eval(x)]
    })
}

static OUT_CUBIC: LazyLock<Table> = LazyLock::new(|| table(Ease::OutCubic));
static IN_QUAD: LazyLock<Table> = LazyLock::new(|| table(Ease::InQuad));
static IN_OUT_QUAD: LazyLock<Table> = LazyLock::new(|| table(Ease::InOutQuad));
static IN_OUT_SINE: LazyLock<Table> = LazyLock::new(|| table(Ease::InOutSine));
static OUT_EXPO: LazyLock<Table> = LazyLock::new(|| table(Ease::OutExpo));

impl Ease {
    /// Eased progress at `t`, by the React Native formula.
    pub fn eval(self, t: f32) -> f32 {
        let in_out = |f: fn(f32) -> f32| {
            if t < 0.5 {
                f(t * 2.0) / 2.0
            } else {
                1.0 - f((1.0 - t) * 2.0) / 2.0
            }
        };
        match self {
            Ease::Linear => t,
            Ease::OutCubic => 1.0 - (1.0 - t).powi(3),
            Ease::InQuad => t * t,
            Ease::InOutQuad => in_out(|x| x * x),
            Ease::InOutSine => in_out(|x| 1.0 - (x * std::f32::consts::FRAC_PI_2).cos()),
            Ease::OutExpo => 1.0 - 2f32.powf(-10.0 * t),
            Ease::Bezier(x1, y1, x2, y2) => Easing::cubic(x1, y1, x2, y2).eval(t),
        }
    }

    /// The Rune timing function for this curve.
    pub fn easing(self) -> Easing {
        match self {
            Ease::Linear => Easing::Linear,
            Ease::Bezier(x1, y1, x2, y2) => Easing::cubic(x1, y1, x2, y2),
            Ease::OutCubic => Easing::Piecewise(&*OUT_CUBIC),
            Ease::InQuad => Easing::Piecewise(&*IN_QUAD),
            Ease::InOutQuad => Easing::Piecewise(&*IN_OUT_QUAD),
            Ease::InOutSine => Easing::Piecewise(&*IN_OUT_SINE),
            Ease::OutExpo => Easing::Piecewise(&*OUT_EXPO),
        }
    }

    /// A Rune tween of `ms` milliseconds on this curve.
    pub fn tween(self, ms: f32) -> Curve {
        Curve::tween(ms / 1000.0, self.easing())
    }
}

/// Ardia's durations in milliseconds (`motion.ts:47-52`).
pub mod duration {
    pub const FAST: f32 = 100.0;
    pub const BASE: f32 = 150.0;
    pub const SLOW: f32 = 250.0;
    pub const LONG: f32 = 400.0;
}

/// Loop periods in milliseconds (`motion.ts:54`).
pub mod period {
    pub const SPINNER: f32 = 900.0;
    pub const PULSE: f32 = 1100.0;
}

/// `gateLevel` (`motion.ts:37`).
pub fn gate_level(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

/// `gatedNode` (`motion.ts:39`): `rest` while the gate is closed, `value` while it is open.
pub fn gated_node(gate: f32, value: f32, rest: f32) -> f32 {
    rest + gate * (value - rest)
}

/// `useGated` (`motion.ts:41-45`).
pub fn use_gated(on: bool, value: f32, rest: f32) -> f32 {
    gated_node(gate_level(on), value, rest)
}

/// One leg of a looped timing (`motion.ts:56`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopLeg {
    pub to: f32,
    pub ms: f32,
    pub easing: Ease,
}

/// `legsEasing` (`motion.ts:58-71`): the total duration in ms, and the value at progress `t` of
/// one pass through `legs`.
pub fn legs_easing(legs: &[LoopLeg]) -> (f32, impl Fn(f32) -> f32 + '_) {
    let total = legs.iter().map(|leg| leg.ms).sum::<f32>();
    let easing = move |t: f32| {
        let mut at = t * total;
        let mut from = 0.0;
        for (i, leg) in legs.iter().enumerate() {
            if at < leg.ms || i == legs.len() - 1 {
                let progress = if leg.ms > 0.0 {
                    (at / leg.ms).min(1.0)
                } else {
                    1.0
                };
                return from + (leg.to - from) * leg.easing.eval(progress);
            }
            at -= leg.ms;
            from = leg.to;
        }
        from
    };
    (total, easing)
}

/// A looped timing made of legs (`nativeLoop`, `motion.ts:73-77`), sampled at clock time.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeLoop {
    legs: Vec<LoopLeg>,
    /// Passes to play; `-1` loops for ever.
    iterations: i32,
}

/// `nativeLoop` (`motion.ts:73-77`): starts at 0 and repeats `legs` `iterations` times.
pub fn native_loop(legs: &[LoopLeg], iterations: i32) -> NativeLoop {
    NativeLoop {
        legs: legs.to_vec(),
        iterations,
    }
}

impl NativeLoop {
    /// The value `elapsed_ms` after the loop started; it holds the last pass's end once done.
    pub fn value_at(&self, elapsed_ms: f32) -> f32 {
        let (total, easing) = legs_easing(&self.legs);
        if total <= 0.0 {
            return easing(1.0);
        }
        let passes = elapsed_ms.max(0.0) / total;
        if self.iterations >= 0 && passes >= self.iterations as f32 {
            return if self.iterations == 0 {
                0.0
            } else {
                easing(1.0)
            };
        }
        easing(passes.fract())
    }
}

/// A spring by SwiftUI's response and damping fraction (`motion.ts:126`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    pub response: f32,
    pub damping: f32,
}

/// React Native spring physics (`motion.ts:128-131`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringPhysics {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

/// `spring` (`motion.ts:128-131`).
pub fn spring(SpringSpec { response, damping }: SpringSpec) -> SpringPhysics {
    let omega = std::f32::consts::TAU / response;
    SpringPhysics {
        stiffness: omega * omega,
        damping: 2.0 * damping * omega,
        mass: 1.0,
    }
}

impl SpringSpec {
    /// The same spring for Rune's runtime.
    pub fn rune(self) -> Spring {
        Spring::from_response(self.response, self.damping)
    }

    pub fn anim(self) -> Anim {
        self.rune().into()
    }
}

/// Ardia's named springs (`springSpec` and `springs`, `motion.ts:133-147`).
pub mod springs {
    use super::SpringSpec;

    pub const SNAPPY: SpringSpec = SpringSpec {
        response: 0.2,
        damping: 0.9,
    };
    pub const SMOOTH: SpringSpec = SpringSpec {
        response: 0.4,
        damping: 0.85,
    };
    pub const BOUNCY: SpringSpec = SpringSpec {
        response: 0.3,
        damping: 0.6,
    };
    pub const PRESS: SpringSpec = SpringSpec {
        response: 0.12,
        damping: 1.0,
    };
    pub const RELEASE: SpringSpec = SpringSpec {
        response: 0.28,
        damping: 0.55,
    };
}

/// `liftSpring` (`motion.ts:149`; ANIMATIONS.md A-028).
pub fn lift_spring() -> SpringSpec {
    if source::press_motion() == PressMotion::Bounce && source::reduce_motion() == Some(false) {
        springs::BOUNCY
    } else {
        springs::SNAPPY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn curves_match_the_react_native_formulas() {
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            assert!(near(curve::ENTER.eval(t), 1.0 - (1.0 - t).powi(3), 1e-6));
            assert!(near(curve::EXIT.eval(t), t * t, 1e-6));
            let quad = if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - 2.0 * (1.0 - t) * (1.0 - t)
            };
            assert!(near(curve::MOVE.eval(t), quad, 1e-6));
            assert!(near(
                curve::PULSE.eval(t),
                (1.0 - (std::f32::consts::PI * t).cos()) / 2.0,
                1e-6
            ));
            assert!(near(
                curve::OUT_EXPO.eval(t),
                1.0 - 2f32.powf(-10.0 * t),
                1e-6
            ));
        }
        assert_eq!(curve::FADE.easing(), Easing::cubic(0.25, 0.46, 0.45, 0.94));
        assert_eq!(curve::CSS_EASE.easing(), Easing::EASE);
        assert_eq!(curve::CSS_EASE_OUT.easing(), Easing::EASE_OUT);
    }

    #[test]
    fn the_rune_table_of_a_curve_follows_the_curve() {
        for ease in [
            curve::ENTER,
            curve::EXIT,
            curve::MOVE,
            curve::PULSE,
            curve::OUT_EXPO,
        ] {
            let easing = ease.easing();
            for i in 0..=100 {
                let t = i as f32 / 100.0;
                assert!(near(easing.eval(t), ease.eval(t), 2e-3), "{ease:?} at {t}");
            }
        }
    }

    // gated.test.mjs
    const SOURCE_VALUES: [f32; 10] = [
        0.0,
        1.0,
        0.5,
        0.0001,
        0.9999,
        -12.0,
        240.0,
        -240.0,
        1e-9,
        1.0 - 1e-9,
    ];

    #[test]
    fn a_closed_gate_gives_exactly_the_rest_value_whatever_the_source_takes() {
        for rest in [0.0, 1.0] {
            for value in SOURCE_VALUES {
                let got = gated_node(gate_level(false), value, rest);
                assert_eq!(
                    got.to_bits(),
                    f32::to_bits(rest),
                    "rest {rest}, source {value}: got {got}"
                );
            }
        }
    }

    #[test]
    fn an_open_gate_passes_the_source_through() {
        for rest in [0.0, 1.0] {
            for value in SOURCE_VALUES {
                assert!(
                    near(use_gated(true, value, rest), value, 1e-4),
                    "rest {rest}, source {value}"
                );
            }
        }
    }

    #[test]
    fn closing_the_gate_pins_the_value_to_rest_while_the_source_keeps_moving() {
        assert_eq!(use_gated(true, 0.7, 1.0), 0.7);
        for value in [0.6, 0.4, 0.2, 0.05] {
            assert_eq!(use_gated(false, value, 1.0), 1.0);
            assert_eq!(use_gated(false, value, 0.0), 0.0);
        }
        assert_eq!(use_gated(true, 0.25, 1.0), 0.25);
        assert_eq!(use_gated(true, 0.25, 0.0), 0.25);
    }

    #[test]
    fn legs_run_one_after_another_and_the_loop_repeats() {
        let legs = [
            LoopLeg {
                to: 1.0,
                ms: 100.0,
                easing: curve::LINEAR,
            },
            LoopLeg {
                to: 1.0,
                ms: 50.0,
                easing: curve::LINEAR,
            },
            LoopLeg {
                to: 0.0,
                ms: 50.0,
                easing: curve::LINEAR,
            },
        ];
        let (total, easing) = legs_easing(&legs);
        assert_eq!(total, 200.0);
        assert!(near(easing(0.25), 0.5, 1e-6));
        assert!(near(easing(0.6), 1.0, 1e-6));
        assert!(near(easing(0.875), 0.5, 1e-6));
        assert!(near(easing(1.0), 0.0, 1e-6));
        let endless = native_loop(&legs, -1);
        assert!(near(endless.value_at(250.0), 0.5, 1e-6));
        assert!(near(endless.value_at(10_050.0), 0.5, 1e-6));
        let twice = native_loop(&legs, 2);
        assert!(near(twice.value_at(250.0), 0.5, 1e-6));
        assert_eq!(twice.value_at(500.0), 0.0);
    }

    fn overshoot(spec: SpringSpec) -> f32 {
        if spec.damping >= 1.0 {
            0.0
        } else {
            (-std::f32::consts::PI * spec.damping / (1.0 - spec.damping * spec.damping).sqrt())
                .exp()
        }
    }

    #[test]
    fn named_springs_have_ardias_physics_and_rune_runs_the_same_spring() {
        let want = [
            (springs::SNAPPY, 986.96, 56.55),
            (springs::SMOOTH, 246.74, 26.70),
            (springs::BOUNCY, 438.65, 25.13),
            (springs::PRESS, 2741.56, 104.72),
            (springs::RELEASE, 503.55, 24.68),
        ];
        for (spec, stiffness, damping) in want {
            let physics = spring(spec);
            assert!(
                near(physics.stiffness, stiffness, 0.01) && near(physics.damping, damping, 0.01),
                "{spec:?}"
            );
            assert_eq!(physics.mass, 1.0);
            let rune = spec.rune();
            assert!(
                near(
                    rune.stiffness(),
                    physics.stiffness,
                    physics.stiffness * 1e-4
                ),
                "{spec:?}"
            );
            assert!(
                near(rune.damping(), physics.damping, physics.damping * 1e-4),
                "{spec:?}"
            );
            assert_eq!(
                Spring::from_stiffness_damping(physics.stiffness, physics.damping, physics.mass),
                rune
            );
        }
        assert!(
            overshoot(springs::SNAPPY) < 0.01,
            "the press spring settles without overshooting"
        );
        assert!(
            overshoot(springs::PRESS) < 0.01,
            "the dip lands without overshoot"
        );
        assert!(
            near(overshoot(springs::RELEASE), 0.13, 0.02),
            "the release springs back about 13% past rest"
        );
    }

    // pressFeedback.test.mjs and pressMotionReduced.test.mjs
    #[test]
    fn the_lift_bounces_only_in_bounce_mode_with_reduce_motion_off() {
        source::set_reduce_motion(Some(false));
        assert_eq!(source::press_motion(), PressMotion::Still);
        assert_eq!(lift_spring(), springs::SNAPPY);
        source::set_press_motion(PressMotion::Bounce);
        assert_eq!(lift_spring(), springs::BOUNCY);
        source::set_reduce_motion(Some(true));
        assert_eq!(
            lift_spring(),
            springs::SNAPPY,
            "Reduce Motion lifts without the bounce"
        );
        source::set_reduce_motion(None);
        assert_eq!(
            lift_spring(),
            springs::SNAPPY,
            "an unknown Reduce Motion lifts without the bounce"
        );
        source::set_press_motion(PressMotion::Still);
    }
}
