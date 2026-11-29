// Ported from ardia apps/browser/src/components/onboarding/previews/Floating.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The floating parts of the previews: the panel, suggestion rows, the input row, the keycap, the cursor and the
//! pill.
//!
//! Changes from Ardia:
//! - Each part returns a Rune element; a scene animates it by chaining on the result.

use rune::{El, el, row};

use super::content::Suggestion;
use super::geometry::{Geo, Rect, at, at_rect, fill};
use super::kit::{favicon, glyph, label, mock_surface, size_of};
use super::look::Look;
use super::tokens::{borrowed::suggestion as sg, hx, mock_ink};
use crate::ui::primitives::KeyCap;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, capsule, radius, shadow, space};

/// `PILL_HEIGHT` (Floating.tsx:12).
const PILL_HEIGHT: f32 = 32.0;

/// `Panel` (Floating.tsx:14-21): a dialog surface at `rect` with `children` clipped to `radius_` (Ardia's
/// default is `radius.hero`).
pub fn panel(g: Geo, look: &Look, rect: Rect, radius_: f32, children: Vec<El>) -> El {
    at_rect(g, el(), rect)
        .child(mock_surface(
            g,
            look,
            fill(el()),
            radius_,
            &shadow::DIALOG,
            None,
            None,
        ))
        .child(fill(el()).clip_rounded(radius_ * g.s).children(children))
}

/// [`panel`] with the hero radius.
pub fn panel_default(g: Geo, look: &Look, rect: Rect, children: Vec<El>) -> El {
    panel(g, look, rect, radius(RadiusName::Hero), children)
}

/// `SuggestionRow` (Floating.tsx:23-51): the favicon or symbol, title, detail and hint of `s`, on the selected
/// fill when `selected`.
pub fn suggestion_row(g: Geo, look: &Look, s: &Suggestion, selected: bool) -> El {
    let t = &look.t;
    let lead = match s.fav {
        Some(fav) => favicon(g, &fav, 16.0),
        None => glyph(
            g,
            s.icon.unwrap_or("magnifyingglass"),
            sg::ICON,
            t.text_secondary,
            WeightName::Medium,
            Some(sg::ICON_BOX),
        ),
    };
    let mut title = label(g, size_of(TypeSize::Title), t.text_primary, s.title);
    if let Some(detail) = s.detail {
        title = title.then(&format!("  {detail}"), t.text_tertiary, None);
    }
    let mut e = row()
        .h(sg::HEIGHT * g.s)
        .radius(radius(RadiusName::Tile) * g.s)
        .px(sg::PAD_X * g.s)
        .items_center()
        .gap(sg::GAP * g.s)
        .child(lead)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .child(title.build()),
        );
    if selected {
        e = e.fill(t.command_bar_selected);
    }
    if let Some(hint) = s.hint {
        e = e.child(label(g, size_of(TypeSize::Small), t.text_tertiary, hint).build());
    }
    e
}

/// `InputRow` (Floating.tsx:53-60): the magnifying glass and `children` of a search field `height` design points
/// tall (52 in Ardia).
pub fn input_row(g: Geo, look: &Look, height: f32, children: Vec<El>) -> El {
    row()
        .h(height * g.s)
        .items_center()
        .pl(space::XL * g.s)
        .pr(space::L * g.s)
        .gap(space::ML * g.s)
        .child(glyph(
            g,
            "magnifyingglass",
            15.0,
            look.t.text_primary,
            WeightName::Medium,
            Some(18.0),
        ))
        .child(row().grow(1.0).min_w(0.0).items_center().children(children))
}

/// `Keycap` (Floating.tsx:62-68): the key `label` with its right edge at `x` and its top at `y`.
pub fn keycap(g: Geo, x: f32, y: f32, key: &str) -> El {
    el().pin(None, Some(y * g.s), Some((g.w - x) * g.s), None)
        .inert()
        .child(KeyCap::new(&[key]).scale(g.s).build())
}

/// `Cursor` (Floating.tsx:70-79): the arrow pointer with a white rim, its tip at the top left of an 18-point box.
pub fn cursor(g: Geo) -> El {
    at(g, el().inert(), 0.0, 0.0, 18.0, 18.0)
        .child(el().absolute(0.8 * g.s, 0.8 * g.s).child(glyph(
            g,
            "cursorarrow",
            15.0,
            hx(mock_ink::CURSOR_RIM),
            WeightName::Bold,
            Some(18.0),
        )))
        .child(glyph(
            g,
            "cursorarrow",
            15.0,
            hx(mock_ink::CURSOR),
            WeightName::Regular,
            Some(18.0),
        ))
}

/// `Pill` (Floating.tsx:81-98): a capsule popover holding `children`. `e` places it; [`pill_place`] is
/// Ardia's default bottom-left corner.
pub fn pill(g: Geo, look: &Look, e: El, children: Vec<El>) -> El {
    let surface = row()
        .h(PILL_HEIGHT * g.s)
        .px(space::L * g.s)
        .items_center()
        .gap(space::M * g.s)
        .children(children);
    e.inert().child(mock_surface(
        g,
        look,
        surface,
        capsule(PILL_HEIGHT),
        &shadow::POPOVER,
        None,
        None,
    ))
}

/// The default place of a [`pill`]: 16 points in from the bottom left.
pub fn pill_place(g: Geo) -> El {
    el().pin(Some(space::XL * g.s), None, None, Some(space::XL * g.s))
}
