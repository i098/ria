// Ported from ardia apps/browser/src/components/omnibox/keyHoldReplay.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Whether the platform replays a held key into the field: while it does, the bar hides its inline completion.
//!
//! Changes from Ardia:
//! - The hook and the store it reads (`state/omnibox/keyHoldReplay.ts`) are one value of the bar,
//!   [`KeyHoldReplay`], not a store of every field by its native tag. The host calls [`KeyHoldReplay::heard`]
//!   when the platform reports a replay; until a host does, no replay shows.
//! - The guard expiry is read against a clock time, not a timer that redraws; Rune draws the next frame anyway.
//! - `noteReplayGuardExpired` (telemetry) is not ported: Ria has no telemetry store.

/// `REPLAY_GUARD_MS` (`state/omnibox/keyHoldReplay.ts:5`): a replay that does not end clears after this time.
pub const REPLAY_GUARD_MS: u64 = 2000;

/// The replay state of one field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyHoldReplay {
    until_ms: Option<u64>,
}

impl KeyHoldReplay {
    /// `heard` (`keyHoldReplay.ts:16-31`): the platform replays `count` keys; 0 ends the replay.
    pub fn heard(&mut self, count: u32, now_ms: u64) {
        self.until_ms = (count > 0).then_some(now_ms + REPLAY_GUARD_MS);
    }

    /// `useKeyHoldReplay` (`keyHoldReplay.ts:5-9`): whether a replay into the field runs now.
    pub fn replaying(&self, now_ms: u64) -> bool {
        self.until_ms.is_some_and(|until| now_ms < until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replay_ends_on_zero_or_after_the_guard() {
        let mut replay = KeyHoldReplay::default();
        assert!(!replay.replaying(0));
        replay.heard(3, 100);
        assert!(replay.replaying(100 + REPLAY_GUARD_MS - 1));
        assert!(!replay.replaying(100 + REPLAY_GUARD_MS));
        replay.heard(0, 200);
        assert!(!replay.replaying(200));
    }
}
