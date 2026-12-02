// Ria original, no Ardia source.
//! The `outro` step of the onboarding. [`outro_step`] ports `components/onboarding/OutroStep.tsx`, the step at the
//! end of the app's onboarding. [`setup_code_outro`] ports `SetupCodeOutro.tsx`, which Ardia's web demo shows there.
//! `RIA_OPEN=onboarding-outro` and `RIA_OPEN=onboarding-setup-code-outro` open them in the onboarding card.

pub mod outro_step;
pub mod setup_code_outro;

use std::cell::Cell;

use ria_state::onboarding::OnboardingStep;
use rune::{Cx, El};

use super::frame::parts::close;
use super::frame::with_flow;
use crate::host::Host;
use crate::route::Route;

thread_local! {
    /// Whether the frame is drawing the step for the route, so the step inside it draws itself.
    static IN_FRAME: Cell<bool> = const { Cell::new(false) };
    /// Whether the route moved the flow to `outro`.
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

/// The step inside the onboarding card. In the flow it is `OutroStep`, as Ria is not the web demo
/// (OnboardingOverlay.tsx:102). `Route::OnboardingOutro` and `Route::OnboardingSetupCodeOutro` draw the card around
/// their step, at `outro`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let overlays = &state.ui().overlays;
    let code = overlays.contains(&Route::OnboardingSetupCodeOutro);
    let by_route = (code || overlays.contains(&Route::OnboardingOutro))
        && !overlays.contains(&Route::Onboarding);
    if !by_route || IN_FRAME.get() {
        return if code {
            setup_code_outro::view(state, cx)
        } else {
            outro_step::view(state, cx)
        };
    }
    if !STARTED.replace(true) {
        with_flow(|f| f.go_to(OnboardingStep::Outro));
    }
    IN_FRAME.set(true);
    let frame = super::frame::view(state, cx);
    IN_FRAME.set(false);
    frame
}

/// `finishOnboarding` (onboarding.ts:349-359): the overlay closes, with the route that opened the step. With `tour`,
/// the tool tour opens after it (`tourAfter`).
fn finish<S: Host>(s: &mut S, tour: bool) {
    close(s);
    let ui = s.ui_mut();
    if matches!(
        ui.overlays.last(),
        Some(Route::OnboardingOutro | Route::OnboardingSetupCodeOutro)
    ) {
        ui.dismiss();
    }
    if tour {
        ui.open(Route::ToolTour);
    }
}
