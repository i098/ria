// Ported from ardia apps/browser/src/components/onboarding/StepLayout.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `StepLayout`: the column of a step (progress, a scrolled title and body, the scroll-edge line, the footer and
//! the actions) beside its preview pane, or below the preview when the card is narrow. `StepActions`: Back,
//! Continue and Skip.
//!
//! Changes from Ardia:
//! - `useMoreBelow` is Rune's `on_at_bottom` (within a point, as Ardia's 1 pt): it reports once after the first layout
//!   and then on each change.
//!   An overflow while the card is roomy makes the step crowded; the line shows while content lies below.
//! - Rune draws overlay scrollers that show only while scrolling, so there is no indicator to hide.
//! - The sizes that React reads in `onLayout` are Rune's `layout_size` of keyed boxes, a frame late as `onLayout` is.

use std::rc::Rc;

use ria_state::onboarding::OnboardingStep;
use rune::{Cx, El, ScrollSpec, col, el, row};

use super::buttons::{back_button, primary_button, secondary_button};
use super::choice_card::ChoiceCard;
use super::parts::{
    CardSize, OnPress, card, colors, onboarding_card, reveal, step_progress, step_title, tag,
    with_card, with_local,
};
use super::tokens::CONTENT_WIDTH;
use super::with_flow;
use crate::host::Host;
use crate::sidebar::kit::scroll_edge::scroll_edge_line;
use crate::ui::theme::{RadiusName, radius, space, use_theme};

/// `COLUMN` (StepLayout.tsx:12).
mod column {
    use super::*;
    pub const WIDTH: f32 = CONTENT_WIDTH + space::XXXL * 2.0;
    pub const PADDING: f32 = space::XXXL;
    pub const TOP: f32 = 34.0;
}

/// `NARROW` (StepLayout.tsx:14).
mod narrow {
    use super::*;
    pub const BELOW: f32 = 600.0;
    pub const PREVIEW_SHARE: f32 = 0.3;
    pub const INSET: f32 = space::L;
    pub const PADDING: f32 = space::XXL;
}

/// `COMPACT` (StepLayout.tsx:16).
mod compact {
    use super::*;
    pub const PADDING: f32 = space::HUGE;
    pub const VERTICAL: f32 = space::XXL;
    pub const MAX_WIDTH: f32 = 720.0;
    pub const PREVIEW_MIN: f32 = 260.0;
    pub const HIDE_PREVIEW_BELOW: f32 = 900.0;
}

/// The keys of the boxes whose sizes the layout reads.
const STEP: &str = "onboarding-step";
const PREVIEW_BOX: &str = "onboarding-preview-box";
const PREVIEW_CONTENT: &str = "onboarding-preview-content";

/// `StepLayout`'s props (StepLayout.tsx:18-38).
pub struct StepLayout {
    pub title: String,
    pub subtitle: Option<String>,
    pub tag: Option<String>,
    /// A new key scrolls the body back to its top (`pageKey`).
    pub page_key: Option<String>,
    pub body: El,
    pub actions: Vec<El>,
    pub footer: Option<El>,
    pub preview: El,
    pub preview_optional: bool,
}

impl StepLayout {
    pub fn new(title: impl Into<String>, body: El, actions: Vec<El>, preview: El) -> StepLayout {
        StepLayout {
            title: title.into(),
            subtitle: None,
            tag: None,
            page_key: None,
            body,
            actions,
            footer: None,
            preview,
            preview_optional: false,
        }
    }

    /// `StepLayout` (StepLayout.tsx:18-57): the card in scope turns crowded once the body overflows.
    pub fn build<S: Host>(self, cx: &mut Cx<S>) -> El {
        let outer = card();
        let crowded = outer.crowded || with_local(|l| l.crowded);
        with_card(CardSize { crowded, ..outer }, || self.columns(cx))
    }

    /// The progress, the scrolled title and body, the scroll-edge line, the footer and the actions
    /// (StepLayout.tsx:100-150). It gives back the preview, which [`Self::columns`] places.
    fn column<S: Host>(self, compact_now: bool) -> (El, El, bool) {
        let theme = use_theme();
        let more = with_local(|l| l.more_below);
        let (heading_gap, body_gap, body_top, scroll_top, footer_top, actions_top) = if compact_now
        {
            (space::M, space::L, space::L, space::L, space::M, space::L)
        } else {
            (
                space::ML,
                space::XL,
                space::XXXL,
                space::XXL,
                space::L,
                space::XL,
            )
        };
        let heading = col()
            .gap(heading_gap)
            .child(step_title(&self.title, self.subtitle.as_deref()))
            .children(self.tag.as_deref().map(|t| row().child(tag(t))));
        let body = col().w_full().child(reveal(60.0, heading)).child(reveal(
            140.0,
            col().gap(body_gap).mt(body_top).child(self.body),
        ));
        let scroll = col()
            .key(self.page_key.unwrap_or_else(|| format!("{STEP}-scroll")))
            .grow(1.0)
            .min_h(0.0)
            .mt(scroll_top)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(body)
            .on_at_bottom(move |_: &mut S, at_bottom: bool| {
                let far = !at_bottom;
                with_local(|l| {
                    l.crowded |= far && !compact_now;
                    l.more_below = far;
                })
            });
        let line = scroll_edge_line(&theme, None).map(|l| l.opacity(if more { 1.0 } else { 0.0 }));
        let footer = self
            .footer
            .map(|f| reveal(0.0, el().pt(footer_top).child(f)));
        let actions = reveal(
            240.0,
            row()
                .center_y()
                .gap(space::ML)
                .pt(actions_top)
                .children(self.actions),
        );
        let column = col()
            .h_full()
            .child(reveal(0.0, step_progress::<S>()))
            .child(scroll)
            .children(line)
            .children(footer)
            .child(actions);
        (column, self.preview, self.preview_optional)
    }

    /// `StepColumns` (StepLayout.tsx:59-166).
    fn columns<S: Host>(self, cx: &mut Cx<S>) -> El {
        let c = colors();
        let card = card();
        let compact_now = card.compact();
        // The step fills the card (`flex: 1`), so its size is the card's; a measured row would include its overflow.
        let is_narrow = card.width < narrow::BELOW;
        let (column, preview, preview_optional) = self.column::<S>(compact_now);

        let mut pane = |preview: El| {
            ChoiceCard::new(radius(RadiusName::Sheet))
                .plain(true)
                .fill(c.preview)
                .border(Some(c.preview_border))
                .build(el())
                .clip_rounded(radius(RadiusName::Sheet))
                .center()
                .child(reveal(120.0, fitted(cx, preview)))
        };

        if is_narrow {
            let height = card.height;
            return col()
                .key(STEP)
                .grow(1.0)
                .shrink()
                .child(
                    pane(preview)
                        .h((height * narrow::PREVIEW_SHARE).round())
                        .mx(narrow::INSET)
                        .mt(narrow::INSET),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_h(0.0)
                        .padding(narrow::PADDING)
                        .child(column),
                );
        }
        let hide_preview = preview_optional
            && card.height < onboarding_card::COMPACT_BELOW
            && card.width < compact::HIDE_PREVIEW_BELOW;
        row()
            .key(STEP)
            .grow(1.0)
            .shrink()
            .h_full()
            .child(sized_column(column, card, hide_preview))
            .children((!hide_preview).then(|| {
                pane(preview)
                    .shrink()
                    .grow(1.0)
                    .mt(space::L)
                    .mb(space::L)
                    .mr(space::L)
            }))
    }
}

/// The width and padding of the column: fixed in a full card, capped beside the preview in a compact one, the whole
/// card when the preview hides (StepLayout.tsx:152-166).
fn sized_column(column: El, card: CardSize, hide_preview: bool) -> El {
    if !card.compact() {
        return column
            .w(column::WIDTH)
            .pt(column::TOP.max(card.clear_top()))
            .pb(column::PADDING)
            .px(column::PADDING);
    }
    let column = column
        .pt(compact::VERTICAL.max(card.clear_top()))
        .pb(compact::VERTICAL)
        .px(compact::PADDING);
    if hide_preview {
        column.grow(1.0)
    } else {
        column
            .w(compact::MAX_WIDTH
                .min(column::WIDTH.max(card.width - compact::PREVIEW_MIN - space::L)))
    }
}

/// The scale that fits `content` in `fit`, never above 1 (StepLayout.tsx:194).
fn fit_scale(fit: Option<[f32; 2]>, content: Option<[f32; 2]>) -> f32 {
    match (fit, content) {
        (Some([bw, bh]), Some([cw, ch])) if cw > 0.0 && ch > 0.0 => 1f32.min(bw / cw).min(bh / ch),
        _ => 1.0,
    }
}

/// `FittedPreview` (StepLayout.tsx:191-202): the preview, scaled down to fit its box and centred.
fn fitted<S: 'static>(cx: &mut Cx<S>, preview: El) -> El {
    let scale = fit_scale(cx.layout_size(PREVIEW_BOX), cx.layout_size(PREVIEW_CONTENT));
    el().key(PREVIEW_BOX).w_full().h_full().center().child(
        el().key(PREVIEW_CONTENT)
            .center()
            .scale(scale)
            .child(preview),
    )
}

/// `StepActions`' props (StepLayout.tsx:204-216).
pub struct StepActions<S> {
    pub on_continue: OnPress<S>,
    pub continue_title: String,
    pub disabled: bool,
    pub on_skip: Option<OnPress<S>>,
    pub icon: Option<String>,
}

impl<S: Host> StepActions<S> {
    pub fn new(on_continue: impl Fn(&mut S) + 'static) -> StepActions<S> {
        StepActions {
            on_continue: Rc::new(on_continue),
            continue_title: "Continue".to_owned(),
            disabled: false,
            on_skip: None,
            icon: None,
        }
    }

    /// `StepActions` (StepLayout.tsx:217-229): no Back on the first question after `intro`, Skip only with a skip.
    pub fn build(self) -> Vec<El> {
        let first = with_flow(|f| {
            let steps = f.active_steps();
            let at = steps.iter().position(|s| *s == f.step());
            at.and_then(|i| i.checked_sub(1)).map(|i| steps[i]) == Some(OnboardingStep::Intro)
                && f.sub() == 0
        });
        let on_continue = self.on_continue;
        let mut out = Vec::new();
        if !first {
            out.push(back_button::<S>(|_| with_flow(|f| f.back())));
        }
        out.push(primary_button::<S>(
            "onboarding-continue",
            &self.continue_title,
            self.icon.as_deref(),
            self.disabled,
            move |s| on_continue(s),
        ));
        if let Some(skip) = self.on_skip {
            out.push(secondary_button::<S>(
                "onboarding-skip",
                "Skip",
                false,
                move |s| skip(s),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_scales_down_to_its_box_and_never_up() {
        assert_eq!(fit_scale(Some([210.0, 300.0]), Some([420.0, 300.0])), 0.5);
        assert_eq!(fit_scale(Some([840.0, 600.0]), Some([420.0, 300.0])), 1.0);
        assert_eq!(fit_scale(None, Some([420.0, 300.0])), 1.0);
        assert_eq!(fit_scale(Some([10.0, 10.0]), Some([0.0, 0.0])), 1.0);
    }
}
