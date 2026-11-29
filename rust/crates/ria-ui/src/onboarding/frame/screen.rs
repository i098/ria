// Ported from ardia apps/browser/src/components/onboarding/Screen.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The preview panels of a step: the mock window with the step's draft over the base settings, the overlay that
//! crossfades over it, and the style preview.
//!
//! Changes from Ardia:
//! - `useScreen` reads the onboarding draft over `state/settings`; until those stores land, [`screen_settings`]
//!   applies the step's draft over the sample settings of the preview window.
//! - `useAccent` is the accent of the sample profile until `state/profiles` lands.
//! - The window corner radius is the 16 pt of the kit stage until the host reports `windowCornerRadius()`.

use ria_state::settings::{Settings, SettingsInterfaceStyle};
use rune::{Anim, Cx, El, Spring, SpringPair, Transition, el};

use super::tokens::onboarding_motion;
use crate::onboarding::preview_window::exports::{
    MockWindow, PreviewId, mock_window, sample_mock_profile, sample_mock_settings, style_preview,
};
use crate::ui::motion::curve;

/// `MOCK_SIZE` (Screen.tsx:30).
pub const MOCK_SIZE: (f32, f32) = (420.0, 300.0);
/// The overlay grows from this scale as it shows (Screen.tsx:50).
const OVERLAY_FROM: f32 = 0.97;
/// `windowCornerRadius()` of the style preview.
const CORNER: f32 = 16.0;

/// `useScreen` (Screen.tsx:13-23): the base settings with the step's draft values over them.
pub fn screen_settings(draft: impl FnOnce(&mut Settings)) -> Settings {
    let mut settings = sample_mock_settings();
    draft(&mut settings);
    settings
}

/// `MOCK_OVERLAY_FADE` (Screen.tsx:31): 250 ms on `curve.enter`.
fn fade() -> Anim {
    Anim::from(curve::ENTER.tween(onboarding_motion::MOCK_OVERLAY))
}

/// `MockPanel` (Screen.tsx:34-57): the 420 × 300 pt mock window, faded out under `overlay` while it shows.
pub fn mock_panel<S: 'static>(
    cx: &mut Cx<S>,
    key: &str,
    settings: &Settings,
    focus: Option<PreviewId>,
    overlay: Option<El>,
) -> El {
    let profile = sample_mock_profile();
    let shown = overlay.is_some();
    let window = el()
        .size(MOCK_SIZE.0, MOCK_SIZE.1)
        .opacity(if shown { 0.0 } else { 1.0 })
        .opacity_motion(fade())
        .child(mock_window(
            cx,
            MockWindow {
                key,
                settings,
                profile: &profile,
                focus,
            },
        ));
    let spring = Spring::smooth(onboarding_motion::MOCK_OVERLAY / 1000.0, 0.0);
    el().center().child(window).children(overlay.map(|o| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .inert()
            .child(o)
            .transition(Transition::scale(OVERLAY_FROM).springs(SpringPair::new(spring, spring)))
    }))
}

/// `HOVERED_STYLE` (Screen.tsx:59): the style a hovered preview shows.
pub fn hovered_style(focus: Option<PreviewId>) -> Option<SettingsInterfaceStyle> {
    match focus? {
        PreviewId::StyleGlass => Some(SettingsInterfaceStyle::Glass),
        PreviewId::StyleClassic => Some(SettingsInterfaceStyle::Classic),
        _ => None,
    }
}

/// `StylePanel` (Screen.tsx:61-66).
pub fn style_panel(settings: &Settings, focus: Option<PreviewId>) -> El {
    let profile = sample_mock_profile();
    style_preview(
        settings,
        profile.accent,
        None,
        hovered_style(focus),
        profile.system_dark,
        CORNER,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_style_previews_change_the_style_on_hover() {
        assert_eq!(
            hovered_style(Some(PreviewId::StyleGlass)),
            Some(SettingsInterfaceStyle::Glass)
        );
        assert_eq!(
            hovered_style(Some(PreviewId::StyleClassic)),
            Some(SettingsInterfaceStyle::Classic)
        );
        assert_eq!(hovered_style(Some(PreviewId::TabsTop)), None);
        assert_eq!(hovered_style(None), None);
    }
}
