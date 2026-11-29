// Ported from ardia apps/browser/src/components/media/Marquee.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The title and artist marquee of the players (`components/media/Marquee.tsx`, A-166, A-167, A-177).
//!
//! The lines of one group share the progress, and the widest overflow sets the timing: pause at the start, scroll
//! linearly to the end at `mediaMotion.marqueeSpeed`, pause, scroll back. Text that fits does not move.
//!
//! Changes from Ardia:
//! - Ardia measures the box and the text with `onLayout` and reports each overflow to the group. Here a caller gives
//!   the width of the box, and the group measures each text with `rune::text::measure` in the view.
//! - A group that repeats is a Rune slide loop whose easing is the pause, scroll, pause, scroll path, so no clock
//!   runs in the app. A group that runs once (the sidebar player at rest) is a [`Live`] offset that pulses to the end
//!   and back once.
//! - Ardia fades a clipped edge with slices of the opaque background or with faded copies of the line, because React
//!   Native cannot mask. Rune masks: both treatments are one linear clip fade of [`FADE`] points, over any
//!   background. Rune cannot animate a clip fade, so the left edge fades for the whole loop, where Ardia keeps it
//!   sharp during the pause at the start; a line that holds still (Reduce Motion) fades only its right edge.
//! - Reduce Motion holds the text at its start.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::tok::TextStyle;
use rune::{AnimExt, Color, Curve, Easing, El, Live, LoopSpec, el, row, text};

use super::tokens::media_motion::{MARQUEE_PAUSE, MARQUEE_SPEED};
use crate::ui::motion::source::reduce_motion;

/// `FADE` (`Marquee.tsx:6`): the width of the fade at a clipped edge.
pub const FADE: f32 = 12.0;

/// One line of a group.
pub struct Line<'a> {
    pub id: &'a str,
    pub text: &'a str,
    pub style: TextStyle,
    pub color: Color,
    /// The width of the box the line shows in.
    pub width: f32,
    pub height: f32,
}

/// How often a group runs (`useMarqueeGroup`, `iterations`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passes {
    /// `-1`: the group runs while it shows.
    Repeat,
    /// `1`: the group runs once each time it starts.
    Once,
}

/// The timing of a group: the pause and one scroll, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub pause: f32,
    pub scroll: f32,
}

impl Timing {
    /// `useMarqueeGroup` (`Marquee.tsx:18-35`): the widest overflow sets the scroll time.
    pub fn of(max_overflow: f32) -> Timing {
        Timing {
            pause: MARQUEE_PAUSE / 1000.0,
            scroll: max_overflow / MARQUEE_SPEED,
        }
    }

    /// One pass: pause, scroll, pause, scroll back.
    pub fn period(self) -> f32 {
        2.0 * (self.pause + self.scroll)
    }

    /// The path of one pass as a piecewise-linear easing from time to progress.
    fn stops(self) -> [[f32; 2]; 5] {
        let p = self.period();
        let a = self.pause / p;
        let b = (self.pause + self.scroll) / p;
        let c = (2.0 * self.pause + self.scroll) / p;
        [[0.0, 0.0], [a, 0.0], [b, 1.0], [c, 1.0], [1.0, 0.0]]
    }
}

/// The overflow of `text` in a box `width` points wide; `0` when it fits (`Marquee.tsx:60`).
pub fn overflow(natural: f32, width: f32) -> f32 {
    if width > 0.0 && natural > width + 0.5 {
        natural - width
    } else {
        0.0
    }
}

fn natural_width(line: &Line) -> f32 {
    rune::text::measure(line.text, &[], line.style, None).0
}

type Stops = &'static [[f32; 2]];

/// The easing of a group's path. `Easing::Piecewise` takes a `'static` table, so each timing is leaked once and
/// cached, as `symbol.rs` caches its icons. shortcut: one table per distinct overflow stays for the life of the app,
/// a few dozen bytes each; upgrade if Rune's easing takes an owned table.
fn path(timing: Timing) -> Easing {
    thread_local! {
        static PATHS: RefCell<HashMap<(u32, u32), Stops>> = RefCell::new(HashMap::new());
    }
    let key = (timing.pause.to_bits(), timing.scroll.to_bits());
    let stops = PATHS.with_borrow_mut(|paths| {
        *paths
            .entry(key)
            .or_insert_with(|| Box::leak(Box::new(timing.stops())))
    });
    Easing::Piecewise(stops)
}

/// The run-once state of a group: its offsets, and the key and mode they last started with.
struct Once {
    started: Option<String>,
    offsets: Vec<Live<[f32; 2]>>,
}

thread_local! {
    static ONCE: RefCell<HashMap<String, Once>> = RefCell::new(HashMap::new());
}

/// The offsets of a run-once group `group`, pulsed once each time the group starts with a new `reset` key or comes
/// back from repeating.
fn once_offsets(
    group: &str,
    reset: &str,
    overflows: &[f32],
    timing: Timing,
) -> Vec<Live<[f32; 2]>> {
    ONCE.with_borrow_mut(|all| {
        let once = all.entry(group.to_owned()).or_insert_with(|| Once {
            started: None,
            offsets: Vec::new(),
        });
        if once.offsets.len() != overflows.len() {
            once.offsets = overflows.iter().map(|_| Live::new([0.0, 0.0])).collect();
            once.started = None;
        }
        if once.started.as_deref() != Some(reset) {
            once.started = Some(reset.to_owned());
            let hold = std::time::Duration::from_secs_f32(timing.scroll + 2.0 * timing.pause);
            for (live, &o) in once.offsets.iter().zip(overflows) {
                live.snap([0.0, 0.0]);
                if o > 0.0 {
                    live.pulse([-o, 0.0], [0.0, 0.0], hold);
                }
            }
        }
        once.offsets.clone()
    })
}

/// Forget that a run-once group ran, so it runs again the next time it shows as [`Passes::Once`].
fn rearm(group: &str) {
    ONCE.with_borrow_mut(|all| {
        if let Some(once) = all.get_mut(group) {
            once.started = None;
        }
    });
}

/// `useMarqueeGroup` and `Marquee` (`Marquee.tsx:13-103`): the lines of group `group`, which starts again when
/// `reset` changes.
pub fn marquee_group(group: &str, reset: &str, lines: &[Line], passes: Passes) -> Vec<El> {
    let naturals: Vec<f32> = lines.iter().map(natural_width).collect();
    let overflows: Vec<f32> = lines
        .iter()
        .zip(&naturals)
        .map(|(l, &n)| overflow(n, l.width))
        .collect();
    let max = overflows.iter().copied().fold(0.0, f32::max);
    let still = max < 1.0 || reduce_motion() == Some(true);
    let timing = Timing::of(max);
    let offsets = match passes {
        Passes::Once if !still => Some(once_offsets(group, reset, &overflows, timing)),
        _ => {
            rearm(group);
            None
        }
    };
    let scroll = Curve::linear(timing.scroll);
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let (natural, overflow) = (naturals[i], overflows[i]);
            let mut t = text(line.text.to_owned())
                .font(line.style)
                .color(line.color)
                .single_line();
            if overflow > 0.0 && !still {
                t = t.w(natural);
                t = match &offsets {
                    Some(offsets) => t.live_offset(
                        offsets[i]
                            .smooth_with(scroll.delay(timing.pause))
                            .rest_with(scroll),
                    ),
                    None => t.key(format!("{group}:{reset}:{}", line.id)).looping(
                        LoopSpec::slide(
                            f64::from(timing.period()),
                            [0.0, 0.0],
                            [-overflow / natural, 0.0],
                        )
                        .easing(path(timing)),
                    ),
                };
            }
            let mut b = row().w(line.width).h(line.height).items_center();
            if overflow > 0.0 {
                b = b.clip_fade_linear(if still { 0.0 } else { FADE }, 0.0, FADE, 0.0);
            }
            b.child(t)
        })
        .collect()
}

/// A box of the height of a line with nothing in it, for a line a player omits.
pub fn empty(width: f32, height: f32) -> El {
    el().w(width).h(height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitting_text_does_not_move_and_the_widest_overflow_sets_the_time() {
        assert_eq!(overflow(100.0, 100.4), 0.0, "half a point of slack fits");
        assert_eq!(overflow(130.0, 100.0), 30.0);
        let t = Timing::of(60.0);
        assert_eq!(t.scroll, 2.0, "30 points a second");
        assert_eq!(t.period(), 7.0);
        let s = t.stops();
        assert_eq!(s[1], [1.5 / 7.0, 0.0], "pause at the start");
        assert_eq!(s[2], [3.5 / 7.0, 1.0], "scroll to the end");
        assert_eq!(s[3], [5.0 / 7.0, 1.0], "pause at the end");
        assert_eq!(s[4], [1.0, 0.0], "scroll back");
    }
}
