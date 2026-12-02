// Ported from ardia apps/browser/src/components/live/LiveItemCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover card of a live item: a pull request or a document (`components/live/LiveItemCard.tsx`).
//!
//! Changes from Ardia:
//! - The avatar draws the initials only: `ria-ui` has no loader for a remote image yet, so every avatar takes the
//!   path that Ardia takes when its image fails (`onError`).
//! - `openLiveItem` (`state/live/engine`) and `newTab` go to the placeholder actions of `fixture`.
//! - The hover fill of a failed check is Rune's `.hover` track, and its arrow is a `group_opacity` of that track,
//!   so the row needs no hover state of its own.

use ria_state::live::{
    CheckState, LiveItem, LiveItemSection, PullRequestCheck, PullRequestInfo,
    PullRequestInfoMergeable, PullRequestInfoReview,
};
use rune::{El, LoopSpec, Span, col, el, rich, row};

use super::fixture::{
    CheckTone, ago, dismiss_hover, live_fixture, now, open_url, show_all_failures, summarize_checks,
};
use super::tokens::{LiveColors, live_colors, live_motion, live_type};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::FixtureImages;
use crate::ui::controls::{Pill, TextButton, TextLook};
use crate::ui::primitives::{Badge, Divider, Text, symbol};
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, font, radius, weight};
use crate::ui::theme::tokens::{TABULAR_NUMS, capsule, space};
use crate::ui::theme::use_theme;

const PREVIEW_GAP: f32 = space::M;
const CI_BAR: f32 = 6.0;
const CHECK_ROW: f32 = 24.0;
const CHECK_PAD: f32 = space::XS;
/// The side of an avatar (`AVATAR_SIZE`).
pub const AVATAR_SIZE: f32 = 20.0;
/// The width of a pull request card and of a document card.
pub const PR_WIDTH: f32 = 300.0;
pub const DOC_WIDTH: f32 = 280.0;
/// Failed checks that show before "Show all".
const FAILURES_SHOWN: usize = 3;

/// The initials of a name: the first letters of its first two words (`LiveItemCard.tsx:51-56`).
pub fn initials(name: &str) -> String {
    let letters: String = name
        .split(|c: char| c.is_whitespace() || matches!(c, '.' | '_' | '-'))
        .filter(|part| !part.is_empty())
        .take(2)
        .filter_map(|part| part.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if letters.is_empty() {
        "?".into()
    } else {
        letters
    }
}

/// `Avatar` (`LiveItemCard.tsx:46-65`): a round plate with the initials of `name`, or a question mark.
pub fn avatar(name: &str) -> El {
    let colors = live_colors();
    let mut style = font(TypeSize::Body);
    style.size = AVATAR_SIZE * live_type::AVATAR_SCALE;
    style.line_height = style.size * 1.25;
    style.weight = weight(WeightName::Semibold);
    el().size(AVATAR_SIZE, AVATAR_SIZE)
        .radius(AVATAR_SIZE / 2.0)
        .fill(colors.avatar_fill)
        .center()
        .child(
            rune::text(initials(name))
                .font(style)
                .color(use_theme().text_primary)
                .single_line(),
        )
}

/// A symbol centred in a square box of `side` points (`GLYPH_12`, `GLYPH_14`).
fn glyph(name: &str, size: f32, w: WeightName, color: rune::Color, side: f32) -> El {
    el().size(side, side)
        .center()
        .child(symbol(name, size, w, color))
}

/// A span of `content` from `start` in `color`, with `weight` when it is set.
fn span(content: &str, start: usize, color: rune::Color, w: Option<f32>) -> Span {
    Span {
        start: start as u32,
        end: (start + content.len()) as u32,
        color: Some(color),
        weight: w,
        ..Span::default()
    }
}

/// `LiveItemCard` (`LiveItemCard.tsx:36-44`): the body of the card of `id`, and its width; `None` when the item is
/// gone.
pub fn live_item_body<S: 'static>(id: &str) -> Option<(El, f32)> {
    let fixture = live_fixture();
    let (_, item) = super::fixture::item_of(&fixture, id)?;
    Some(match &item.pr {
        Some(_) => (
            pull_request_preview::<S>(&item, fixture.show_all.contains(id), id),
            PR_WIDTH,
        ),
        None => (document_preview(&item), DOC_WIDTH),
    })
}

/// `PullRequestPreview` (`LiveItemCard.tsx:72-149`).
fn pull_request_preview<S: 'static>(item: &LiveItem, show_all: bool, id: &str) -> El {
    let theme = use_theme();
    let colors = live_colors();
    let pr = item.pr.as_ref().expect("a pull request item");

    let byline = format!("{} · {} #{}", pr.author, pr.repo, pr.number.0);
    let header = row()
        .gap(space::M)
        .items_center()
        .child(avatar(&pr.author))
        .child(
            rich(
                byline,
                vec![span(
                    &pr.author,
                    0,
                    theme.text_primary,
                    Some(weight(WeightName::Semibold)),
                )],
            )
            .font(font(TypeSize::Small))
            .color(theme.text_secondary)
            .truncate()
            .grow(1.0)
            .shrink(),
        )
        .children(
            pr.draft
                .then(|| Badge::new("Draft").outline().color(colors.draft).build()),
        );
    let title = rune::text(item.title.clone())
        .font(live_type::heading())
        .color(theme.text_primary)
        .max_lines(3);

    let mut body = col().gap(PREVIEW_GAP).child(header).child(title);

    if let Some(checks) = checks_block::<S>(&pr.checks, show_all, id) {
        body = body.child(checks);
    }

    if pr.mergeable == PullRequestInfoMergeable::Conflicting {
        let url = format!("{}/conflicts", item.url);
        body = body.child(
            row()
                .gap(space::M)
                .items_center()
                .child(el().grow(1.0).shrink().child(status_line(
                    "exclamationmark.triangle.fill",
                    colors.conflict,
                    "This branch has conflicts",
                )))
                .child(
                    Pill::chip("Resolve Conflicts").build(&theme, move |_: &mut S| open_url(&url)),
                ),
        );
    }

    if let Some(review) = pr.review {
        body = body.child(review_line(review, item.section));
    }

    body.child(Divider::new().build())
        .child(pr_footer::<S>(pr, &item.url))
}

/// The checks of a pull request (`LiveItemCard.tsx:96-120`): the bar, the summary, the failing checks and Show all.
fn checks_block<S: 'static>(checks: &[PullRequestCheck], show_all: bool, id: &str) -> Option<El> {
    let summary = summarize_checks(checks)?;
    let theme = use_theme();
    let colors = live_colors();
    let failing: Vec<&PullRequestCheck> = checks
        .iter()
        .filter(|c| c.state == CheckState::Failure)
        .collect();
    let (name, color) = match summary.tone {
        CheckTone::Success => ("checkmark.circle.fill", colors.success),
        CheckTone::Failure => ("xmark.circle.fill", colors.failure),
        CheckTone::Pending => ("clock.fill", colors.pending),
    };
    let shown = if show_all {
        failing.len()
    } else {
        failing.len().min(FAILURES_SHOWN)
    };
    let mut block = col()
        .gap(space::S)
        .child(ci_progress_bar(checks, &colors))
        .child(status_line(name, color, &summary.text))
        .children(
            failing[..shown]
                .iter()
                .map(|c| failing_check_row::<S>(c, &colors)),
        );
    if failing.len() > FAILURES_SHOWN && !show_all {
        let id = id.to_owned();
        block = block.child(
            TextButton::new(format!("Show all {} failures", failing.len()))
                .look(TextLook::Link)
                .build(&theme, &super::lit("show-all"), move |_: &mut S| {
                    show_all_failures(&id)
                })
                .self_start(),
        );
    }
    Some(block)
}

/// The review line of a pull request (`LiveItemCard.tsx:132-138`).
fn review_line(review: PullRequestInfoReview, section: Option<LiveItemSection>) -> El {
    let theme = use_theme();
    let colors = live_colors();
    let (name, color, text) = match review {
        PullRequestInfoReview::Approved => ("checkmark.seal.fill", colors.success, "Approved"),
        PullRequestInfoReview::ChangesRequested => (
            "arrow.uturn.backward.circle.fill",
            colors.failure,
            "Changes Requested",
        ),
        _ if section == Some(LiveItemSection::Authored) => {
            ("eye", theme.text_secondary, "Review required")
        }
        _ => ("eye", theme.text_secondary, "Needs your review"),
    };
    status_line(name, color, text)
}

/// The footer of a pull request (`LiveItemCard.tsx:124-147`): the comments and the diff stat.
fn pr_footer<S: 'static>(pr: &PullRequestInfo, url: &str) -> El {
    let theme = use_theme();
    let colors = live_colors();
    let comments = pr.comments.0 as i64;
    let unresolved = pr.unresolved_threads.0 as i64;
    let mut comment_text = if comments == 1 {
        "1 comment".to_owned()
    } else {
        format!("{comments} comments")
    };
    if unresolved > 0 {
        comment_text.push_str(&format!(" · {unresolved} unresolved"));
    }
    let url = url.to_owned();
    let comments_control = row()
        .items_center()
        .gap(space::XS)
        .key("comments")
        .on_press(move |_: &mut S| {
            dismiss_hover();
            open_url(&url);
        })
        .child(glyph(
            "bubble.left",
            10.5,
            WeightName::Regular,
            theme.text_secondary,
            14.0,
        ))
        .child(
            Text::new(comment_text)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        );
    let footer = row()
        .gap(space::ML)
        .flex_wrap()
        .items_center()
        .justify_between()
        .child(comments_control);
    let (additions, deletions) = (pr.additions.0 as i64, pr.deletions.0 as i64);
    if additions == 0 && deletions == 0 {
        return footer;
    }
    let plus = format!("+{additions}");
    let minus = format!("−{deletions}");
    let mut stat = format!("{plus} {minus}");
    let files = pr.changed_files.0 as i64;
    if files != 0 {
        stat.push_str(&format!(
            " · {files} {}",
            if files == 1 { "file" } else { "files" }
        ));
    }
    footer.child(
        rich(
            stat,
            vec![
                span(&plus, 0, colors.success, None),
                span(&minus, plus.len() + 1, colors.failure, None),
            ],
        )
        .font(font(TypeSize::Caption).features(TABULAR_NUMS))
        .color(theme.text_secondary)
        .single_line(),
    )
}

/// The success, pending and failure counts of `checks` (`LiveItemCard.tsx:163-165`).
pub fn check_counts(checks: &[PullRequestCheck]) -> [usize; 3] {
    let count = |states: &[CheckState]| checks.iter().filter(|c| states.contains(&c.state)).count();
    [
        count(&[CheckState::Success, CheckState::Neutral]),
        count(&[CheckState::Pending, CheckState::Queued]),
        count(&[CheckState::Failure]),
    ]
}

/// `CIProgressBar` (`LiveItemCard.tsx:162-186`): one segment per state, as wide as its count; only the pending
/// segment pulses (A-159).
fn ci_progress_bar(checks: &[PullRequestCheck], colors: &LiveColors) -> El {
    let [success, pending, failure] = check_counts(checks);
    let segment =
        |count: usize, color| (count > 0).then(|| el().grow(count as f32).h(CI_BAR).fill(color));
    row()
        .h(CI_BAR)
        .radius(capsule(CI_BAR))
        .clip_rounded(capsule(CI_BAR))
        .gap(space::XXS)
        .fill(colors.ci_track)
        .children(segment(success, colors.success))
        .children(segment(pending, colors.pending).map(|bar| {
            // `nativeLoop` of two legs of `ciPulse` ms: opacity 1 → 0.45 → 1.
            bar.looping(LoopSpec::opacity(
                f64::from(2.0 * live_motion::CI_PULSE) / 1000.0,
                0.0,
                0.45,
                1.0,
            ))
        }))
        .children(segment(failure, colors.failure))
}

/// `FailingCheckRow` (`LiveItemCard.tsx:190-205`): opens the check only when it has a URL.
fn failing_check_row<S: 'static>(check: &PullRequestCheck, colors: &LiveColors) -> El {
    let theme = use_theme();
    let mut line = row()
        .key(format!("check-{}", check.name))
        .h(CHECK_ROW)
        .px(CHECK_PAD)
        .gap(space::S)
        .items_center()
        .radius(radius(RadiusName::Control))
        .hover(theme.row_hover)
        .child(glyph("xmark", 9.0, WeightName::Bold, colors.failure, 12.0))
        .child(
            Text::new(check.name.clone())
                .size(TypeSize::Small)
                .build_fading()
                .grow(1.0)
                .shrink(),
        )
        .child(
            glyph(
                "arrow.up.forward",
                9.0,
                WeightName::Regular,
                theme.text_secondary,
                12.0,
            )
            .group_opacity(0.0, 1.0),
        );
    if let Some(url) = check.url.clone() {
        line = line.on_press(move |_: &mut S| open_url(&url));
    }
    line
}

/// `StatusLine` (`LiveItemCard.tsx:210-219`).
fn status_line(name: &str, color: rune::Color, text: &str) -> El {
    row()
        .gap(space::S)
        .items_center()
        .child(glyph(name, 11.0, WeightName::Regular, color, 14.0))
        .child(
            Text::new(text)
                .size(TypeSize::Small)
                .lines(1)
                .build()
                .grow(1.0)
                .shrink(),
        )
}

/// `DocumentPreview` (`LiveItemCard.tsx:221-236`).
fn document_preview(item: &LiveItem) -> El {
    let theme = use_theme();
    let doc = item.doc.as_ref();
    let web_icon = item
        .icon
        .as_deref()
        .filter(|i| i.starts_with("http:") || i.starts_with("https:"));
    let icon = TabIcon {
        url: item.url.clone(),
        favicon: web_icon.map(str::to_owned),
        icon: if web_icon.is_some() {
            None
        } else {
            item.icon.clone()
        },
        direct: web_icon.is_some(),
        ..TabIcon::default()
    };
    let place = doc
        .and_then(|d| d.place.clone())
        .unwrap_or_else(|| item.subtitle.clone());
    let kind_place: Vec<&str> = [doc.map(|d| d.kind.as_str()).unwrap_or(""), place.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let mut body = col()
        .gap(space::S)
        .child(
            row()
                .gap(space::M)
                .items_center()
                .child(tab_icon(&theme, &FixtureImages, &icon))
                .child(
                    rune::text(item.title.clone())
                        .font(live_type::heading())
                        .color(theme.text_primary)
                        .max_lines(2)
                        .grow(1.0)
                        .shrink(),
                ),
        )
        .child(secondary_line(kind_place.join(" · ")));
    if item.updated_at.0 > 0.0 {
        let mut edited = format!("Edited {}", ago(item.updated_at.0, now()));
        if let Some(by) = doc.and_then(|d| d.edited_by.as_deref()) {
            edited.push_str(&format!(" by {by}"));
        }
        body = body.child(secondary_line(edited));
    }
    body
}

fn secondary_line(content: String) -> El {
    Text::new(content)
        .size(TypeSize::Small)
        .tone(|r| r.text_secondary)
        .lines(1)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_take_two_words_and_fall_back_to_a_question_mark() {
        assert_eq!(initials("octo-cat"), "OC");
        assert_eq!(initials("Ada Byron King"), "AB");
        assert_eq!(initials("a.b_c"), "AB");
        assert_eq!(initials(""), "?");
        assert_eq!(initials(" - "), "?");
    }

    #[test]
    fn checks_count_into_three_segments() {
        let check = |state| PullRequestCheck {
            name: String::new(),
            state,
            url: None,
        };
        let checks = [
            check(CheckState::Success),
            check(CheckState::Neutral),
            check(CheckState::Queued),
            check(CheckState::Pending),
            check(CheckState::Failure),
        ];
        assert_eq!(check_counts(&checks), [2, 2, 1]);
    }
}
