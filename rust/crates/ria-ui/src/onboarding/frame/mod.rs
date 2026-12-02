// Ria original, no Ardia source.
//! The frame of the onboarding: the overlay and its card, the step layout, the buttons and the choice widgets that
//! every step draws (`components/onboarding`), and the placeholder flow that they read.
//!
//! The flow is a placeholder (captain order 2026-11-28: UI first, stores later): [`OnboardingFlow`] is what the
//! frame reads from `state/onboarding/onboarding.ts` and `questions.ts`, and [`FlowSeed`] is its one implementation
//! until a store slice calls [`set_flow`].

pub mod buttons;
pub mod choice_card;
pub mod choice_list;
pub mod dev_reset;
pub mod glass_backing;
pub mod option_card;
pub mod overlay;
pub mod parts;
pub mod screen;
pub mod site_logo;
pub mod step_layout;
pub mod tokens;

use std::cell::RefCell;

use ria_state::onboarding::OnboardingStep;

pub use overlay::view;

/// The onboarding flow as the frame reads it (`state/onboarding/onboarding.ts`, `questions.ts`).
pub trait OnboardingFlow {
    /// The step on screen.
    fn step(&self) -> OnboardingStep;
    /// The question of the step on screen, from 0.
    fn sub(&self) -> usize;
    /// The steps of this run in order, `intro` first (`activeSteps`).
    fn active_steps(&self) -> Vec<OnboardingStep>;
    /// The number of questions of `step` (`useQuestions(step).length`).
    fn questions(&self, step: OnboardingStep) -> usize;
    /// Whether the user runs the setup again from Settings (`redo`).
    fn redo(&self) -> bool;
    /// The answer picked for a question of a step, as an option index.
    fn picked(&self, step: OnboardingStep, question: usize) -> Option<usize>;
    /// Picks an answer for a question of a step.
    fn pick(&mut self, step: OnboardingStep, question: usize, option: usize);
    /// A new number for each run, so a new run remounts the overlay (`session`).
    fn session(&self) -> u32;
    /// Shows `step` at its first question (`goToStep`).
    fn go_to(&mut self, step: OnboardingStep);
    /// The next question, or the first question of the next step. `false` when the flow is at its end.
    fn next(&mut self) -> bool;
    /// The previous question, or the last question of the previous step (`previousStep`).
    fn back(&mut self);
    /// The first question of the next step. `false` when the flow is at its end.
    fn skip(&mut self) -> bool;
    /// Ends a redo run and keeps the saved settings (`cancelOnboarding`).
    fn cancel(&mut self);
    /// Starts a new run at the first step after `intro` (`resetOnboarding`).
    fn reset(&mut self);
}

/// The placeholder flow: seven steps after `intro`, step `layout` with three questions, steps `tabs` and `look` with
/// six and step `home` with two (questionList.ts:42-58), two picked answers, no redo. The fields are public so that a
/// store can save the flow and load it again (`ria-app` providers, issue #470).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowSeed {
    pub step: OnboardingStep,
    pub sub: usize,
    pub redo: bool,
    pub session: u32,
    pub picked: Vec<(OnboardingStep, usize, usize)>,
}

const SEED_STEPS: [OnboardingStep; 8] = [
    OnboardingStep::Intro,
    OnboardingStep::Source,
    OnboardingStep::Layout,
    OnboardingStep::Tabs,
    OnboardingStep::Look,
    OnboardingStep::Pins,
    OnboardingStep::Home,
    OnboardingStep::Outro,
];

impl Default for FlowSeed {
    fn default() -> FlowSeed {
        FlowSeed {
            step: OnboardingStep::Layout,
            sub: 0,
            redo: false,
            session: 1,
            picked: vec![
                (OnboardingStep::Source, 0, 0),
                (OnboardingStep::Layout, 0, 1),
            ],
        }
    }
}

impl FlowSeed {
    /// A first run: the intro, no answer picked and no redo.
    pub fn fresh() -> FlowSeed {
        FlowSeed {
            step: OnboardingStep::Intro,
            sub: 0,
            redo: false,
            session: 1,
            picked: Vec::new(),
        }
    }

    fn index(&self) -> usize {
        SEED_STEPS.iter().position(|s| *s == self.step).unwrap_or(0)
    }
}

impl OnboardingFlow for FlowSeed {
    fn step(&self) -> OnboardingStep {
        self.step
    }
    fn sub(&self) -> usize {
        self.sub
    }
    fn active_steps(&self) -> Vec<OnboardingStep> {
        SEED_STEPS.to_vec()
    }
    fn questions(&self, step: OnboardingStep) -> usize {
        match step {
            OnboardingStep::Layout => 3,
            OnboardingStep::Tabs | OnboardingStep::Look => 6,
            OnboardingStep::Home => 2,
            _ => 1,
        }
    }
    fn redo(&self) -> bool {
        self.redo
    }
    fn picked(&self, step: OnboardingStep, question: usize) -> Option<usize> {
        self.picked
            .iter()
            .find(|(s, q, _)| *s == step && *q == question)
            .map(|(_, _, option)| *option)
    }
    fn pick(&mut self, step: OnboardingStep, question: usize, option: usize) {
        self.picked
            .retain(|(s, q, _)| !(*s == step && *q == question));
        self.picked.push((step, question, option));
    }
    fn session(&self) -> u32 {
        self.session
    }
    fn go_to(&mut self, step: OnboardingStep) {
        self.step = step;
        self.sub = 0;
    }
    fn next(&mut self) -> bool {
        if self.sub + 1 < self.questions(self.step) {
            self.sub += 1;
            return true;
        }
        self.skip()
    }
    fn back(&mut self) {
        if self.sub > 0 {
            self.sub -= 1;
            return;
        }
        let index = self.index();
        if index > 0 {
            self.step = SEED_STEPS[index - 1];
            self.sub = self.questions(self.step).saturating_sub(1);
        }
    }
    fn skip(&mut self) -> bool {
        match SEED_STEPS.get(self.index() + 1) {
            Some(next) => {
                self.go_to(*next);
                true
            }
            None => false,
        }
    }
    fn cancel(&mut self) {
        self.redo = false;
    }
    fn reset(&mut self) {
        let session = self.session + 1;
        *self = FlowSeed {
            session,
            step: OnboardingStep::Source,
            ..FlowSeed::default()
        };
    }
}

thread_local! {
    static FLOW: RefCell<Box<dyn OnboardingFlow>> = RefCell::new(Box::new(FlowSeed::default()));
}

/// Runs `f` on the flow of this thread.
pub fn with_flow<R>(f: impl FnOnce(&mut dyn OnboardingFlow) -> R) -> R {
    FLOW.with_borrow_mut(|flow| f(flow.as_mut()))
}

/// Replaces the flow: the store slice of `state/onboarding` calls it.
pub fn set_flow(flow: Box<dyn OnboardingFlow>) {
    FLOW.with_borrow_mut(|f| *f = flow);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seed_walks_the_questions_then_the_steps() {
        let mut flow = FlowSeed::default();
        assert_eq!((flow.step(), flow.sub()), (OnboardingStep::Layout, 0));
        assert_eq!(flow.picked(OnboardingStep::Layout, 0), Some(1));
        assert!(flow.next() && flow.next());
        assert_eq!(flow.sub(), 2);
        assert!(flow.next());
        assert_eq!((flow.step(), flow.sub()), (OnboardingStep::Tabs, 0));
        flow.back();
        assert_eq!((flow.step(), flow.sub()), (OnboardingStep::Layout, 2));
        flow.go_to(OnboardingStep::Pins);
        assert!(flow.next());
        assert_eq!(
            flow.step(),
            OnboardingStep::Home,
            "pins goes on to home, as in Ardia `STEPS`"
        );
        flow.go_to(OnboardingStep::Outro);
        assert!(!flow.next(), "the outro is the end");
        flow.reset();
        assert_eq!((flow.step(), flow.session()), (OnboardingStep::Source, 2));
    }
}
