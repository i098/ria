// Ported from ardia apps/browser/src/components/ui/cssMotion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Ardia's CSS motion exports (`cssMotion.ts`): a spring by its closed form, a timing curve as
//! `linear()` stops, a spring as such stops, and where a curve first reaches a value.
//!
//! Changes from Ardia:
//! - Ardia writes strings for a stylesheet. Ria keeps numbers: a curve is a list of stops
//!   ([`Stops`]), and [`Ease::easing`] in `motion.rs` hands Rune the same stops.
//! - `overshootClamping: true` on the pinch spring (`PinchArea.tsx:7`) becomes a Rune tween that
//!   follows the spring until it first reaches its target, then stops there
//!   ([`clamped_snappy`]): Rune's `Spring` has no clamp.

use std::sync::LazyLock;

use rune::{Curve, Easing};

use super::motion::{SpringPhysics, spring, springs};

/// The default stops of a curve (`cssMotion.ts:6`).
pub const CURVE_STEPS: usize = 32;
/// The default stops of a spring (`cssMotion.ts:7`).
pub const SPRING_STEPS: usize = 60;
const SPRING_REST: f32 = 0.001;
const SPRING_LONGEST_MS: u32 = 10_000;
const REACH_STEPS: u8 = 40;

/// `fixed` (`cssMotion.ts:12`): four decimals, rounded as JavaScript's `Math.round` rounds.
fn fixed(n: f32) -> f32 {
    (n * 10_000.0 + 0.5).floor() / 10_000.0
}

/// A timing curve as evenly spaced stops from 0 to 1: CSS's `linear()`.
#[derive(Clone, Debug, PartialEq)]
pub struct Stops {
    pub stops: Vec<f32>,
}

impl Stops {
    /// The curve at `t` in 0..1, straight between its stops.
    pub fn eval(&self, t: f32) -> f32 {
        let last = self.stops.len() - 1;
        if last == 0 {
            return self.stops[0];
        }
        let at = t.clamp(0.0, 1.0) * last as f32;
        let i = (at.floor() as usize).min(last - 1);
        self.stops[i] + (self.stops[i + 1] - self.stops[i]) * (at - i as f32)
    }
}

/// `cssEasing` (`cssMotion.ts:14-17`): the stops of `curve` from 0 to 1 in `steps` steps. The
/// first stop is 0 and the last is 1, whatever `curve` gives there.
pub fn css_easing(curve: impl Fn(f32) -> f32, steps: usize) -> Stops {
    Stops {
        stops: (0..=steps)
            .map(|i| match i {
                0 => 0.0,
                n if n == steps => 1.0,
                n => fixed(curve(n as f32 / steps as f32)),
            })
            .collect(),
    }
}

/// `springAt` (`cssMotion.ts:19-35`): where a spring from rest at 0 towards 1 is `seconds` in,
/// and its velocity.
pub fn spring_at(
    SpringPhysics {
        stiffness,
        damping,
        mass,
    }: SpringPhysics,
    seconds: f32,
) -> (f32, f32) {
    let omega = (stiffness / mass).sqrt();
    let zeta = damping / (2.0 * (stiffness * mass).sqrt());
    if zeta < 1.0 {
        let omega_d = omega * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * omega * seconds).exp();
        let x = 1.0
            - decay
                * ((omega_d * seconds).cos()
                    + (zeta * omega / omega_d) * (omega_d * seconds).sin());
        let v = decay * (omega_d * seconds).sin() * (omega * omega / omega_d);
        (x, v)
    } else {
        let decay = (-omega * seconds).exp();
        (
            1.0 - decay * (1.0 + omega * seconds),
            omega * omega * seconds * decay,
        )
    }
}

/// A spring as a timing curve: how long it takes, and where it is at each step.
#[derive(Clone, Debug, PartialEq)]
pub struct SpringCurve {
    pub ms: u32,
    pub curve: Stops,
}

/// `cssSpring` (`cssMotion.ts:37-46`): the first whole millisecond at which the spring from rest
/// towards 1 is within 0.001 of it, and its curve in `steps` stops up to then. A spring that
/// never rests runs for 10 seconds.
pub fn css_spring(physics: SpringPhysics, steps: usize) -> SpringCurve {
    let mut ms = 1;
    while ms < SPRING_LONGEST_MS {
        let (x, v) = spring_at(physics, ms as f32 / 1000.0);
        if (1.0 - x).abs() < SPRING_REST && v.abs() < SPRING_REST {
            break;
        }
        ms += 1;
    }
    SpringCurve {
        ms,
        curve: css_easing(|t| spring_at(physics, t * ms as f32 / 1000.0).0, steps),
    }
}

/// `timeToReach` (`cssMotion.ts:49-57`): where in 0..1 `curve` first reaches `progress`.
pub fn time_to_reach(curve: impl Fn(f32) -> f32, progress: f32) -> f32 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..REACH_STEPS {
        let mid = (low + high) / 2.0;
        if curve(mid) >= progress {
            high = mid;
        } else {
            low = mid;
        }
    }
    high
}

const CLAMP_STEPS: usize = 64;

/// The snappy spring from rest to the moment it first reaches its target: its duration in
/// seconds, and its `[progress, value]` points.
static SNAPPY_TO_TARGET: LazyLock<(f32, Vec<[f32; 2]>)> = LazyLock::new(|| {
    let physics = spring(springs::SNAPPY);
    let whole = css_spring(physics, CLAMP_STEPS);
    let at = |t: f32| spring_at(physics, t * whole.ms as f32 / 1000.0).0;
    let reach = time_to_reach(at, 1.0);
    let seconds = reach * whole.ms as f32 / 1000.0;
    let points = (0..=CLAMP_STEPS)
        .map(|i| {
            let x = i as f32 / CLAMP_STEPS as f32;
            [x, at(x * reach)]
        })
        .collect();
    (seconds, points)
});

/// `overshootClamping: true` on the snappy spring (`PinchArea.tsx:7`): a tween that follows the
/// spring from rest until it first reaches its target, then stops there.
pub fn clamped_snappy() -> Curve {
    let (seconds, points) = &*SNAPPY_TO_TARGET;
    Curve::tween(*seconds, Easing::Piecewise(points.as_slice()))
}

#[cfg(test)]
mod tests {
    use super::super::motion::{SpringSpec, curve};
    use super::*;

    fn near(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    const NAMED: [SpringSpec; 5] = [
        springs::SNAPPY,
        springs::SMOOTH,
        springs::BOUNCY,
        springs::PRESS,
        springs::RELEASE,
    ];

    #[test]
    fn css_stops_pin_their_ends_and_round_to_four_decimals() {
        // 1 - (1 - t)^3 at 0.25, 0.5 and 0.75 is 0.578125, 0.875 and 0.984375.
        assert_eq!(
            css_easing(|t| curve::ENTER.eval(t), 4).stops,
            [0.0, 0.5781, 0.875, 0.9844, 1.0]
        );
        assert_eq!(css_easing(|t| t + 5.0, 1).stops, [0.0, 1.0]);
    }

    #[test]
    fn rune_runs_the_same_spring_as_the_closed_form() {
        for spec in NAMED {
            let physics = spring(spec);
            let rune = spec.rune();
            assert!(
                near(rune.response(), spec.response, spec.response * 1e-4),
                "{spec:?}"
            );
            assert!(near(rune.zeta(), spec.damping, 1e-4), "{spec:?}");
            let whole = css_spring(physics, SPRING_STEPS);
            for i in 0..=SPRING_STEPS {
                let t = i as f32 / SPRING_STEPS as f32 * whole.ms as f32 / 1000.0;
                let closed = spring_at(physics, t).0;
                let run = rune.sample(0.0, 0.0, 1.0, t).0;
                assert!(
                    near(run, closed, 2e-3),
                    "{spec:?} at {t} s: Rune {run}, closed form {closed}"
                );
            }
        }
    }

    #[test]
    fn a_css_spring_lasts_until_the_spring_rests() {
        for spec in NAMED {
            let physics = spring(spec);
            let whole = css_spring(physics, SPRING_STEPS);
            let (x, v) = spring_at(physics, whole.ms as f32 / 1000.0);
            assert!(
                (1.0 - x).abs() < SPRING_REST && v.abs() < SPRING_REST,
                "{spec:?}"
            );
            let (x, v) = spring_at(physics, (whole.ms - 1) as f32 / 1000.0);
            assert!(
                (1.0 - x).abs() >= SPRING_REST || v.abs() >= SPRING_REST,
                "{spec:?} rests a millisecond early"
            );
            assert_eq!(whole.curve.stops.len(), SPRING_STEPS + 1);
        }
    }

    #[test]
    fn the_clamped_snappy_stops_where_the_spring_first_reaches_its_target() {
        let Curve::Tween { duration, easing } = clamped_snappy() else {
            panic!("the clamp is a tween");
        };
        let snappy = springs::SNAPPY.rune();
        let raw = |t: f32| snappy.sample(0.0, 0.0, 1.0, t * duration).0;
        // A straight piece of the table is off the spring by at most x''·h²/8, where h is one
        // table step and |x''| stays under ω² (ω = 2π / response) with a margin for the damping.
        let omega = std::f32::consts::TAU / 0.2;
        let step = duration / CLAMP_STEPS as f32;
        let bound = 1.5 * omega * omega * step * step / 8.0;
        for i in 0..=400 {
            let t = i as f32 / 400.0;
            let value = easing.eval(t);
            assert!(
                near(value, raw(t), bound),
                "the clamp leaves the spring at {t}: bound {bound}"
            );
            assert!(
                value <= 1.0 + 1e-4,
                "the clamp passes its target at {t}: {value}"
            );
        }
        // The tween ends at the first touch: the spring is short of its target before, and
        // passes it later, which the clamp cuts.
        assert!(raw(0.95) < 1.0);
        assert!((1..=200).any(|i| raw(1.0 + i as f32 / 100.0) > 1.0 + 1e-4));
    }

    #[test]
    fn time_to_reach_finds_where_a_curve_first_reaches_a_value() {
        // 1 - (1 - t)^3 is 0.5 where (1 - t)^3 is 0.5.
        assert!(near(
            time_to_reach(|t| curve::ENTER.eval(t), 0.5),
            1.0 - 0.5f32.cbrt(),
            1e-5
        ));
    }
}
