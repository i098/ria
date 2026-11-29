// Ported from ardia apps/browser/src/components/onboarding/PrivacyStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The `searchPrivacy` step of the onboarding (`components/onboarding/PrivacyStep.tsx`): the search engine question
//! and the crash-report question. [`search_privacy`] is the port and [`receipt`] draws the receipt of the
//! crash-report question. This module opens the step from `RIA_OPEN=onboarding-privacy` and holds the data that the
//! step reads.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). [`PrivacyChoices`] is what the
//!   step reads from `state/settings/settings.ts` (`searchEngines`, `searchEngine`) and `state/telemetry/client`
//!   (`isSharing`, `setSharing`); [`Seed`] is its one implementation until a store slice calls [`set_choices`].

pub mod receipt;
pub mod search_privacy;

use std::cell::{Cell, RefCell};

use ria_state::onboarding::OnboardingStep;
use rune::{Cx, El};

use self::receipt::Receipt;
use super::frame::with_flow;
use crate::host::Host;
use crate::route::Route;

/// A search engine as the step lists it (`SearchEngine`, packages/core/src/engines.ts:3-11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine {
    pub id: String,
    pub name: String,
    /// The host of the engine's site (`engineHost`), where its icon comes from.
    pub host: String,
}

/// The engines, the stored engine and the sharing switch, as this step reads them from `state/settings/settings.ts`
/// and `state/telemetry/client`.
pub trait PrivacyChoices {
    /// `searchEngines(settings)`: every engine, the built-in ones first.
    fn search_engines(&self) -> Vec<Engine>;
    /// `settings.searchEngine`.
    fn search_engine(&self) -> String;
    /// `updateSettings({ searchEngine: id })`: the answer of the engine question.
    fn set_search_engine(&mut self, id: &str);
    /// `isSharing()`.
    fn sharing(&self) -> bool;
    /// `setSharing(on)`.
    fn set_sharing(&mut self, on: bool);
    /// The lines of the receipt while sharing is on or off.
    fn receipt_lines(&self, sharing: bool) -> Receipt;
}

/// The placeholder: Ardia's built-in engines, Google stored, sharing off, and the receipt lines of `PrivacyStep.tsx`.
/// shortcut: sample data; the stores of `state/settings` and `state/telemetry` call [`set_choices`] when they land.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seed {
    search_engine: String,
    sharing: bool,
}

/// `BUILT_IN_ENGINES` (packages/core/src/engines.ts:26-87) as `(id, name, engineHost)`.
const BUILT_IN_ENGINES: [(&str, &str, &str); 12] = [
    ("google", "Google", "google.com"),
    ("bing", "Bing", "bing.com"),
    ("duckduckgo", "DuckDuckGo", "duckduckgo.com"),
    ("perplexity", "Perplexity", "perplexity.ai"),
    ("chatgpt", "ChatGPT", "chatgpt.com"),
    ("ecosia", "Ecosia", "ecosia.org"),
    ("brave", "Brave Search", "search.brave.com"),
    ("kagi", "Kagi", "kagi.com"),
    ("startpage", "Startpage", "startpage.com"),
    ("yahoo", "Yahoo", "search.yahoo.com"),
    ("baidu", "Baidu", "baidu.com"),
    ("yandex", "Yandex", "yandex.com"),
];

impl Seed {
    fn new(search_engine: &str, sharing: bool) -> Seed {
        Seed {
            search_engine: search_engine.to_owned(),
            sharing,
        }
    }
}

impl Default for Seed {
    fn default() -> Seed {
        // shortcut: `RIA_ONBOARDING_PRIVACY` names the stored engine (any id, as `kagi`, or `perplexity`, which is
        //   outside the step's list) or `sharing` (sharing on, Google), so the proof can show each state. Drop it
        //   when the stores land.
        let sample = std::env::var("RIA_ONBOARDING_PRIVACY").unwrap_or_default();
        let sharing = sample == "sharing";
        let id = if sample.is_empty() || sharing {
            "google"
        } else {
            sample.as_str()
        };
        Seed::new(id, sharing)
    }
}

impl PrivacyChoices for Seed {
    fn search_engines(&self) -> Vec<Engine> {
        BUILT_IN_ENGINES
            .iter()
            .map(|&(id, name, host)| Engine {
                id: id.to_owned(),
                name: name.to_owned(),
                host: host.to_owned(),
            })
            .collect()
    }
    fn search_engine(&self) -> String {
        self.search_engine.clone()
    }
    fn set_search_engine(&mut self, id: &str) {
        self.search_engine = id.to_owned();
    }
    fn sharing(&self) -> bool {
        self.sharing
    }
    fn set_sharing(&mut self, on: bool) {
        self.sharing = on;
    }
    fn receipt_lines(&self, sharing: bool) -> Receipt {
        if sharing {
            receipt::SHARING_ON
        } else {
            receipt::SHARING_OFF
        }
    }
}

thread_local! {
    static CHOICES: RefCell<Box<dyn PrivacyChoices>> = RefCell::new(Box::new(Seed::default()));
}

/// Runs `f` on the choices of this thread.
pub fn with_choices<R>(f: impl FnOnce(&mut dyn PrivacyChoices) -> R) -> R {
    CHOICES.with_borrow_mut(|c| f(c.as_mut()))
}

/// Replaces the choices: the store slices of `state/settings` and `state/telemetry` call it.
pub fn set_choices(choices: Box<dyn PrivacyChoices>) {
    CHOICES.with_borrow_mut(|c| *c = choices);
}

thread_local! {
    /// Whether the frame is drawing the step for the route, so the step inside it draws itself.
    static IN_FRAME: Cell<bool> = const { Cell::new(false) };
    /// Whether the route moved the flow to `searchPrivacy`; the flow then goes on from there.
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

/// The step inside the onboarding card. `Route::OnboardingPrivacy` draws the card around it, at `searchPrivacy`, as
/// Ardia reaches the step during onboarding.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let by_route = state.ui().overlays.contains(&Route::OnboardingPrivacy)
        && !state.ui().overlays.contains(&Route::Onboarding);
    if !by_route || IN_FRAME.get() {
        return search_privacy::view(state, cx);
    }
    if !STARTED.replace(true) {
        with_flow(|f| f.go_to(OnboardingStep::SearchPrivacy));
    }
    IN_FRAME.set(true);
    let frame = super::frame::view(state, cx);
    IN_FRAME.set(false);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seed_stores_google_with_sharing_off_and_lists_the_built_in_engines() {
        let mut seed = Seed::new("google", false);
        assert_eq!(seed.search_engine(), "google");
        assert!(!seed.sharing());
        seed.set_search_engine("kagi");
        seed.set_sharing(true);
        assert_eq!(seed.search_engine(), "kagi");
        assert!(seed.sharing());
        let ids: Vec<String> = seed.search_engines().into_iter().map(|e| e.id).collect();
        assert_eq!(
            ids,
            [
                "google",
                "bing",
                "duckduckgo",
                "perplexity",
                "chatgpt",
                "ecosia",
                "brave",
                "kagi",
                "startpage",
                "yahoo",
                "baidu",
                "yandex",
            ]
        );
    }

    #[test]
    fn the_receipt_dims_and_unmarks_the_sent_group_only_while_sharing_is_off() {
        let seed = Seed::new("google", false);
        let (off, on) = (seed.receipt_lines(false), seed.receipt_lines(true));
        assert!(off.sent.iter().all(|l| l.dimmed && l.mark == "—"));
        assert!(on.sent.iter().all(|l| !l.dimmed && l.mark == "SENT"));
        assert_eq!(off.sent[0].label, on.sent[0].label);
        for lines in [off.always, off.never, on.always, on.never] {
            assert!(lines.iter().all(|l| !l.dimmed));
        }
        assert_eq!(off.always[0].mark, "SENT");
        assert!(off.never.iter().chain(on.never).all(|l| l.mark == "NEVER"));
    }
}
