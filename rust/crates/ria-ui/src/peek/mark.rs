// Ported from ardia apps/browser/src/components/peek/PeekMark.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PeekMark`: the favicon of an open peek on a plate at the bottom right of its source tab's icon. The tab strip
//! draws it over the icon of a tab; this module is the only badge of a peek.
//!
//! Changes from Ardia:
//! - The caller passes the peek's tab (`usePeekOpenedFrom` then `useTab`): Ria has no peek store yet.

use rune::El;

use super::tokens::PEEK_MARK;
use crate::favicon::PlaceholderFavicons;
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::little_ardia::placeholder::TabRow;
use crate::ui::theme::use_theme;

/// `PeekMark`: nothing when the tab has no peek open, else the peek's favicon for an icon of `size` points.
pub fn peek_mark(peek: Option<&TabRow>, size: f32) -> Option<El> {
    let peek = peek?;
    let theme = use_theme();
    let icon = (size * PEEK_MARK.scale).round();
    let plate = icon + 2.0 * PEEK_MARK.plate;
    let mut props = FaviconProps::new(peek.url.clone());
    props.favicon = peek.favicon.clone();
    props.profile_id = Some(peek.profile.clone());
    props.size = icon;
    Some(
        rune::el()
            .pin(None, None, Some(-plate / 2.0), Some(-plate / 3.0))
            .size(plate, plate)
            .radius(PEEK_MARK.radius)
            .padding(PEEK_MARK.plate)
            .fill(theme.panel)
            .inert()
            .label("Has a Peek open")
            .child(favicon(&*PlaceholderFavicons::themed(theme.dark), &props)),
    )
}
