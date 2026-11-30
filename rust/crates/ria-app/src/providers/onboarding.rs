// Ria original, no Ardia source.

//! The onboarding family (issue #470): the flow of the onboarding screens, saved in `onboarding.json` of the profile,
//! so a run goes on at its step with its answers after a relaunch.
//!
//! `ria_state::onboarding::apply` is still `todo!()` (slice 2.28), so this file keeps the flow itself: the step, the
//! question, the redo flag, the session and the picked answers that `ria_ui::onboarding::frame::OnboardingFlow` reads.
//! A first run starts at the intro with no answer.

use std::path::PathBuf;

use ria_host_mac::launch::app_data::AppData;
use ria_state::onboarding::OnboardingStep;
use ria_ui::onboarding::frame::{FlowSeed, OnboardingFlow, set_flow};
use ria_ui::provider::Providers;
use serde_json::{Value, json};

/// Put the saved flow in place of the placeholder flow.
pub fn register(data: &AppData, _: &mut Providers) {
    let path = PathBuf::from(data.profile_dir()).join("onboarding.json");
    let flow = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|value| read(&value))
        .unwrap_or_else(FlowSeed::fresh);
    set_flow(Box::new(Saved { flow, path }));
}

fn read(value: &Value) -> Option<FlowSeed> {
    Some(FlowSeed {
        step: serde_json::from_value(value["step"].clone()).ok()?,
        sub: serde_json::from_value(value["sub"].clone()).ok()?,
        redo: serde_json::from_value(value["redo"].clone()).ok()?,
        session: serde_json::from_value(value["session"].clone()).ok()?,
        picked: serde_json::from_value(value["picked"].clone()).ok()?,
    })
}

/// The flow and its file: each change writes the file.
struct Saved {
    flow: FlowSeed,
    path: PathBuf,
}

impl Saved {
    fn save(&self) {
        let flow = &self.flow;
        let text = json!({
            "step": flow.step,
            "sub": flow.sub,
            "redo": flow.redo,
            "session": flow.session,
            "picked": flow.picked,
        })
        .to_string();
        // Write a new file and rename it, so a crash never leaves half a file.
        let next = self.path.with_extension("json.new");
        if let Err(error) =
            std::fs::write(&next, text).and_then(|()| std::fs::rename(&next, &self.path))
        {
            eprintln!("[ria] could not save onboarding.json: {error}");
        }
    }

    fn change<R>(&mut self, f: impl FnOnce(&mut FlowSeed) -> R) -> R {
        let result = f(&mut self.flow);
        self.save();
        result
    }
}

impl OnboardingFlow for Saved {
    fn step(&self) -> OnboardingStep {
        self.flow.step()
    }
    fn sub(&self) -> usize {
        self.flow.sub()
    }
    fn active_steps(&self) -> Vec<OnboardingStep> {
        self.flow.active_steps()
    }
    fn questions(&self, step: OnboardingStep) -> usize {
        self.flow.questions(step)
    }
    fn redo(&self) -> bool {
        self.flow.redo()
    }
    fn picked(&self, step: OnboardingStep, question: usize) -> Option<usize> {
        self.flow.picked(step, question)
    }
    fn pick(&mut self, step: OnboardingStep, question: usize, option: usize) {
        self.change(|f| f.pick(step, question, option));
    }
    fn session(&self) -> u32 {
        self.flow.session()
    }
    fn go_to(&mut self, step: OnboardingStep) {
        self.change(|f| f.go_to(step));
    }
    fn next(&mut self) -> bool {
        self.change(FlowSeed::next)
    }
    fn back(&mut self) {
        self.change(FlowSeed::back);
    }
    fn skip(&mut self) -> bool {
        self.change(FlowSeed::skip)
    }
    fn cancel(&mut self) {
        self.change(FlowSeed::cancel);
    }
    fn reset(&mut self) {
        self.change(FlowSeed::reset);
    }
}
