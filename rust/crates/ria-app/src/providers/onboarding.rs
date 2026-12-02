// Ria original, no Ardia source.

//! The onboarding family (issue #470): the onboarding run, saved in `onboarding.json` of the profile, so a run goes on
//! at its step with its answers after a relaunch.
//!
//! `ria_state::onboarding::apply` is still `todo!()` (slice 2.28), so this file keeps the state that the screens read
//! through their hooks: the flow (`frame::set_flow`: step, question, redo, session) and the answer drafts of the
//! layout and tabs steps (`layout::questions::set_draft`) and of the look step (`look::look_step::set_draft`), each
//! with its picked lines for the outro. A first run starts at the intro with no answer.
//!
//! A confirmed answer goes into the settings store too (`confirmAnswer`'s `updateSettings`, state/onboarding/
//! onboarding.ts:209), so the settings family (#468) saves it in the `settings` of `session.json`.

use std::cell::RefCell;
use std::fmt::Debug;
use std::path::PathBuf;
use std::rc::Rc;

use ria_host_mac::launch::app_data::AppData;
use ria_state::onboarding::OnboardingStep;
use ria_state::settings::Settings;
use ria_ui::onboarding::frame::{FlowSeed, OnboardingFlow, set_flow};
use ria_ui::onboarding::layout::questions::{self as layout, DraftSeed, SettingsDraft};
use ria_ui::onboarding::look::look_step::{self as look, LookDraft, LookSeed};
use ria_ui::provider::Providers;
use ria_ui::settings::form::placeholder::update_placeholder_settings;
use serde_json::{Value, json};

/// Put the saved run in place of the placeholder flow and drafts.
pub fn register(data: &AppData, _: &mut Providers) {
    let path = PathBuf::from(data.profile_dir()).join("onboarding.json");
    let doc = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let file = Rc::new(File {
        path,
        doc: RefCell::new(doc),
    });
    let flow = read_flow(&file.get("flow")).unwrap_or_else(FlowSeed::fresh);
    set_flow(Box::new(Flow {
        flow,
        file: file.clone(),
    }));

    let mut inner = DraftSeed::default();
    let all: Vec<_> = layout::LAYOUT.into_iter().chain(layout::TABS).collect();
    if let Some((draft, picked)) = read_answers(&file.get("layout"), &all) {
        inner.change(&|s| *s = draft.clone());
        picked
            .into_iter()
            .for_each(|(id, lines)| inner.confirm(id, lines));
    }
    layout::set_draft(Box::new(Layout {
        inner,
        file: file.clone(),
    }));

    let mut inner = LookSeed::default();
    if let Some((draft, picked)) = read_answers(&file.get("look"), &look::LOOK) {
        inner.change(&|s| *s = draft.clone());
        picked
            .into_iter()
            .for_each(|(id, lines)| inner.confirm(id, lines));
    }
    look::set_draft(Box::new(Look { inner, file }));
}

/// `onboarding.json`: one key for the flow and one for each draft.
struct File {
    path: PathBuf,
    doc: RefCell<Value>,
}

impl File {
    fn get(&self, key: &str) -> Value {
        self.doc.borrow()[key].clone()
    }

    fn put(&self, key: &str, value: Value) {
        self.doc.borrow_mut()[key] = value;
        let text = self.doc.borrow().to_string();
        // Write a new file and rename it, so a crash never leaves half a file.
        let next = self.path.with_extension("json.new");
        if let Err(error) =
            std::fs::write(&next, text).and_then(|()| std::fs::rename(&next, &self.path))
        {
            eprintln!("[ria] could not save onboarding.json: {error}");
        }
    }
}

fn read_flow(value: &Value) -> Option<FlowSeed> {
    Some(FlowSeed {
        step: serde_json::from_value(value["step"].clone()).ok()?,
        sub: serde_json::from_value(value["sub"].clone()).ok()?,
        redo: serde_json::from_value(value["redo"].clone()).ok()?,
        session: serde_json::from_value(value["session"].clone()).ok()?,
        picked: serde_json::from_value(value["picked"].clone()).ok()?,
    })
}

/// The draft and the picked lines of a step. A question is saved by its name (`Tabs`, `Color`, ...).
fn answers<Q: Debug>(draft: &Settings, picked: Vec<(Q, Vec<String>)>) -> Value {
    let picked: Vec<Value> = picked
        .into_iter()
        .map(|(id, lines)| json!([format!("{id:?}"), lines]))
        .collect();
    json!({"draft": draft, "picked": picked})
}

/// The draft of a step and the picked lines of each question.
type Answers<Q> = (Settings, Vec<(Q, Vec<String>)>);

fn read_answers<Q: Debug + Copy>(value: &Value, questions: &[Q]) -> Option<Answers<Q>> {
    let draft = serde_json::from_value(value["draft"].clone()).ok()?;
    let picked: Vec<(String, Vec<String>)> =
        serde_json::from_value(value["picked"].clone()).ok()?;
    let picked = picked
        .into_iter()
        .filter_map(|(name, lines)| {
            let id = questions.iter().find(|q| format!("{q:?}") == name)?;
            Some((*id, lines))
        })
        .collect();
    Some((draft, picked))
}

struct Flow {
    flow: FlowSeed,
    file: Rc<File>,
}

impl Flow {
    fn change<R>(&mut self, f: impl FnOnce(&mut FlowSeed) -> R) -> R {
        let result = f(&mut self.flow);
        let flow = &self.flow;
        self.file.put(
            "flow",
            json!({
                "step": flow.step,
                "sub": flow.sub,
                "redo": flow.redo,
                "session": flow.session,
                "picked": flow.picked,
            }),
        );
        result
    }
}

impl OnboardingFlow for Flow {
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

/// The draft of the layout and tabs steps.
struct Layout {
    inner: DraftSeed,
    file: Rc<File>,
}

impl Layout {
    fn save(&self) {
        let value = answers(self.inner.settings(), self.inner.picked());
        self.file.put("layout", value);
    }
}

impl SettingsDraft for Layout {
    fn settings(&self) -> &Settings {
        self.inner.settings()
    }
    fn change(&mut self, patch: &dyn Fn(&mut Settings)) {
        self.inner.change(patch);
        self.save();
    }
    fn revert(&mut self, ids: &[layout::QuestionId]) {
        self.inner.revert(ids);
        self.save();
    }
    fn confirm(&mut self, id: layout::QuestionId, picked: Vec<String>) {
        self.inner.confirm(id, picked);
        let draft = self.inner.settings();
        update_placeholder_settings(|s| layout::copy_keys(id, draft, s));
        self.save();
    }
    fn picked(&self) -> Vec<(layout::QuestionId, Vec<String>)> {
        self.inner.picked()
    }
    fn preset(&self) -> layout::Preset {
        self.inner.preset()
    }
}

/// The draft of the look step.
struct Look {
    inner: LookSeed,
    file: Rc<File>,
}

impl Look {
    fn save(&self) {
        let value = answers(self.inner.settings(), self.inner.picked());
        self.file.put("look", value);
    }
}

impl LookDraft for Look {
    fn settings(&self) -> &Settings {
        self.inner.settings()
    }
    fn change(&mut self, patch: &dyn Fn(&mut Settings)) {
        self.inner.change(patch);
        self.save();
    }
    fn revert(&mut self, ids: &[look::QuestionId]) {
        self.inner.revert(ids);
        self.save();
    }
    fn confirm(&mut self, id: look::QuestionId, picked: Vec<String>) {
        self.inner.confirm(id, picked);
        let draft = self.inner.settings();
        update_placeholder_settings(|s| look::copy_keys(id, draft, s));
        self.save();
    }
    fn picked(&self) -> Vec<(look::QuestionId, Vec<String>)> {
        self.inner.picked()
    }
    // shortcut: no screen sets the app icon yet, so it is not saved; save it when a screen calls `set_app_icon`.
    fn app_icon(&self) -> Option<&'static str> {
        self.inner.app_icon()
    }
    fn set_app_icon(&mut self, id: &'static str) {
        self.inner.set_app_icon(id);
    }
}
