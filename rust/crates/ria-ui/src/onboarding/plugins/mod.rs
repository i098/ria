// Ria original, no Ardia source.
//! The `plugins` step of the onboarding (`components/onboarding/PluginsStep.tsx`). [`plugins_step`] is the port; this
//! module opens it from `RIA_OPEN=onboarding-plugins`.

pub mod plugins_step;

use std::cell::Cell;

use ria_state::onboarding::OnboardingStep;
use rune::{Cx, El};

use super::frame::with_flow;
use crate::host::Host;
use crate::route::Route;

thread_local! {
    /// Whether the frame is drawing the step for the route, so the step inside it draws itself.
    static IN_FRAME: Cell<bool> = const { Cell::new(false) };
    /// Whether the route moved the flow to `plugins`; the flow then goes on from there.
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

/// The step inside the onboarding card. `Route::OnboardingPlugins` draws the card around it, at `plugins`, as Ardia
/// reaches the step during onboarding when the offer is available.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let by_route = state.ui().overlays.contains(&Route::OnboardingPlugins)
        && !state.ui().overlays.contains(&Route::Onboarding);
    if !by_route || IN_FRAME.get() {
        return plugins_step::view(state, cx);
    }
    if !STARTED.replace(true) {
        with_flow(|f| f.go_to(OnboardingStep::Plugins));
    }
    IN_FRAME.set(true);
    let frame = super::frame::view(state, cx);
    IN_FRAME.set(false);
    frame
}
