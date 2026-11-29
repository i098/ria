// Ported from ardia apps/browser/src/components/peek/usePeekPageTop.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `usePeekPageTop`: how far the toolbar, the bookmarks bar and the share bar push the page of a peek down.
//!
//! Changes from Ardia:
//! - The toolbar always shows: Ria has no address bar in the sidebar, no minimal chrome and no hide-while-scrolling
//!   yet, so `cardChrome` never says `none`. Upgrade with `ria_state::windows::layout`.
//! - The heights are the constants of the bars: the toolbar row of [`crate::host`], the default bookmarks bar size
//!   and the share bar. The bookmarks bar mode is the window's, from the bookmarks bar source.

use crate::bookmarks::bar::source::{BookmarkBarSource, bookmarks_bar_shown, with_source};
use crate::bookmarks::bar::tokens::DEFAULT_BAR_SIZE;
use crate::host::TOOLBAR_HEIGHT;
use crate::media::share::share_bar::SHARE_BAR_HEIGHT;

/// The top of the page of the peek `url` in its window; `sharing` says the tab shares its screen.
pub fn peeks_page_top(url: &str, sharing: bool) -> f64 {
    let mode = with_source(|bar| bar.mode());
    let bookmarks = if bookmarks_bar_shown(mode, Some(url)) {
        DEFAULT_BAR_SIZE.height
    } else {
        0.0
    };
    let share = if sharing { SHARE_BAR_HEIGHT } else { 0.0 };
    f64::from(TOOLBAR_HEIGHT + bookmarks + share)
}
