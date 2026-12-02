// Ported from ardia apps/browser/src/components/omnibox/claimFollowsFocus.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The focus claim of the bar field: where a platform's claims follow focus, the field claims the focus tag of its
//! window and destination when it takes the focus, and when the window expects the focus there.
//!
//! Changes from Ardia:
//! - The hook is two functions. `claimFocusTag` (`state/focus/focusClaims.ts`) is the `claim` argument, because the
//!   `focus` store is still a skeleton (`ria_state::focus`, slice 2.35).
//! - `PLATFORM_FEATURES.claimsFollowFocus` is off on the Mac, as in Ardia, so the Mac build claims nothing.

use ria_state::shared::platform_features::PLATFORM_FEATURES;

/// `FocusClaim` (`claimFollowsFocus.ts:6`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusClaim {
    pub window_id: String,
    pub destination: String,
}

/// The returned callback of `useClaimFollowsFocus` (`claimFollowsFocus.ts:20-23`): on focus, claim the tag.
pub fn claim_on_focus(claim: Option<&FocusClaim>, on_claim: impl FnOnce(&str, &str)) {
    claim_when(PLATFORM_FEATURES.claims_follow_focus, claim, on_claim);
}

/// The `onFocusExpected` listener (`claimFollowsFocus.ts:14-18`): the window `expected_in` expects the focus at
/// `expected`; a focused field of that window and destination claims it.
pub fn on_focus_expected(
    claim: Option<&FocusClaim>,
    expected_in: &str,
    expected: &str,
    focused: bool,
    on_claim: impl FnOnce(&str, &str),
) {
    let here = claim.filter(|c| focused && c.window_id == expected_in && c.destination == expected);
    claim_when(PLATFORM_FEATURES.claims_follow_focus, here, on_claim);
}

fn claim_when(follows: bool, claim: Option<&FocusClaim>, on_claim: impl FnOnce(&str, &str)) {
    if let Some(c) =
        claim.filter(|c| follows && !c.window_id.is_empty() && !c.destination.is_empty())
    {
        on_claim(&c.window_id, &c.destination);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claim_needs_the_feature_and_both_ids() {
        let claim = FocusClaim {
            window_id: "w1".into(),
            destination: "bar".into(),
        };
        let mut seen = Vec::new();
        claim_when(true, Some(&claim), |w, d| seen.push(format!("{w}/{d}")));
        claim_when(false, Some(&claim), |w, d| seen.push(format!("{w}/{d}")));
        let empty = FocusClaim {
            destination: String::new(),
            ..claim.clone()
        };
        claim_when(true, Some(&empty), |w, d| seen.push(format!("{w}/{d}")));
        assert_eq!(seen, ["w1/bar"]);
    }
}
