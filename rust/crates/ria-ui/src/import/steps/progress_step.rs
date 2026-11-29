// Ported from ardia apps/browser/src/components/import/steps/ProgressStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The progress step: one row for each kind being imported, with its state, and the Cancel footer.
//!
//! Changes from Ardia:
//! - The step reads the placeholder flow of `window::model`. The import store moves each kind on by itself; the
//!   fixture moves it on through [`super::advance_progress`].
//! - A row enters on Rune's transition, held by `enter_delay`: it rises 8 pt and fades on a 250 ms spring, 70 ms after
//!   the row above it (A-262). Rune's transitions take springs, not timed curves.
//! - The done check and the failed mark spring from scale 0 to 1 (A-263) on a Rune scale sequence whose easing is the
//!   `importMotion.check` spring, baked by `cssSpring`.

use std::sync::LazyLock;

use rune::{Beat, Easing, El, Sequence, Spring, SpringPair, Transition, col, el, row};

use super::rows::selectable_card;
use crate::import::window::model::{ImportFixture, KINDS, KindLook};
use crate::import::window::parts::{spacer, title};
use crate::import::window::tokens::import_layout;
use crate::import::window::tokens::import_motion::{CHECK, ROW_APPEAR, SUCCESS};
use crate::ui::controls::Push;
use crate::ui::motion::css_motion::{SPRING_STEPS, css_spring};
use crate::ui::motion::motion::SpringSpec;
use crate::ui::motion::spring;
use crate::ui::primitives::{Role, Text, spinner, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::import::{ImportStep, ImportStepProgressStatusValue as KindStatus};

/// A spring baked by `cssSpring`: its length in seconds, and its curve as `(t, progress)` stops.
struct Baked {
    secs: f64,
    points: Vec<[f32; 2]>,
}

fn bake(spec: SpringSpec) -> Baked {
    let baked = css_spring(spring(spec), SPRING_STEPS);
    let last = (baked.curve.stops.len() - 1) as f32;
    Baked {
        secs: f64::from(baked.ms) / 1000.0,
        points: baked
            .curve
            .stops
            .iter()
            .enumerate()
            .map(|(i, y)| [i as f32 / last, *y])
            .collect(),
    }
}

/// A spring from rest at `from` to 1, as two beats whose easing is the spring's curve.
fn spring_beats(from: f32, baked: &'static Baked) -> [Beat; 2] {
    [
        Beat::new(0.0).scale(from),
        Beat::new(baked.secs)
            .scale(1.0)
            .easing(Easing::Piecewise(&baked.points)),
    ]
}

static CHECK_SPRING: LazyLock<Baked> = LazyLock::new(|| bake(CHECK));
static SUCCESS_SPRING: LazyLock<Baked> = LazyLock::new(|| bake(SUCCESS.0));
static CHECK_IN: LazyLock<[Beat; 2]> = LazyLock::new(|| spring_beats(0.0, &CHECK_SPRING));
static SUCCESS_IN: LazyLock<[Beat; 2]> = LazyLock::new(|| spring_beats(SUCCESS.1, &SUCCESS_SPRING));

/// `Animated.spring(check, importMotion.check)` (ProgressStep.tsx:47-49): the mark springs in from nothing.
pub fn check_in() -> Sequence {
    Sequence::new(&*CHECK_IN)
}

/// `importMotion.success` (DoneStep.tsx:160-170): the success mark springs from 0.4 to full size (A-265).
pub fn success_in() -> Sequence {
    Sequence::new(&*SUCCESS_IN)
}

/// `rowAppear` (ProgressStep.tsx:42-57): the row rises and fades in.
fn row_appear() -> Transition {
    let spring = Spring::smooth(ROW_APPEAR.duration / 1000.0, 0.0);
    Transition::asymmetric(
        Transition::offset(0.0, ROW_APPEAR.rise).combined(Transition::opacity()),
        Transition::opacity(),
    )
    .springs(SpringPair::new(spring, spring))
}

/// The preparing line (ProgressStep.tsx:16): one profile, or the count.
pub fn preparing_line(preparing: f64) -> String {
    if preparing > 1.0 {
        format!("Preparing {preparing} profiles")
    } else {
        "Preparing your profile".to_owned()
    }
}

/// `ProgressBody` (ProgressStep.tsx:10-27).
pub fn body(flow: &ImportFixture) -> El {
    let ImportStep::Progress { status, preparing } = &flow.step else {
        return col();
    };
    let source = flow.source.as_ref().map_or("file", |s| s.name.as_str());
    let rows = KINDS
        .iter()
        .filter_map(|k| status.get(k.kind.id()).map(|s| (*k, *s)))
        .enumerate()
        .map(|(i, (k, s))| category_row(k, s, i));
    col()
        .w_full()
        .child(title(
            &format!("Importing from {source}"),
            Some(&preparing_line(preparing.0)),
            true,
        ))
        .child(
            Text::new("Hold on while we fetch your data...")
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build()
                .mb(space::L),
        )
        .child(col().w_full().gap(space::S).children(rows))
}

/// `ProgressFooter` (ProgressStep.tsx:29-36).
pub fn footer<S: 'static>() -> El {
    let theme = use_theme();
    row()
        .w_full()
        .items_center()
        .gap(space::M)
        .child(spacer())
        .child(Push::new("Cancel").build(&theme, |_: &mut S| super::cancel_import()))
}

/// `CategoryRow` (ProgressStep.tsx:38-77): the kind's icon and title, dimmed while pending; the spinner while active,
/// on the selected card; the check or the warning once it ends.
fn category_row(kind: KindLook, status: KindStatus, index: usize) -> El {
    let theme = use_theme();
    let pending = status == KindStatus::Pending;
    let active = status == KindStatus::Active;
    let tone: Role = if pending {
        |r| r.text_secondary
    } else {
        |r| r.text_primary
    };
    let mark = match status {
        KindStatus::Active => Some(spinner(16.0)),
        KindStatus::Pending => None,
        KindStatus::Done | KindStatus::Failed => {
            let done = status == KindStatus::Done;
            Some(
                el().key(format!("import-mark-{}-{done}", kind.kind.id()))
                    .size(20.0, 20.0)
                    .center()
                    .child(symbol(
                        if done {
                            "checkmark.circle.fill"
                        } else {
                            "exclamationmark.triangle.fill"
                        },
                        15.0,
                        WeightName::Regular,
                        if done { theme.success } else { theme.warning },
                    ))
                    .sequence(check_in()),
            )
        }
    };
    let body = row()
        .w_full()
        .h(import_layout::CATEGORY_ROW)
        .px(space::L)
        .items_center()
        .gap(space::L)
        .child(el().size(20.0, 20.0).center().child(symbol(
            kind.icon,
            13.0,
            WeightName::Regular,
            if pending {
                theme.text_tertiary
            } else {
                theme.icon
            },
        )))
        .child(Text::new(kind.title).tone(tone).build().grow(1.0).shrink())
        .children(mark);
    selectable_card(active, false, body)
        .key(format!("import-kind-row-{}", kind.kind.id()))
        .transition(row_appear())
        .enter_delay(index as f32 * ROW_APPEAR.stagger / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_spring_from_their_start_scale_to_full_size() {
        assert_eq!(CHECK_IN[0].scale, 0.0);
        assert_eq!(SUCCESS_IN[0].scale, 0.4);
        assert_eq!(SUCCESS_IN[1].scale, 1.0);
        assert!(SUCCESS_IN[1].at > 0.0);
        assert_eq!(preparing_line(1.0), "Preparing your profile");
        assert_eq!(preparing_line(3.0), "Preparing 3 profiles");
    }
}
