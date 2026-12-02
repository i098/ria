// Ria original, no Ardia source.
//! The `source` step of the onboarding (`components/onboarding/SourceStep.tsx`) and its setup-code step. This module
//! opens them from `RIA_OPEN=onboarding-source` and `RIA_OPEN=onboarding-setup-code`.

pub mod browser_icons;
pub mod setup_code_step;
pub mod setup_lines;
pub mod source_step;
pub mod tiles;

use std::cell::Cell;

use ria_state::onboarding::OnboardingStep;
use rune::{Cx, El};

use super::frame::with_flow;
use crate::host::Host;
use crate::route::Route;

thread_local! {
    /// Whether the frame is drawing the step for the route, so the step inside it draws itself.
    static IN_FRAME: Cell<bool> = const { Cell::new(false) };
    /// Whether the route moved the flow to `source`; the flow then goes on from there.
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

/// The step inside the onboarding card. `Route::OnboardingSource` and `Route::OnboardingSetupCode` draw the card
/// around it, at `source`, as Ardia reaches the step during onboarding; the second shows the setup-code step.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let overlays = &state.ui().overlays;
    let code = overlays.contains(&Route::OnboardingSetupCode);
    let by_route = (code || overlays.contains(&Route::OnboardingSource))
        && !overlays.contains(&Route::Onboarding);
    if !by_route || IN_FRAME.get() {
        return source_step::view(state, cx);
    }
    if !STARTED.replace(true) {
        with_flow(|f| f.go_to(OnboardingStep::Source));
        if code {
            source_step::with_state(|st| st.pasting_code = true);
        }
    }
    IN_FRAME.set(true);
    let frame = super::frame::view(state, cx);
    IN_FRAME.set(false);
    frame
}
