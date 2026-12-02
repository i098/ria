// Ported from ardia apps/browser/src/components/omnibox/ScopeChip.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scope chip: the favicon or the search glyph of the scope and its name, before the field while a scope is
//! set.
//!
//! Changes from Ardia: the favicons and the profile of the page (`usePageProfileId`) come as arguments.

use ria_core::search::site_search::SearchScope;
use rune::{El, el, row, text};

use super::tokens::{BarType, bar_type, scope_chip, scope_chip_radius};
use crate::favicon::{FaviconSource, site_favicon};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::{WeightName, weight};
use crate::ui::theme::use_theme;

/// `ScopeChip` (`ScopeChip.tsx:8-34`): `large` is the hero bar.
pub fn scope_chip(
    scope: &SearchScope,
    large: bool,
    favicons: &dyn FaviconSource,
    profile_id: &str,
) -> El {
    let theme = use_theme();
    let mark = if scope.host.is_empty() {
        el().size(scope_chip::FAVICON, scope_chip::FAVICON)
            .center()
            .child(symbol(
                "text.magnifyingglass",
                scope_chip::FAVICON,
                WeightName::Regular,
                theme.roles.text_secondary,
            ))
    } else {
        site_favicon(favicons, &scope.host, profile_id, scope_chip::FAVICON)
    };
    let mut style = bar_type(if large {
        BarType::HeroScope
    } else {
        BarType::Scope
    });
    style.weight = weight(WeightName::Medium);
    row()
        .h(if large {
            scope_chip::HERO_HEIGHT
        } else {
            scope_chip::HEIGHT
        })
        .radius(scope_chip_radius())
        .pl(scope_chip::LEFT)
        .pr(scope_chip::RIGHT)
        .gap(scope_chip::GAP)
        .center_y()
        .fill(theme.roles.row_selected)
        .child(mark)
        .child(
            text(scope.name.clone())
                .font(style)
                .color(theme.roles.text_primary)
                .single_line()
                .truncate()
                .max_w(scope_chip::MAX_WIDTH),
        )
}
