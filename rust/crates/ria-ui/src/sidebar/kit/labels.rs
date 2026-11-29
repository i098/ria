// Ported from ardia apps/browser/src/components/sidebar/SectionLabel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The labels of the sidebar: the title of a section, the title of the header of a folder, and the title of a
//! tab that is away from its pin (`SectionLabel.tsx`, `FolderHeaderTitle.tsx`, `AwayTitle.tsx`).
//!
//! Changes from Ardia:
//! - `AwayTitleLabel` takes the width of the label. Rune has no maximum width in percent, and Ardia caps the
//!   pinned title at 45 % of the width of its parent.
//! - The views draw in the sidebar text scope. Ardia reads the scope from a context.

use rune::{Color, El, el, row, text};

use super::row::{fade_label, sidebar_style, struck};
use super::tokens::{SLEEPING_TITLE_OPACITY, away_title, tab_row};
use crate::ui::theme::look::{TypeSize, WeightName, sidebar_line_height, weight};
use crate::ui::theme::tokens::TABULAR_NUMS;
use crate::ui::theme::{Theme, tokens, with_alpha};

/// The title of a tab that is away from its pin (`state/pins/organize.ts:39`).
#[derive(Clone, Debug, PartialEq)]
pub struct AwayTitle {
    /// The title of the pin. `None` when the pin has no title of its own.
    pub pinned: Option<String>,
    /// The title of the page that the tab shows now.
    pub page: String,
    /// The page away from the pin has a custom title.
    pub renamed: bool,
}

/// A section label (`SectionLabel.tsx:6-23`): one line, the caption size, semibold, in the secondary colour.
/// `inset` is the pad on its left and right. An accessory sits on its right with a 6-point gap.
pub fn section_label(
    theme: &Theme,
    title: &str,
    inset: f32,
    top: f32,
    bottom: f32,
    accessory: Option<El>,
) -> El {
    let mut style = sidebar_style(TypeSize::Caption, Some(WeightName::Semibold));
    style.line_height = sidebar_line_height(TypeSize::Caption);
    let label = text(title)
        .font(style)
        .color(theme.text_secondary)
        .truncate()
        .transition(rune::Transition::none());
    match accessory {
        None => label.px(inset).pt(top).pb(bottom),
        Some(accessory) => row()
            .items_center()
            .gap(tokens::space::S)
            .px(inset)
            .pt(top)
            .pb(bottom)
            .transition(rune::Transition::none())
            .child(label.grow(1.0))
            .child(accessory),
    }
}

/// The title of the header of a folder (`FolderHeaderTitle.tsx:8-20`): the label fades, over a copy of it at
/// tabular figures that is not visible and gives the width. It is 18 high, with an 8-point pad on its right,
/// at the gap of a title on its left.
pub fn folder_header_title(
    label: &str,
    color: Color,
    children: impl IntoIterator<Item = El>,
) -> El {
    let height = tab_row::title_height();
    let medium = sidebar_style(TypeSize::Body, Some(WeightName::Medium));
    let mut measure = medium;
    measure.features = TABULAR_NUMS;
    let measured = text(label)
        .font(measure)
        .color(Color::TRANSPARENT)
        .truncate()
        .transition(rune::Transition::none());
    let fading =
        fade_label(label, medium, color)
            .h(height)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    row()
        .grow(1.0)
        .h(height)
        .ml(tab_row::TITLE_GAP)
        .items_center()
        .transition(rune::Transition::none())
        .child(
            el().shrink()
                .h(height)
                .pr(tokens::space::M)
                .items_center()
                .transition(rune::Transition::none())
                .child(measured)
                .child(fading),
        )
        .children(children)
}

/// The title of a tab that is away from its pin (`AwayTitleLabel`, `AwayTitle.tsx:8-36`): `pinned / page`.
/// The pinned title takes at most 45 % of `width`. The slash has an alpha of 0.45, with a 4-point gap on each
/// side. A struck title draws at the opacity of a sleeping title.
pub fn away_title_label(
    away: &AwayTitle,
    color: Color,
    font_size: f32,
    medium: bool,
    height: f32,
    width: f32,
    is_struck: bool,
) -> El {
    let spoken = if away.renamed {
        format!("{}, away from its pinned page", away.page)
    } else {
        format!(
            "{}, now on {}",
            away.pinned.as_deref().unwrap_or("Pinned tab"),
            away.page
        )
    };
    let mut style = sidebar_style(TypeSize::Body, None);
    style.size = font_size;
    style.weight = weight(if medium {
        WeightName::Medium
    } else {
        WeightName::Regular
    });
    let line = |content: &str, ink: Color| {
        let mut line = text(content)
            .font(style)
            .color(ink)
            .transition(rune::Transition::none());
        if is_struck {
            line = line.strike(0, content.len(), None);
        }
        line
    };
    let mut label = row()
        .items_center()
        .h(height)
        .transition(rune::Transition::none())
        .label(spoken);
    if is_struck {
        label = label.opacity(SLEEPING_TITLE_OPACITY);
    }
    if let Some(pinned) = &away.pinned {
        label = label.child(
            line(pinned, color)
                .truncate()
                .shrink()
                .max_w(away_title::PINNED_MAX_WIDTH * width),
        );
    }
    let gap = if away.pinned.is_some() {
        away_title::SLASH_GAP
    } else {
        0.0
    };
    let mut page = fade_label(&away.page, style, color).grow(1.0).h(height);
    if is_struck {
        page = struck(page, &away.page);
    }
    label
        .child(
            line("/", with_alpha(color, away_title::SLASH_ALPHA))
                .ml(gap)
                .mr(away_title::SLASH_GAP),
        )
        .child(page)
}
