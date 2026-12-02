// Ported from ardia apps/browser/src/components/sidebar/dragProfiles.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profile targets of a drag (`dragProfiles.ts`): a hold over a profile icon or in the edge band of the
//! sidebar switches the profile.
//!
//! Changes from Ardia: a timer is a deadline on the drag's clock. [`HeldTimer::fire`] returns the held key once
//! the clock passes it; the controller marks the hold from [`HeldTimer::held`] instead of a callback.

use super::model::{Frame, inside};

/// How long a profile icon is held (`dragProfiles.ts:6`).
pub const PROFILE_HOLD_MS: f64 = 500.0;
/// How long the edge band is held (`dragProfiles.ts:7`).
pub const EDGE_HOLD_MS: f64 = 550.0;
/// The width of the edge band (`dragProfiles.ts:8`).
pub const EDGE_BAND: f32 = 16.0;

/// A side of the sidebar (`Edge`, `dragProfiles.ts:10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

/// `edgeStep` (`dragProfiles.ts:12`).
pub fn edge_step(side: Edge) -> i32 {
    match side {
        Edge::Left => -1,
        Edge::Right => 1,
    }
}

/// `edgeAt` (`dragProfiles.ts:14-19`): the edge band under the pointer. A sidebar narrower than three bands has
/// none.
pub fn edge_at(sidebar: Frame, x: f32, y: f32) -> Option<Edge> {
    if y < sidebar.y || y > sidebar.y + sidebar.h || sidebar.w < EDGE_BAND * 3.0 {
        return None;
    }
    if x >= sidebar.x && x < sidebar.x + EDGE_BAND {
        return Some(Edge::Left);
    }
    if x <= sidebar.x + sidebar.w && x > sidebar.x + sidebar.w - EDGE_BAND {
        return Some(Edge::Right);
    }
    None
}

/// A hold that fires once after `ms` on one key (`HeldTimer`, `dragProfiles.ts:21-52`).
#[derive(Clone, Debug, PartialEq)]
pub struct HeldTimer<K> {
    held: Option<K>,
    due: Option<f64>,
    ms: f64,
}

impl<K: Clone + PartialEq> HeldTimer<K> {
    pub fn new(ms: f64) -> HeldTimer<K> {
        HeldTimer {
            held: None,
            due: None,
            ms,
        }
    }

    /// `hold`: holds `key` from `now`; the same key keeps its deadline, another key starts over.
    pub fn hold(&mut self, key: Option<K>, now: f64) {
        if key == self.held {
            return;
        }
        self.release();
        if let Some(key) = key {
            self.held = Some(key);
            self.due = Some(now + self.ms);
        }
    }

    /// `release`.
    pub fn release(&mut self) {
        self.due = None;
        self.held = None;
    }

    /// The key that the timer holds (the mark of the hold).
    pub fn held(&self) -> Option<&K> {
        self.held.as_ref()
    }

    /// The deadline of the hold.
    pub fn due(&self) -> Option<f64> {
        self.due
    }

    /// The held key once `now` passes the deadline; the hold is released (`onHeld(key)`).
    pub fn fire(&mut self, now: f64) -> Option<K> {
        if self.due.is_none_or(|due| now < due) {
            return None;
        }
        let key = self.held.clone();
        self.release();
        key
    }
}

/// The profile icons that take a drag (`ProfileTargets`, `dragProfiles.ts:54-84`).
#[derive(Clone, Debug)]
pub struct ProfileTargets {
    frames: Vec<(String, Frame)>,
    pub timer: HeldTimer<String>,
}

impl Default for ProfileTargets {
    fn default() -> ProfileTargets {
        ProfileTargets {
            frames: Vec::new(),
            timer: HeldTimer::new(PROFILE_HOLD_MS),
        }
    }
}

impl ProfileTargets {
    /// `use`: the measured frames of the icons.
    pub fn use_frames(&mut self, frames: Vec<(String, Frame)>) {
        self.frames = frames;
    }

    /// `under`: the icon under the pointer.
    pub fn under(&self, x: f32, y: f32) -> Option<String> {
        self.frames
            .iter()
            .find(|(_, f)| inside(*f, x, y, 0.0))
            .map(|(id, _)| id.clone())
    }
}
