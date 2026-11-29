// Ported from ardia apps/browser/src/components/onboarding/SetupCodeStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SetupCodeLink` and `SetupCodeStep`: the link at the end of the source step's actions, the setup-code field with
//! its error, and the applied state that goes on to search and privacy or back to the layout step.
//!
//! Changes from Ardia:
//! - The code is checked by [`SetupCode`], a placeholder (captain order 2026-11-28: UI first, stores later).
//!   [`SetupCodeSeed`] takes one sample code; `applySetupCodeInOnboarding` of `state/presets/actions` replaces it.
//! - The field's text is `Ui::setup_code` of the host, as a Rune field edits a `TextEdit` of the host state.
//! - `TextInput` is Rune's single-line `text_input`: no spellcheck and no focus ring as in Ardia. Rune has no
//!   autocorrect or auto-capitalisation, so there is none to turn off.
//! - The error stays with the text it was shown for: typing changes the text, which hides it (`setError(null)`).
//! - `keyText` is not ported; the shortcuts read as on a Mac.
//! - The subtitle of the applied state names Ria.

use std::cell::RefCell;

use ria_state::onboarding::OnboardingStep;
use rune::{Cx, El, col, edit_access, el, row, text_input};

use super::setup_lines::setup_lines;
use super::source_step::with_state;
use crate::host::Host;
use crate::onboarding::frame::buttons::{back_button, primary_button, secondary_button};
use crate::onboarding::frame::choice_card::ChoiceCard;
use crate::onboarding::frame::parts::{card, colors};
use crate::onboarding::frame::step_layout::StepLayout;
use crate::onboarding::frame::tokens::onboarding_button;
use crate::onboarding::frame::with_flow;
use crate::ui::controls::{Lit, TextButton, TextLook};
use crate::ui::primitives::Text;
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{RadiusName, TypeSize, font, radius, space, use_theme, with_mono};

/// `SETUP_CODE_PREFIX` (`state/presets/setupCode.ts:7-8`).
pub const SETUP_CODE_PREFIX: &str = "ardia1-";
/// The one code that [`SetupCodeSeed`] applies.
pub const SAMPLE_CODE: &str = "ardia1-tsl.atb.cbp.dk.blue.p3-7k";
/// `CODE_FIELD_HEIGHT` (SetupCodeStep.tsx:15).
const CODE_FIELD_HEIGHT: f32 = 44.0;
/// `BRINGS` (SetupCodeStep.tsx:17).
const BRINGS: [&str; 4] = [
    "Where your tabs and address bar go",
    "What ⌘T and ⌘L open",
    "Light or dark, and your color",
    "The apps you pinned",
];

/// Applies a setup code (`applySetupCodeInOnboarding`): the lines it set up, or the error to show.
pub trait SetupCode {
    fn apply(&self, code: &str) -> Result<Vec<String>, String>;
}

/// The placeholder: [`SAMPLE_CODE`] applies, anything else fails with the error Ardia gives for it
/// (`SETUP_CODE_ERRORS`, setupCode.ts:81-87).
/// shortcut: one sample code, decode real codes when `state/presets/setupCode` lands.
pub struct SetupCodeSeed;

impl SetupCode for SetupCodeSeed {
    fn apply(&self, code: &str) -> Result<Vec<String>, String> {
        let code = code.trim();
        if code.is_empty() {
            return Err("Paste a setup code first.".to_owned());
        }
        if !code.starts_with(SETUP_CODE_PREFIX) {
            return Err(format!(
                "That doesn't look like a setup code. It starts with {SETUP_CODE_PREFIX}"
            ));
        }
        if code != SAMPLE_CODE {
            return Err(
                "That code looks cut off or mistyped. Copy it again from ardia.dev.".to_owned(),
            );
        }
        Ok([
            "Tabs in the sidebar",
            "Address in the toolbar",
            "⌘T opens the command bar",
            "Blue theme",
            "3 apps pinned",
        ]
        .map(str::to_owned)
        .to_vec())
    }
}

thread_local! {
    static SETUP_CODE: RefCell<Box<dyn SetupCode>> = RefCell::new(Box::new(SetupCodeSeed));
}

/// Runs `f` on the setup-code checker of this thread.
pub fn with_setup_code<R>(f: impl FnOnce(&dyn SetupCode) -> R) -> R {
    SETUP_CODE.with_borrow(|c| f(c.as_ref()))
}

/// Replaces the setup-code checker: the store slice of `state/presets` calls it.
pub fn set_setup_code(checker: Box<dyn SetupCode>) {
    SETUP_CODE.with_borrow_mut(|c| *c = checker);
}

/// `SetupCodeLink` (SetupCodeStep.tsx:19-26): a secondary link at the end of the action row.
pub fn setup_code_link<S: 'static>(lit: &Lit, on_press: impl Fn(&mut S) + 'static) -> El {
    let theme = use_theme();
    let link = TextButton::new("Have a setup code?")
        .look(TextLook::Link)
        .tone(theme.text_secondary)
        .label("Have a setup code from ardia.dev?")
        .build(&theme, lit, on_press);
    el().no_window_drag()
        .h(onboarding_button::HEIGHT)
        .center_y()
        .child(link)
}

/// `apply` (SetupCodeStep.tsx:33-37).
fn apply<S: Host>(s: &mut S) {
    let code = s.ui().setup_code.text.clone();
    let result = with_setup_code(|c| c.apply(&code));
    with_state(|st| match result {
        Ok(lines) => st.applied = Some(lines),
        Err(error) => st.code_error = Some((code, error)),
    });
}

/// Leaves the setup-code step for `step` (`goToStep`); the source step shows its picker when it comes back.
fn go_to(step: OnboardingStep) {
    with_state(|st| {
        st.pasting_code = false;
        st.applied = None;
        st.code_error = None;
    });
    with_flow(|f| f.go_to(step));
}

/// The step after a code applied: what it set and the way on (SetupCodeStep.tsx:55-69).
fn applied_view<S: Host>(lines: &[String], cx: &mut Cx<S>) -> El {
    let actions = vec![
        primary_button::<S>(
            "onboarding-continue",
            "Continue",
            Some("arrow.right"),
            false,
            |_| go_to(OnboardingStep::SearchPrivacy),
        ),
        secondary_button::<S>("onboarding-review", "Review Each Step", false, |_| {
            go_to(OnboardingStep::Layout)
        }),
    ];
    let mut layout = StepLayout::new(
        "You're set up",
        el(),
        actions,
        setup_lines::<S>("From your code:", lines),
    );
    layout.page_key = Some("setupCodeApplied".into());
    layout.subtitle = Some(
        "Ria now looks the way you made it on ardia.dev. Search and privacy are still yours to choose, so \
         those come next."
            .into(),
    );
    layout.build(cx)
}

/// `SetupCodeStep` (SetupCodeStep.tsx:28-93).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let (error, applied) = with_state(|st| (st.code_error.clone(), st.applied.clone()));
    if let Some(lines) = applied {
        return applied_view(&lines, cx);
    }
    let edit = &state.ui().setup_code;
    let error = error.filter(|(at, _)| *at == edit.text).map(|(_, e)| e);
    let blank = edit.text.trim().is_empty();
    let body = code_field::<S>(edit, error);
    let actions = vec![
        back_button::<S>(|_| with_state(|st| st.pasting_code = false)),
        primary_button::<S>(
            "onboarding-apply-code",
            "Apply Code",
            None,
            blank,
            apply::<S>,
        ),
    ];
    let brings: Vec<String> = BRINGS.map(str::to_owned).to_vec();
    let mut layout = StepLayout::new(
        "Have a setup code from ardia.dev?",
        body,
        actions,
        setup_lines::<S>("A code brings over:", &brings),
    );
    layout.page_key = Some("setupCode".into());
    layout.subtitle = Some(
        "Paste the code from the demo. It brings the layout, look and pinned apps you picked there.".into(),
    );
    layout.build(cx)
}

/// The code field and the hint or error under it (SetupCodeStep.tsx:72-88).
fn code_field<S: Host>(edit: &rune::TextEdit, error: Option<String>) -> El {
    let c = colors();
    let theme = use_theme();
    let input = text_input(edit, with_mono(font(TypeSize::Body)))
        .single_line()
        .key("onboarding-setup-code")
        .label("Setup code")
        .grow(1.0)
        .min_w(0.0)
        .color(c.title)
        .placeholder(format!("{SETUP_CODE_PREFIX}…"), c.steps)
        .caret(c.title, theme.roles.selection)
        .spellcheck(false)
        .autofocus()
        .no_focus_ring()
        .on_edit(edit_access(|s: &mut S| &mut s.ui_mut().setup_code))
        .on_submit(|s: &mut S, _| {
            if !s.ui().setup_code.text.trim().is_empty() {
                apply(s);
            }
        });
    let field = ChoiceCard::new(radius(RadiusName::Panel))
        .plain(true)
        .selected(error.is_some())
        .fill(c.row)
        .build(row())
        .w_full()
        .h(CODE_FIELD_HEIGHT)
        .px(space::XL)
        .center_y()
        .child(input);
    let hint = Text::new(error.clone().unwrap_or_else(|| {
        "Search, privacy and default browser stay yours to pick here.".to_owned()
    }))
    .size(TypeSize::Small)
    .color(if error.is_some() {
        c.title
    } else {
        c.row_subtitle
    })
    .line_height(prose_line_height::small())
    .build();
    col()
        .w_full()
        .gap(if card().compact() {
            space::L
        } else {
            space::XL
        })
        .child(field)
        .child(hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seed_applies_the_sample_and_names_each_failure() {
        let seed = SetupCodeSeed;
        assert_eq!(
            seed.apply(&format!("  {SAMPLE_CODE}\n")).map(|l| l.len()),
            Ok(5)
        );
        assert_eq!(seed.apply(" "), Err("Paste a setup code first.".to_owned()));
        assert!(
            seed.apply("hello")
                .unwrap_err()
                .starts_with("That doesn't look")
        );
        assert!(seed.apply("ardia1-abc").unwrap_err().contains("cut off"));
    }
}
