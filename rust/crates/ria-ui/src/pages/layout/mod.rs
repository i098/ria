// Ported from ardia apps/browser/src/components/pages/index.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The shared layout of the internal pages (History, Bookmarks, Downloads): `InternalPage.tsx`,
//! `PageLayout.tsx` and `tokens.ts` of Ardia, and the placeholder provider they read (issue #230).
//!
//! This module has no route of its own: `crate::shell` draws each page's route, and each page builds its header
//! with [`PageHeader`].

pub mod internal_page;
pub mod page_layout;
pub mod source;
pub mod tokens;

pub use internal_page::{
    INTERNAL_PAGES, InternalPage, InternalPageSpec, internal_page_of, internal_query, route_of,
    spec_of, sync_tab,
};
pub use page_layout::{
    OnArrow, PAGE_WIDTH, PageHeader, day_label, day_start, host_label, matches_query, page_toolbar,
    query_words, search_key, search_text, time_label,
};
pub use source::{
    FixedClock, InternalPageSource, LivePatch, LocalClock, PlaceholderInternalPages, TabPatch,
    internal_page_source, local_clock, set_internal_page_source, set_local_clock,
};
pub use tokens::{PageToolbarSize, PageToolbarSpec, PagesColors, pages_colors};
