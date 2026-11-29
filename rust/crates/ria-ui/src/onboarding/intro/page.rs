// Ported from ardia apps/browser/src/components/onboarding/introPage.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `meadowIntroFor`: what the live Meadow scene needs to draw the intro itself, built from the intro's own cues,
//! words, colours and tokens, so the scene and the fallback in `intro.rs` time and say the same things.
//!
//! Changes from Ardia:
//! - The type styles are Rune `TextStyle`s, not `textOf` objects; the face and sizes still come from the active look.
//! - A curve is [`Stops`] (`cssMotion.ts` `linear()` as numbers), and the start time is an [`Instant`].
//! - `MeadowIntro` (`packages/shaders/src/index.tsx:95-106`) is declared here, as the shader package is not ported.

use std::time::Instant;

use rune::{Color, TextStyle};

use super::copy::{intro_copy, intro_look, intro_mute};
use super::cues::{EXIT, INTRO_CUES, LETTER, TAGLINE, WORDMARK, ms};
use crate::onboarding::frame::tokens::{
    OnboardingColors, onboarding_button, onboarding_motion, onboarding_type,
};
use crate::ui::motion::css_motion::{
    CURVE_STEPS, SPRING_STEPS, Stops, css_easing, css_spring, time_to_reach,
};
use crate::ui::motion::motion::Ease;
use crate::ui::motion::{curve, spring, springs};
use crate::ui::theme::look::{font, weight};
use crate::ui::theme::{TypeSize, WeightName, space};

/// `MeadowMotion`: one timed part, in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct MeadowMotion {
    pub delay: u32,
    pub duration: u32,
    pub easing: Stops,
}

/// The press feedback the scene draws on its buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct MeadowPress {
    pub scale: f32,
    pub circle_scale: f32,
    pub duration: u32,
    pub easing: Stops,
}

/// The timeline of the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct MeadowTimeline {
    pub icon: MeadowMotion,
    pub letters: Vec<MeadowMotion>,
    pub tagline: MeadowMotion,
    pub exit: MeadowMotion,
    pub skip: MeadowMotion,
    /// How long the exit and the skip hold the curtain opaque, in milliseconds.
    pub holds: (u32, u32),
    pub press: MeadowPress,
}

/// The palette roles of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeadowColors {
    pub background: Color,
    pub button_border: Color,
    pub button_text: Color,
    pub button_hover: Color,
}

/// The sizes of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeadowLayout {
    pub gap: f32,
    pub icon: f32,
    pub inset: f32,
    pub button: f32,
    pub button_pad: f32,
    pub icon_from: f32,
    pub icon_opaque: f32,
    pub letter_rise: f32,
    pub tagline_rise: f32,
    pub exit_scale: f32,
    pub exit_hold: f32,
}

/// The words and glyphs of the mute button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeadowMute {
    pub mute: &'static str,
    pub unmute: &'static str,
    pub muted_icon: &'static str,
    pub playing_icon: &'static str,
    pub icon_size: f32,
    pub icon_weight: WeightName,
    pub icon_box: f32,
}

/// `MeadowIntro` (`packages/shaders/src/index.tsx:95-106`).
#[derive(Clone, Debug, PartialEq)]
pub struct MeadowIntro {
    pub started_at: Instant,
    pub muted: bool,
    pub wordmark: &'static str,
    pub tagline: &'static str,
    /// The label and the hint of Skip.
    pub skip: (&'static str, &'static str),
    pub mute: MeadowMute,
    pub colors: MeadowColors,
    /// The wordmark, the tagline and the button text.
    pub type_: (TextStyle, TextStyle, TextStyle),
    pub layout: MeadowLayout,
    pub motion: MeadowTimeline,
}

fn eased(ease: Ease) -> Stops {
    css_easing(|t| ease.eval(t), CURVE_STEPS)
}

fn timed(delay: f32, duration: f32, ease: Ease) -> MeadowMotion {
    MeadowMotion {
        delay: ms(delay),
        duration: ms(duration),
        easing: eased(ease),
    }
}

/// How long a curve of `length_ms` holds the curtain: until it reaches `exitHold`.
fn hold(length_ms: f32, ease: Ease) -> u32 {
    (length_ms * time_to_reach(|t| ease.eval(t), intro_look::EXIT_HOLD)).round() as u32
}

/// `meadowIntroFor` (introPage.ts:21-58).
pub fn meadow_intro_for(
    colors: &OnboardingColors,
    muted: bool,
    started_at: Instant,
) -> MeadowIntro {
    let icon = css_spring(spring(springs::SMOOTH), SPRING_STEPS);
    let press = css_spring(spring(springs::SNAPPY), SPRING_STEPS);
    let skip = onboarding_motion::INTRO_SKIP;
    let c = &INTRO_CUES;
    MeadowIntro {
        started_at,
        muted,
        wordmark: WORDMARK,
        tagline: intro_copy::TAGLINE,
        skip: (intro_copy::SKIP, intro_copy::SKIP_HINT),
        mute: MeadowMute {
            mute: intro_copy::MUTE,
            unmute: intro_copy::UNMUTE,
            muted_icon: intro_mute::MUTED_ICON,
            playing_icon: intro_mute::PLAYING_ICON,
            icon_size: intro_mute::ICON_SIZE,
            icon_weight: intro_mute::ICON_WEIGHT,
            icon_box: intro_mute::ICON_BOX,
        },
        colors: MeadowColors {
            background: colors.background,
            button_border: colors.no_thanks_border,
            button_text: colors.no_thanks_text,
            button_hover: colors.outlined_hover,
        },
        type_: (
            onboarding_type::wordmark(),
            onboarding_type::tagline(),
            TextStyle {
                weight: weight(WeightName::Medium),
                ..font(TypeSize::Body)
            },
        ),
        layout: MeadowLayout {
            gap: space::XL,
            icon: intro_look::ICON,
            inset: intro_look::INSET,
            button: onboarding_button::HEIGHT,
            button_pad: onboarding_button::SECONDARY_PAD,
            icon_from: intro_look::ICON_FROM,
            icon_opaque: intro_look::ICON_OPAQUE,
            letter_rise: intro_look::LETTER_RISE,
            tagline_rise: intro_look::TAGLINE_RISE,
            exit_scale: intro_look::EXIT_SCALE,
            exit_hold: intro_look::EXIT_HOLD,
        },
        motion: MeadowTimeline {
            icon: MeadowMotion {
                delay: ms(c.icon),
                duration: icon.ms,
                easing: icon.curve,
            },
            letters: (0..c.letter_count)
                .map(|i| timed(c.letters + i as f32 * c.letter_step, LETTER, curve::ENTER))
                .collect(),
            tagline: timed(c.tagline, TAGLINE, curve::ENTER),
            exit: timed(c.exit, EXIT, curve::MOVE),
            skip: MeadowMotion {
                delay: 0,
                duration: skip as u32,
                easing: eased(curve::ENTER),
            },
            holds: (hold(ms(EXIT) as f32, curve::MOVE), hold(skip, curve::ENTER)),
            press: MeadowPress {
                scale: onboarding_button::PRESS_SCALE,
                circle_scale: onboarding_button::CIRCLE_PRESS_SCALE,
                duration: press.ms,
                easing: press.curve,
            },
        },
    }
}
