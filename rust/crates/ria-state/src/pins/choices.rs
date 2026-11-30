// Ported from ardia apps/browser/src/state/pins/pinChoices.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Pin choices: the time each pin, group pin or placement was chosen, as an edit-clock stamp.
//!
//! Changes from Ardia:
//! - The edit clock of `sync/editClock.ts` is the thread-local [`EDIT_CLOCK`] here, with device `""` as in Ardia.
//! - Only `markPinned` and `notePinChoices` are here; `livePinTables` and the session stamps wait for their callers.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_sync::logic::hlc::Clock;
use serde_json::Value;

/// The choice tables by profile id, then key.
pub type PinChoices = HashMap<String, HashMap<String, Value>>;

thread_local! {
    static EDIT_CLOCK: RefCell<Clock> = RefCell::new(Clock::new("", None, None));
}

/// `editStamp` (`sync/editClock.ts`), `nextPinChoice` here.
fn next_pin_choice() -> Value {
    Value::String(EDIT_CLOCK.with(|c| c.borrow_mut().tick()))
}

/// The keys that `markPinned` stamps.
#[derive(Default)]
pub struct Marks<'a> {
    pub groups: &'a [String],
    pub tabs: &'a [String],
    pub placed: &'a [String],
}

/// `markPinned`.
pub fn mark_pinned(choices: &mut PinChoices, profile_id: &str, marks: Marks) {
    let mine = choices.entry(profile_id.to_owned()).or_default();
    for key in marks.groups {
        mine.insert(format!("group:{key}"), next_pin_choice());
    }
    for key in marks.tabs {
        mine.insert(key.clone(), next_pin_choice());
    }
    for key in marks.placed {
        mine.insert(format!("place:{key}"), next_pin_choice());
    }
}

/// `notePinChoices`: the edit clock never stamps behind a saved choice.
pub fn note_pin_choices(choices: &PinChoices) {
    EDIT_CLOCK.with(|c| {
        let mut c = c.borrow_mut();
        for h in choices.values().flat_map(HashMap::values) {
            if let Some(h) = h.as_str() {
                c.observe(h);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_stamp_after_every_noted_choice() {
        let far = "zzzzzzzzz.0000.x".to_owned();
        let mut choices = PinChoices::new();
        choices.insert(
            "p".into(),
            HashMap::from([("old".into(), Value::String(far.clone()))]),
        );
        note_pin_choices(&choices);
        mark_pinned(
            &mut choices,
            "p",
            Marks {
                tabs: &["t".into()],
                placed: &["t".into()],
                ..Marks::default()
            },
        );
        let stamp = choices["p"]["t"].as_str().unwrap();
        assert!(stamp > far.as_str(), "{stamp}");
        assert!(choices["p"].contains_key("place:t"));
    }
}
