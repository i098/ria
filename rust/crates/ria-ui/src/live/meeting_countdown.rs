// Ported from ardia apps/browser/src/components/live/MeetingCountdown.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The time left in a meeting, after the title of its group (`components/live/MeetingCountdown.tsx`).
//!
//! Changes from Ardia:
//! - Rune has no keyframed rotation: a loop turns only for ever (`LoopSpec::rotation`), and a sequence moves only
//!   opacity and scale. The wiggle (A-161) samples its six legs at the clock time of each view run, and each turn
//!   springs on a tween of one leg (`rotate_motion`).
//! - The wiggled marks are a thread-local set, as Ardia's module-level `wiggled` set is.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use rune::{El, text};

use super::fixture::{MINUTE, WIGGLE_MARKS_MIN, live_fixture, now, now_every, time_remaining};
use super::tokens::{live_colors, live_motion};
use crate::ui::motion::curve;
use crate::ui::motion::motion::native_loop;
use crate::ui::theme::look::{TypeSize, WeightName, font, weight};
use crate::ui::theme::tokens::{TABULAR_NUMS, space};
use crate::ui::theme::use_theme;

/// The countdown shows in the last ten minutes (`SHOW_WITHIN_MIN`).
const SHOW_WITHIN_MIN: f64 = 10.0;
/// The swing of the wiggle at a leg value of 1.
const WIGGLE_DEGREES: f32 = 4.0;

thread_local! {
    /// `wiggled`: `"<group>:<mark>"` of each mark that wiggled or went by.
    static WIGGLED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// The clock time at which the wiggle of a group started.
    static WIGGLE_AT: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new());
}

/// The result of `useMeetingCountdown`.
#[derive(Clone, Debug, PartialEq)]
pub struct Countdown {
    pub label: Option<String>,
    pub urgent: bool,
    /// The turn of the group title, in radians.
    pub rotate: f32,
}

/// `useMeetingCountdown` (`MeetingCountdown.tsx:12-37`): the label, its urgency and the wiggle of a group.
pub fn use_meeting_countdown(group_id: &str) -> Countdown {
    let fixture = live_fixture();
    let meeting = fixture
        .meeting_groups
        .iter()
        .find(|g| g.group_id == group_id);
    // `useNow(5_000, ...)`.
    let clock = now_every(5_000.0);
    let end = meeting
        .filter(|m| m.ended_at.is_none())
        .and_then(|m| m.end)
        .map(|n| n.0);
    let minutes_left = end.map(|end| (end - clock) / MINUTE);
    if let Some(left) = minutes_left {
        wiggle_marks(group_id, left, now());
    }
    Countdown {
        label: end
            .zip(minutes_left)
            .filter(|(_, left)| *left <= SHOW_WITHIN_MIN)
            .map(|(end, _)| time_remaining(end, clock)),
        urgent: minutes_left.is_some_and(|left| left <= 2.0),
        rotate: rotation(group_id, now()),
    }
}

/// The effect of `MeetingCountdown.tsx:20-27`: mark each mark gone by, and start the wiggle once when a mark is due.
fn wiggle_marks(group_id: &str, minutes_left: f64, at: f64) {
    let due = WIGGLED.with(|cell| {
        let mut wiggled = cell.borrow_mut();
        let due: Vec<f64> = WIGGLE_MARKS_MIN
            .into_iter()
            .filter(|&m| {
                minutes_left <= m && minutes_left > m - 1.0 && !wiggled.contains(&key(group_id, m))
            })
            .collect();
        for m in WIGGLE_MARKS_MIN {
            if minutes_left <= m - 1.0 {
                wiggled.insert(key(group_id, m));
            }
        }
        for &m in &due {
            wiggled.insert(key(group_id, m));
        }
        !due.is_empty()
    });
    if due {
        WIGGLE_AT.with(|cell| cell.borrow_mut().insert(group_id.to_owned(), at));
    }
}

fn key(group_id: &str, mark: f64) -> String {
    format!("{group_id}:{mark}")
}

/// `wiggle.interpolate(-1..1 → -4deg..4deg)` at `at`: the wiggle legs played once from its start, else 0.
fn rotation(group_id: &str, at: f64) -> f32 {
    let Some(start) = WIGGLE_AT.with(|cell| cell.borrow().get(group_id).copied()) else {
        return 0.0;
    };
    let value = native_loop(&live_motion::WIGGLE, 1).value_at((at - start) as f32);
    (value * WIGGLE_DEGREES).to_radians()
}

/// Puts the wiggle of a countdown on the group title, as `GroupBlock.tsx:214` does with `rotate`.
pub fn wiggling(title: El, countdown: &Countdown) -> El {
    title
        .rotate(countdown.rotate)
        .rotate_motion(curve::MOVE.tween(live_motion::WIGGLE[0].ms))
}

/// `MeetingTimeLabel` (`MeetingCountdown.tsx:39-47`): caption, semibold, tabular numbers; red at two minutes.
pub fn meeting_time_label(label: &str, urgent: bool) -> El {
    let theme = use_theme();
    let mut style = font(TypeSize::Caption).features(TABULAR_NUMS);
    style.weight = weight(WeightName::Semibold);
    let color = if urgent {
        live_colors().now
    } else {
        theme.text_secondary
    };
    text(label.to_owned())
        .font(style)
        .color(color)
        .single_line()
        .mr(space::XS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_wiggles_once_and_a_mark_gone_by_never_wiggles() {
        let group = "test-wiggle";
        // Seven minutes left: no mark is due, and no mark is gone by.
        wiggle_marks(group, 7.0, 0.0);
        assert_eq!(rotation(group, 50.0), 0.0);
        // 4.9 minutes: the five-minute mark is due; 50 ms in, the first leg turns toward +4 degrees.
        wiggle_marks(group, 4.9, 1_000.0);
        assert!(rotation(group, 1_050.0) > 0.0);
        assert_eq!(
            rotation(group, 1_000.0 + 600.0),
            0.0,
            "the wiggle ends at rest"
        );
        // The same mark again does not restart it.
        wiggle_marks(group, 4.5, 5_000.0);
        assert_eq!(WIGGLE_AT.with(|c| c.borrow()[group]), 1_000.0);
        // A group first seen with 0.5 minutes left marks both marks as gone by, without a wiggle.
        let late = "test-late";
        wiggle_marks(late, 0.5, 0.0);
        assert_eq!(rotation(late, 50.0), 0.0);
    }
}
