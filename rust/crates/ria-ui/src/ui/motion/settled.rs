// Ported from ardia apps/browser/src/components/ui/useSettled.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `createSettler` (`useSettled.ts:16-47`): apply the first value of a burst at once, then one
//! value per interval, and always the last (a window being resized).
//!
//! Changes from Ardia:
//! - Ardia's `setTimeout` becomes a due time. [`Settler::push`] hands it back through
//!   [`Settler::due_ms`]; the owner passes it to [`rune::Tx::wake_at`], and the owner's poll
//!   calls [`Settler::fire`] with [`rune::Tx::clock`], as a timed state does in Rune.
//! - `useSettled`'s React ref is a field of the owner's state. `Size` and `sameSize` compare a
//!   window's size; they belong to the window code that measures, not to the settling.

/// `SETTLE_MS` (`useSettled.ts:3`).
pub const SETTLE_MS: f64 = 120.0;

/// `createSettler` (`useSettled.ts:16-47`). Times are milliseconds on one clock.
#[derive(Clone, Debug)]
pub struct Settler<T> {
    /// `interval`, in milliseconds.
    pub interval_ms: f64,
    last_ms: f64,
    pending: Option<T>,
    due_ms: Option<f64>,
}

impl<T> Settler<T> {
    pub fn new(interval_ms: f64) -> Self {
        Self {
            interval_ms,
            last_ms: f64::NEG_INFINITY,
            pending: None,
            due_ms: None,
        }
    }

    /// `push` (`useSettled.ts:23-33`): the value to apply now, when this change opens a quiet
    /// stretch. Otherwise the value replaces the pending one.
    pub fn push(&mut self, value: T, now_ms: f64) -> Option<T> {
        let quiet = now_ms - self.last_ms > self.interval_ms;
        self.last_ms = now_ms;
        if quiet && self.due_ms.is_none() {
            return Some(value);
        }
        self.pending = Some(value);
        if self.due_ms.is_none() {
            self.due_ms = Some(now_ms + self.interval_ms);
        }
        None
    }

    /// The time in milliseconds at which the pending value is due; `None` when nothing waits.
    pub fn due_ms(&self) -> Option<f64> {
        self.due_ms
    }

    /// `flush` (`useSettled.ts:40-45`): the pending value once its time has come.
    pub fn fire(&mut self, now_ms: f64) -> Option<T> {
        if self.due_ms.is_some_and(|due| due <= now_ms) {
            self.due_ms = None;
            self.pending.take()
        } else {
            None
        }
    }

    /// `cancel` (`useSettled.ts:34-38`): drops the pending value and its timer.
    pub fn cancel(&mut self) {
        self.due_ms = None;
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `clocked` helper of `useSettled.test.mjs`: the clock starts at 1000 ms, and a timer
    /// due by the end of an advance fires there.
    struct Clocked {
        at_ms: f64,
        applied: Vec<i32>,
        settler: Settler<i32>,
    }

    fn clocked(interval_ms: f64) -> Clocked {
        Clocked {
            at_ms: 1000.0,
            applied: Vec::new(),
            settler: Settler::new(interval_ms),
        }
    }

    impl Clocked {
        fn push(&mut self, value: i32) {
            if let Some(value) = self.settler.push(value, self.at_ms) {
                self.applied.push(value);
            }
        }

        fn advance(&mut self, ms: f64) {
            self.at_ms += ms;
            if let Some(value) = self.settler.fire(self.at_ms) {
                self.applied.push(value);
            }
        }
    }

    #[test]
    fn a_lone_change_applies_at_once() {
        let mut c = clocked(SETTLE_MS);
        c.push(1);
        assert_eq!(c.applied, [1]);
        c.advance(500.0);
        c.push(2);
        assert_eq!(c.applied, [1, 2]);
    }

    #[test]
    fn a_burst_applies_at_most_once_per_interval_and_always_ends_on_the_last_value() {
        let mut c = clocked(SETTLE_MS);
        for i in 1..=60 {
            c.push(i);
            c.advance(8.0);
        }
        assert!(c.applied.len() <= 6, "{} applies", c.applied.len());
        c.advance(200.0);
        assert_eq!(c.applied.last(), Some(&60));
        assert_eq!(c.applied[0], 1);
    }

    #[test]
    fn an_interval_of_0_applies_every_change_in_order() {
        let mut c = clocked(0.0);
        for i in 1..=5 {
            c.push(i);
            c.advance(8.0);
        }
        assert_eq!(c.applied, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn cancel_drops_a_pending_value() {
        let mut c = clocked(SETTLE_MS);
        c.push(1);
        c.push(2);
        assert_eq!(
            c.settler.due_ms(),
            Some(1120.0),
            "the second change waits one interval"
        );
        c.settler.cancel();
        assert_eq!(c.settler.due_ms(), None);
        c.advance(500.0);
        assert_eq!(c.applied, [1]);
    }
}
