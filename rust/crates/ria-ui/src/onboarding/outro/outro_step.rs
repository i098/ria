// Ported from ardia apps/browser/src/components/onboarding/OutroStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `OutroStep`: the welcome heading, three shortcut keycaps, Get Started (Done in a redo), Take the Tour, and the
//! postcard of the picked answers in the preview pane.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). [`picked_answers`] stands for
//!   `picked` of `state/onboarding/onboarding`, read in `QUESTION_ORDER`. `RIA_ONBOARDING_OUTRO` picks a sample:
//!   `empty`, `many` (ten lines, more than the postcard shows) or `redo` (a redo run); else three lines.
//! - `PostageStamp` and `PostcardPaper` (`ntp/PostageStamp.tsx`) are drawn here from the `postageStamp` tokens. The
//!   app icon is drawn with Rune shapes in the colours of `assets/app-icon.png`, as Ria has no image of it.
//! - `keyText` of Ardia returns the Mac text unchanged, so the keys are written as they show.
//! - Take the Tour opens `Route::ToolTour` as the overlay closes (`tourAfter`).

use rune::{El, TextStyle, col, el, row, text};

use super::finish;
use crate::host::Host;
use crate::ntp::page::tokens::postage_stamp;
use crate::onboarding::frame::buttons::secondary_button;
use crate::onboarding::frame::parts::colors;
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::tokens::{OnboardingColors, onboarding_type};
use crate::onboarding::frame::with_flow;
use crate::onboarding::preview_kit::tokens::hx;
use crate::ui::primitives::{KeyCap, Text, symbol};
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, capsule, font, hairline, line_height, radius, space,
    tracking, weight,
};

/// `SHORTCUTS` (OutroStep.tsx:12-16).
const SHORTCUTS: [(&str, &str); 3] = [
    ("⌘T", "Open a new tab"),
    ("⌘L", "Go anywhere from the command bar"),
    ("⌘S", "Hide the sidebar for more room"),
];
/// The postcard shows at most this many picked lines (OutroStep.tsx:50).
const SHOWN_LINES: usize = 8;
/// The size of the postcard (OutroStep.tsx:56).
const POSTCARD: (f32, f32) = (340.0, 210.0);
/// The tilt of the postcard, in degrees (OutroStep.tsx:56).
const POSTCARD_TILT: f32 = -3.0;
/// The width of the stamp column (OutroStep.tsx:83).
const STAMP_COLUMN: f32 = 96.0;
/// `WELCOME_STAMP` (OutroStep.tsx:95): the icon and ring sizes, the ring's tilt in degrees and its offset.
mod welcome_stamp {
    pub const ICON: f32 = 46.0;
    pub const RING: f32 = 44.0;
    pub const TILT: f32 = -12.0;
    pub const RING_RIGHT: f32 = 32.0;
    pub const RING_TOP: f32 = 34.0;
}
/// The greeting of a postcard with no picked line (OutroStep.tsx:78).
const GREETING: &str =
    "Glad you're here. Make yourself at home. Your tabs, bookmarks and pins are ready.";

/// The sample that `RIA_ONBOARDING_OUTRO` picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Short,
    Empty,
    Many,
    Redo,
}

/// The sample of this run, from `RIA_ONBOARDING_OUTRO`.
pub fn sample() -> Sample {
    match std::env::var("RIA_ONBOARDING_OUTRO").as_deref() {
        Ok("empty") => Sample::Empty,
        Ok("many") => Sample::Many,
        Ok("redo") => Sample::Redo,
        _ => Sample::Short,
    }
}

/// The picked lines of the sample, in question order.
const PICKED: [&str; 10] = [
    "Tabs in the sidebar",
    "Address in the sidebar",
    "Command bar in the middle",
    "⌘T opens the command bar",
    "New tabs at the top",
    "Archive tabs after a day",
    "Reopen your tabs at launch",
    "Dark appearance",
    "Plum theme",
    "3 apps pinned",
];

/// Placeholder for `QUESTION_ORDER.flatMap((q) => picked[q] ?? [])` (OutroStep.tsx:22). A store reads
/// `state/onboarding/onboarding` here later.
pub fn picked_answers(sample: Sample) -> Vec<String> {
    let count = match sample {
        Sample::Empty => 0,
        Sample::Many => PICKED.len(),
        Sample::Short | Sample::Redo => 3,
    };
    PICKED[..count].iter().map(|l| (*l).to_owned()).collect()
}

/// `OutroStep` (OutroStep.tsx:18-46).
pub fn view<S: Host>(_state: &S, cx: &mut rune::Cx<S>) -> El {
    let c = colors();
    let sample = sample();
    let redo = with_flow(|f| f.redo()) || sample == Sample::Redo;
    let mut actions = StepActions::<S>::new(|s: &mut S| finish(s, false));
    actions.icon = Some("arrow.right".into());
    actions.continue_title = if redo { "Done" } else { "Get Started" }.into();
    let mut buttons = actions.build();
    if !redo {
        buttons.push(secondary_button::<S>(
            "onboarding-tour",
            "Take the Tour",
            false,
            |s: &mut S| finish(s, true),
        ));
    }
    let shortcuts = col()
        .gap(space::ML)
        .children(SHORTCUTS.iter().map(|(keys, label)| {
            row()
                .center_y()
                .gap(space::L)
                .child(KeyCap::new(&[*keys]).build())
                .child(Text::new(*label).color(c.subtitle).build())
        }));
    let mut layout = StepLayout::new(
        "Welcome to your new\nhome on the internet",
        shortcuts,
        buttons,
        postcard(&c, &picked_answers(sample)),
    );
    layout.subtitle =
        Some("Everything you set up is saved. Change any of it later in Settings.".into());
    layout.preview_optional = true;
    layout.build(cx)
}

fn caption() -> TextStyle {
    font(TypeSize::Caption).lh(line_height(TypeSize::Caption))
}

/// `Postcard` (OutroStep.tsx:48-93): the picked lines or the greeting, a rule, and the stamp over three address
/// lines, on paper tilted by 3 degrees.
fn postcard(c: &OnboardingColors, lines: &[String]) -> El {
    let shown = &lines[..lines.len().min(SHOWN_LINES)];
    let message = if shown.is_empty() {
        text(GREETING)
            .font(font(TypeSize::Small).lh(prose_line_height::small()))
            .color(c.subtitle)
            .wrap()
            .shrink()
    } else {
        col()
            .gap(space::XS)
            .child(text("You picked:").font(caption()).color(c.subtitle))
            .children(shown.iter().map(|line| {
                row()
                    .items_start()
                    .gap(space::S)
                    .child(
                        el().size(10.0, line_height(TypeSize::Caption))
                            .center()
                            .child(symbol("checkmark", 8.0, WeightName::Bold, c.title)),
                    )
                    .child(
                        text(line.clone())
                            .font(caption())
                            .color(c.title)
                            .wrap()
                            .shrink()
                            .grow(1.0),
                    )
            }))
    };
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(space::ML)
        .pr(space::XL)
        .child(
            text("Hello!")
                .font(onboarding_type::postcard_hello())
                .color(c.title),
        )
        .child(message);
    let address = col()
        .self_stretch()
        .gap(space::L)
        .children((0..3).map(|_| el().w_full().h(1.0).fill(c.separator)));
    let stamp = col()
        .w(STAMP_COLUMN)
        .self_stretch()
        .pl(space::XL)
        .justify_between()
        .items_end()
        .child(welcome_stamp(c))
        .child(address);
    let r = radius(RadiusName::Tile);
    row()
        .w(POSTCARD.0)
        .min_h(POSTCARD.1)
        .padding(space::XL)
        .radius(r)
        .continuous_corners()
        .fill(c.card)
        .border(hairline::PANEL * 2.0, c.row_border)
        .rotate(POSTCARD_TILT.to_radians())
        .inert()
        .child(words)
        .child(
            el().w(hairline::PANEL * 2.0)
                .self_stretch()
                .fill(c.separator),
        )
        .child(stamp)
}

/// `PostageStamp` (PostageStamp.tsx:11-62) with the welcome ink (OutroStep.tsx:84): the icon in a dashed frame and
/// the tilted WELCOME ring over its corner.
fn welcome_stamp(c: &OnboardingColors) -> El {
    use welcome_stamp::{ICON, RING, RING_RIGHT, RING_TOP, TILT};
    let scale = RING / postage_stamp::DRAWN_RING;
    let badge = font(TypeSize::Badge);
    let label = TextStyle {
        size: badge.size * scale,
        weight: weight(WeightName::Bold),
        tracking: tracking::CAPS * scale,
        ..badge
    };
    let ring = el()
        .size(RING, RING)
        .radius(capsule(RING))
        .border(postage_stamp::DRAWN_STROKE * scale, c.steps)
        .center()
        .rotate(TILT.to_radians())
        .pin(None, Some(RING_TOP), Some(RING_RIGHT), None)
        .child(text("WELCOME").font(label).color(c.steps).truncate());
    el().inert()
        .child(
            el().padding(space::XS)
                .radius(radius(RadiusName::Control))
                .border(postage_stamp::FRAME_STROKE, c.row_border)
                .border_dash(3.0, 3.0)
                .child(app_icon(ICON)),
        )
        .child(ring)
}

/// The app icon (`assets/app-icon.png`) at `size`: a cream tile, the sun and two hills.
pub(super) fn app_icon(size: f32) -> El {
    // The discs are laid out on a 96 pt tile and scaled to `size`.
    let k = size / 96.0;
    let r = size * 0.225;
    let disc = |d: f32, x: f32, y: f32, h: &str| {
        el().size(d * k, d * k).radius(d * k / 2.0).fill(hx(h)).pin(
            Some(x * k),
            Some(y * k),
            None,
            None,
        )
    };
    el().size(size, size)
        .radius(r)
        .clip_rounded(r)
        .fill(hx("#F7F1E3"))
        .inert()
        .child(disc(36.0, 43.0, 22.0, "#F2B526"))
        .child(disc(96.0, -22.0, 38.0, "#7FA05A"))
        .child(disc(150.0, 6.0, 46.0, "#2C5A40"))
}
