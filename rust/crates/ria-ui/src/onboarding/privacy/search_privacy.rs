// Ported from ardia apps/browser/src/components/onboarding/PrivacyStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SearchPrivacyStep` (PrivacyStep.tsx:23-67): the search engine question at question 0 and the crash-report
//! question at question 1, each a `Page` with a live mock window, Continue and Skip.
//!
//! Changes from Ardia:
//! - The engines, the stored engine, the sharing switch and the receipt lines come from
//!   [`super::PrivacyChoices`], placeholder data until the stores of `state/settings` and `state/telemetry` land.
//! - The engine draft, `extras.share` and the picked lines live in this module per onboarding session, as the
//!   onboarding store is not ported yet; [`recorded_answers`] gives what Continue recorded.
//! - `stethoscope` is not in Ria's symbol set, so the crash row uses `hammer`.
//! - The copy says Ria.

use std::cell::RefCell;
use std::rc::Rc;

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{Cx, El, row};

use super::receipt;
use super::{Engine, with_choices};
use crate::host::Host;
use crate::onboarding::frame::choice_list::mock_focus;
use crate::onboarding::frame::glass_backing::site_ring;
use crate::onboarding::frame::option_card::{Control, OptionCard};
use crate::onboarding::frame::parts::{SelectTile, close};
use crate::onboarding::frame::screen::{mock_panel, screen_settings};
use crate::onboarding::frame::site_logo::site_logo;
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::with_flow;
use crate::route::Route;
use crate::ui::theme::{space, use_theme};

/// The product name in the copy.
const APP: &str = "Ria";
/// `ENGINES` (PrivacyStep.tsx:21): the engines that the question lists, by id.
const ENGINES: [&str; 7] = [
    "google",
    "duckduckgo",
    "bing",
    "kagi",
    "ecosia",
    "brave",
    "startpage",
];
/// `SHARING_COPY` as the step reads it (`state/telemetry/copy.ts:3-29`).
const TOGGLE: &str = "Share anonymous crash reports and usage stats";
const TITLE: &str = "Help us fix what breaks";
const ROW: &str = "Crashes, errors, feature counts and speed. Never your sites, typing or tabs.";
/// The symbol of the crash row (see the module note); Ardia draws `stethoscope`.
const ROW_SYMBOL: &str = "hammer";
/// `EngineTile` (PrivacyStep.tsx:69-76): the height of a tile and the size of its logo.
const TILE_HEIGHT: f32 = 64.0;
const LOGO: f32 = 18.0;
/// The crash-report question is question 1 of the step (`questionList.ts:50-53`).
const CRASH: usize = 1;
/// The key of the mock window of both questions.
const MOCK: &str = "onboarding-search-privacy-mock";

/// The step's state for one onboarding session: what `state/onboarding/onboarding` keeps for the step.
#[derive(Default)]
struct Step {
    session: Option<u32>,
    /// `draft.searchEngine`; `None` shows the stored engine.
    draft: Option<String>,
    /// `extras.share`; `None` shows the stored switch.
    share: Option<bool>,
    /// `picked` for the step, by question.
    picked: Vec<(&'static str, Vec<String>)>,
}

thread_local! {
    static STEP: RefCell<Step> = RefCell::new(Step::default());
}

fn with_step<R>(f: impl FnOnce(&mut Step) -> R) -> R {
    STEP.with_borrow_mut(f)
}

/// The lines that Continue recorded in this session, by question (`picked`).
pub fn recorded_answers() -> Vec<(&'static str, Vec<String>)> {
    with_step(|t| t.picked.clone())
}

/// Starts the state of a new session: it has no draft, no extra and no picked line.
fn mount(session: u32) {
    with_step(|t| {
        if t.session != Some(session) {
            *t = Step {
                session: Some(session),
                ..Step::default()
            };
        }
    });
}

/// `values.searchEngine` (`useScreen`): the engine picked in this run, else the stored one.
fn current_engine() -> String {
    with_step(|t| t.draft.clone()).unwrap_or_else(|| with_choices(|c| c.search_engine()))
}

/// `engines` (PrivacyStep.tsx:32): the engines of [`ENGINES`] in the order of the list, plus the current engine
/// when it is outside them.
fn engines_for(mut all: Vec<Engine>, current: &str) -> Vec<Engine> {
    all.retain(|e| ENGINES.contains(&e.id.as_str()) || e.id == current);
    all
}

/// `share !== isSharing() || !redo` (PrivacyStep.tsx:43): the switch is saved on a first run, and on a redo only
/// when it changed.
fn saves_sharing(share: bool, stored: bool, redo: bool) -> bool {
    share != stored || !redo
}

/// `confirmAnswer` (onboarding.ts:209-224): the picked lines of `question` are the ones of its last Continue.
fn record(question: &'static str, lines: Vec<String>) {
    with_step(|t| {
        t.picked.retain(|(q, _)| *q != question);
        t.picked.push((question, lines));
    });
}

/// `SearchPrivacyStep` (PrivacyStep.tsx:23-67). A missing question draws the engine question.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let (session, sub) = with_flow(|f| (f.session(), f.sub()));
    mount(session);
    if sub == CRASH {
        crash_question(cx)
    } else {
        engine_question(cx)
    }
}

/// The engine question (PrivacyStep.tsx:50-66).
fn engine_question<S: Host>(cx: &mut Cx<S>) -> El {
    let current = current_engine();
    let all = with_choices(|c| c.search_engines());
    let name = all
        .iter()
        .find(|e| e.id == current)
        .map_or_else(|| "your engine".to_owned(), |e| e.name.clone());
    let engines = engines_for(all, &current);
    let group = row()
        .w_full()
        .flex_wrap()
        .gap(space::M)
        .role("radiogroup")
        .label("Search engine")
        .children(engines.iter().map(|e| engine_tile::<S>(e, &current)));
    let mock = screen_settings(|s| s.search_engine = current.clone());
    let preview = mock_panel(cx, MOCK, &mock, mock_focus(), None);
    let line = format!("Search with {name}");
    let mut actions = StepActions::<S>::new(move |s: &mut S| {
        with_choices(|c| c.set_search_engine(&current));
        record("engine", vec![line.clone()]);
        next(s);
    });
    actions.on_skip = Some(Rc::new(skip::<S>));
    let mut layout = StepLayout::new("Search with what?", group, actions.build(), preview);
    layout.subtitle = Some("For anything that isn't a website.".to_owned());
    layout.page_key = Some("engine".into());
    layout.build(cx)
}

/// `EngineTile` (PrivacyStep.tsx:69-76): a radio tile with the logo of its engine. A press drafts the engine
/// (`setOnboardingDraft`, onboarding.ts:161-163).
fn engine_tile<S: Host>(engine: &Engine, current: &str) -> El {
    let url = format!("https://{}", engine.host);
    let selected = engine.id == current;
    let mut tile = SelectTile::new(
        format!("privacy-engine-{}", engine.id),
        engine.name.clone(),
        TILE_HEIGHT,
    );
    tile.selected = selected;
    tile.ring = site_ring(&url, use_theme().dark, selected);
    let id = engine.id.clone();
    tile.build::<S>(
        move |_| site_logo(&url, LOGO),
        move |_: &mut S| with_step(|t| t.draft = Some(id.clone())),
    )
}

/// The crash-report question (PrivacyStep.tsx:34-49).
fn crash_question<S: Host>(cx: &mut Cx<S>) -> El {
    let share = with_step(|t| t.share).unwrap_or_else(|| with_choices(|c| c.sharing()));
    let lines = with_choices(|c| c.receipt_lines(share));
    let mock = screen_settings(|s| s.search_engine = current_engine());
    let preview = mock_panel(cx, MOCK, &mock, None, Some(receipt::view(lines, share)));
    let picked = if share {
        vec!["Sharing crash reports".to_owned()]
    } else {
        Vec::new()
    };
    let mut actions = StepActions::<S>::new(move |s: &mut S| {
        let stored = with_choices(|c| c.sharing());
        if saves_sharing(share, stored, with_flow(|f| f.redo())) {
            with_choices(|c| c.set_sharing(share));
        }
        record("crash", picked.clone());
        next(s);
    });
    actions.on_skip = Some(Rc::new(skip::<S>));
    let mut layout = StepLayout::new(TITLE, crash_row::<S>(share), actions.build(), preview);
    layout.subtitle = Some(format!(
        "Off unless you turn it on; change it any time in Settings › Privacy & Security. Either way, {APP} sends one \
         anonymous “opened today” count a day, with its version and {} version and no persistent ID.",
        PLATFORM_TERMS.os
    ));
    layout.page_key = Some("crash".into());
    layout.build(cx)
}

/// The check row of the crash-report question (PrivacyStep.tsx:47). A press flips `extras.share`
/// (`setOnboardingExtras`, onboarding.ts:165-167).
fn crash_row<S: Host>(share: bool) -> El {
    let mut card = OptionCard::<S>::new("privacy-share", TOGGLE, Control::Check);
    card.subtitle = Some(ROW.to_owned());
    card.icon = Some(ROW_SYMBOL.to_owned());
    card.selected = share;
    card.build(move |_, _| with_step(|t| t.share = Some(!share)))
}

/// `nextStep` (onboarding.ts:129-135) after an answer; the end of the flow closes the onboarding.
fn next<S: Host>(s: &mut S) {
    if !with_flow(|f| f.next()) {
        close_step(s);
    }
}

/// `skipStep` (onboarding.ts:231-245): the engine draft goes when the flow skips from the engine question.
fn skip<S: Host>(s: &mut S) {
    if with_flow(|f| f.sub()) != CRASH {
        with_step(|t| t.draft = None);
    }
    if !with_flow(|f| f.skip()) {
        close_step(s);
    }
}

/// Closes the onboarding, or the route that opened the step.
fn close_step<S: Host>(s: &mut S) {
    close(s);
    let ui = s.ui_mut();
    if ui.overlays.last() == Some(&Route::OnboardingPrivacy) {
        ui.dismiss();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::onboarding::privacy::{PrivacyChoices, Seed};

    #[test]
    fn the_question_lists_the_seven_engines_and_the_stored_one_outside_them() {
        let all = Seed::new("perplexity", false).search_engines();
        let ids = |current: &str| -> Vec<String> {
            engines_for(all.clone(), current)
                .into_iter()
                .map(|e| e.id)
                .collect()
        };
        assert_eq!(
            ids("google"),
            [
                "google",
                "bing",
                "duckduckgo",
                "ecosia",
                "brave",
                "kagi",
                "startpage",
            ]
        );
        assert_eq!(
            ids("perplexity"),
            [
                "google",
                "bing",
                "duckduckgo",
                "perplexity",
                "ecosia",
                "brave",
                "kagi",
                "startpage",
            ],
            "the stored engine outside the list comes where the list has it"
        );
        assert_eq!(
            ids("custom"),
            ids("kagi"),
            "an engine the list does not know adds no tile"
        );
    }

    #[test]
    fn sharing_is_saved_on_a_first_run_and_on_a_redo_only_when_it_changed() {
        assert!(
            saves_sharing(false, false, false),
            "a first run decides the switch"
        );
        assert!(saves_sharing(true, true, false));
        assert!(!saves_sharing(false, false, true), "a redo changes nothing");
        assert!(!saves_sharing(true, true, true));
        assert!(saves_sharing(true, false, true));
        assert!(saves_sharing(false, true, true));
    }

    #[test]
    fn a_second_continue_replaces_the_picked_lines_of_its_question() {
        let none: Vec<String> = Vec::new();
        record("engine", vec!["Search with Google".to_owned()]);
        record("crash", none.clone());
        record("engine", vec!["Search with Kagi".to_owned()]);
        assert_eq!(
            recorded_answers(),
            [
                ("crash", none),
                ("engine", vec!["Search with Kagi".to_owned()]),
            ]
        );
    }
}
