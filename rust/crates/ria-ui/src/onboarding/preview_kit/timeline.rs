// Ported from ardia apps/browser/src/components/onboarding/previews/timeline.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scene clock and its keyframe tracks. A scene runs a linear clock `p` from 0 to 1 over its length; a track
//! maps `p` through keyframes in ms, eased with a cubic ease-out unless a stop pair asks for `linear`, and
//! clamped at both ends.
//!
//! Changes from Ardia:
//! - Ardia interpolates an `Animated.Value` on the native driver. Here a [`Track`] samples a progress, and
//!   [`Demo`] is the clock of `useDemo`: it starts at zero when the scene turns active and rests on the final
//!   frame (`p = 1`) while it is inactive. The screen that owns the scene stamps it with `Tx::clock`.
//! - `tracker.in` and `tracker.out` are [`Tracker::fade_in`] and [`Tracker::fade_out`]; `in` is a Rust keyword.

/// A keyframe: a time in ms from the scene start and a value.
pub type Stop = (f32, f32);

const SAMPLES: usize = 8;

/// `easeOut` (timeline.ts:8): the cubic ease-out of every keyframe segment.
pub fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

/// `linear` (timeline.ts:9): the shared linear override.
pub fn linear(x: f32) -> f32 {
    x
}

/// A keyframe track over the scene progress (`track`, timeline.ts:11-27).
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    input: Vec<f32>,
    output: Vec<f32>,
}

/// `track` (timeline.ts:11-27): `stops` over a scene of `duration` ms, each segment sampled 8 times along `ease`.
pub fn track(duration: f32, stops: &[Stop], ease: fn(f32) -> f32) -> Track {
    let mut tr = Track {
        input: Vec::with_capacity(stops.len() * SAMPLES + 1),
        output: Vec::with_capacity(stops.len() * SAMPLES + 1),
    };
    let push = |tr: &mut Track, ms: f32, value: f32| {
        let last = tr.input.last().map_or(f32::NEG_INFINITY, |l| l * duration);
        tr.input.push(ms.max(last + 0.5) / duration);
        tr.output.push(value);
    };
    for (i, &(ms, value)) in stops.iter().enumerate() {
        if i == 0 {
            push(&mut tr, ms, value);
            continue;
        }
        let (from, start) = stops[i - 1];
        if value == start {
            push(&mut tr, ms, value);
            continue;
        }
        for k in 1..=SAMPLES {
            let x = k as f32 / SAMPLES as f32;
            push(
                &mut tr,
                from + (ms - from) * x,
                start + (value - start) * ease(x),
            );
        }
    }
    if tr.input.len() == 1 {
        let (first, value) = (tr.input[0], tr.output[0]);
        push(&mut tr, first * duration + 1.0, value);
    }
    tr
}

impl Track {
    /// The value at scene progress `p`, clamped to the first and last keyframes.
    pub fn at(&self, p: f32) -> f32 {
        let (input, output) = (&self.input, &self.output);
        let Some(&last) = input.last() else {
            return 0.0;
        };
        if p <= input[0] {
            return output[0];
        }
        if p >= last {
            return *output.last().unwrap();
        }
        let i = input.partition_point(|&x| x <= p);
        let (x0, x1, y0, y1) = (input[i - 1], input[i], output[i - 1], output[i]);
        y0 + (y1 - y0) * (p - x0) / (x1 - x0)
    }
}

/// The tracks of one scene (`tracker`, timeline.ts:31-38).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracker {
    pub duration: f32,
}

impl Tracker {
    pub fn new(duration: f32) -> Tracker {
        Tracker { duration }
    }

    /// `t(stops)`: eased with the cubic ease-out.
    pub fn t(&self, stops: &[Stop]) -> Track {
        track(self.duration, stops, ease_out)
    }

    /// `t(stops, ease)`.
    pub fn t_with(&self, stops: &[Stop], ease: fn(f32) -> f32) -> Track {
        track(self.duration, stops, ease)
    }

    /// `t.in`: 0 to 1 from `ms` over `dur` ms (240 in Ardia).
    pub fn fade_in(&self, ms: f32, dur: f32) -> Track {
        self.t(&[(ms, 0.0), (ms + dur, 1.0)])
    }

    /// `t.out`: 1 to 0 from `ms` over `dur` ms.
    pub fn fade_out(&self, ms: f32, dur: f32) -> Track {
        self.t(&[(ms, 1.0), (ms + dur, 0.0)])
    }

    /// `t.step`: jumps from `from` to `to` at `ms`.
    pub fn step(&self, ms: f32, from: f32, to: f32) -> Track {
        self.t_with(&[(ms, from), (ms + 1.0, to)], linear)
    }

    /// `t.deg`: a rotation in degrees; Ardia's `extend` past 360 is the identity, so it is the track itself.
    pub fn deg(&self, stops: &[Stop]) -> Track {
        self.t(stops)
    }
}

/// The clock of a preview scene (`useDemo`, timeline.ts:40-53).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Demo {
    pub duration: f32,
    /// The clock (seconds) at which the scene turned active; `None` while it is inactive.
    started: Option<f64>,
}

impl Demo {
    /// An inactive scene of `duration` ms: it shows its final frame.
    pub fn new(duration: f32) -> Demo {
        Demo {
            duration,
            started: None,
        }
    }

    /// Turn the scene on or off at `clock` seconds. Turning it on starts it at zero; turning it off rests it on
    /// the final frame. Asking again for the state it has changes nothing.
    pub fn set_active(&mut self, active: bool, clock: f64) {
        match (active, self.started) {
            (true, None) => self.started = Some(clock),
            (false, Some(_)) => self.started = None,
            _ => {}
        }
    }

    /// The scene progress at `clock` seconds: linear from 0 to 1, then held at 1.
    pub fn progress(&self, clock: f64) -> f32 {
        match self.started {
            None => 1.0,
            Some(_) if self.duration <= 0.0 => 1.0,
            Some(start) => (((clock - start) * 1000.0) as f32 / self.duration).clamp(0.0, 1.0),
        }
    }

    /// The clock (seconds) at which the scene reaches its final frame, while it still runs; a screen asks for a
    /// wake at it.
    pub fn ends_at(&self, clock: f64) -> Option<f64> {
        let end = self.started? + f64::from(self.duration) / 1000.0;
        (clock < end).then_some(end)
    }
}

/// The opacity and x keyframes of one breadcrumb in a swap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrumbMove {
    pub opacity: [Stop; 2],
    pub x: [Stop; 2],
}

/// The leaving and arriving breadcrumb of a swap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrumbSwap {
    pub leaving: CrumbMove,
    pub arriving: CrumbMove,
}

const CRUMB_LEAVE: f32 = 120.0;
const CRUMB_ARRIVE: f32 = 200.0;
const CRUMB_SLIDE: f32 = 8.0;

/// `crumbSwap` (timeline.ts:55-63): at `ms`, the old crumb leaves left over 120 ms, then the new one arrives
/// from the right over 200 ms; each moves 8 points.
pub fn crumb_swap(ms: f32) -> CrumbSwap {
    let arrive = ms + CRUMB_LEAVE;
    CrumbSwap {
        leaving: CrumbMove {
            opacity: [(ms, 1.0), (arrive, 0.0)],
            x: [(ms, 0.0), (arrive, -CRUMB_SLIDE)],
        },
        arriving: CrumbMove {
            opacity: [(arrive, 0.0), (arrive + CRUMB_ARRIVE, 1.0)],
            x: [(arrive, CRUMB_SLIDE), (arrive + CRUMB_ARRIVE, 0.0)],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_track_clamps_and_eases_out_between_stops() {
        let t = Tracker::new(1000.0).t(&[(200.0, 0.0), (600.0, 10.0)]);
        assert_eq!(t.at(0.0), 0.0);
        assert_eq!(t.at(1.0), 10.0);
        // Halfway through the segment the ease-out is past halfway: 1 - 0.5³ = 0.875.
        assert!(near(t.at(0.4), 8.75));
    }

    #[test]
    fn a_held_value_and_a_single_stop_still_make_a_track() {
        let held = track(1000.0, &[(0.0, 3.0), (500.0, 3.0)], ease_out);
        assert_eq!(held.at(0.25), 3.0);
        let single = track(1000.0, &[(100.0, 4.0)], ease_out);
        assert_eq!(single.input.len(), 2);
        assert_eq!(single.at(0.9), 4.0);
    }

    #[test]
    fn stops_at_one_time_keep_increasing_inputs() {
        let t = Tracker::new(1000.0).step(300.0, 0.0, 1.0);
        assert!(t.input.windows(2).all(|w| w[1] > w[0]));
        assert_eq!(t.at(0.299), 0.0);
        // The 0.5 ms floor between inputs (timeline.ts:16) spreads the 8 samples of the step over 300.5..304 ms.
        assert_eq!(t.at(0.302), 0.5);
        assert_eq!(t.at(0.305), 1.0);
    }

    #[test]
    fn a_demo_starts_at_zero_when_active_and_rests_on_the_final_frame() {
        let mut demo = Demo::new(1200.0);
        assert_eq!(demo.progress(5.0), 1.0);
        demo.set_active(true, 10.0);
        assert_eq!(demo.progress(10.0), 0.0);
        assert!(near(demo.progress(10.6), 0.5));
        assert_eq!(demo.ends_at(10.6), Some(11.2));
        demo.set_active(true, 10.9);
        assert!(near(demo.progress(10.6), 0.5));
        assert_eq!(demo.progress(20.0), 1.0);
        assert_eq!(demo.ends_at(20.0), None);
        demo.set_active(false, 10.7);
        assert_eq!(demo.progress(10.7), 1.0);
    }

    #[test]
    fn a_crumb_swap_leaves_for_120_ms_then_arrives_for_200() {
        let swap = crumb_swap(400.0);
        assert_eq!(swap.leaving.opacity, [(400.0, 1.0), (520.0, 0.0)]);
        assert_eq!(swap.leaving.x, [(400.0, 0.0), (520.0, -8.0)]);
        assert_eq!(swap.arriving.opacity, [(520.0, 0.0), (720.0, 1.0)]);
        assert_eq!(swap.arriving.x, [(520.0, 8.0), (720.0, 0.0)]);
    }
}
