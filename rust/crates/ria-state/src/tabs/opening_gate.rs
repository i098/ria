// Ported from ardia apps/browser/src/state/tabs/openingGate.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The opening gate: an automation hook that may change or cancel a URL before a tab opens it.
//!
//! Changes from Ardia:
//! - Ria has no automation that installs a gate (`setOpeningGate`), so `gate` is always `null` and `gateOpening`
//!   always answers at once with no verdict. The promise path, the hold map and `settleOpening` with a pending verdict
//!   are not ported; the tabs sub-PR 3 (`openingGate`) ports them with the automation gate.

/// `isGatedUrl`.
pub fn is_gated_url(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// `OpeningVerdict`: `{ url }`, `{ cancel: true }` or `null`.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Url(String),
    Cancel,
}

/// `gateOpening` with no gate installed: `{ verdict: null }`.
pub fn gate_opening(_url: &str, key: Option<&str>) -> Option<Verdict> {
    if let Some(key) = key {
        cancel_opening(key);
    }
    None
}

/// `cancelOpening`: with no gate there is no hold to cancel.
pub fn cancel_opening(_key: &str) {}

#[cfg(test)]
mod tests {
    #[test]
    fn gates_only_web_urls() {
        assert!(super::is_gated_url("HTTPS://a.test/"));
        assert!(super::is_gated_url("http://a"));
        assert!(!super::is_gated_url("ardia://settings"));
        assert!(!super::is_gated_url("http:/x"));
    }
}
