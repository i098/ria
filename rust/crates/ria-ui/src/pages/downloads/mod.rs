// Ported from ardia apps/browser/src/components/pages/DownloadsPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Downloads page (issue #290): the window's downloads as cards, with search, Clear All and the actions of each
//! download's state. `crate::shell` draws it for `Route::DownloadsPage` (`RIA_OPEN=downloads-page`, View all
//! downloads in the downloads panel, or `ardia://downloads`).
//!
//! The page reads the downloads and their actions from the downloads popover ([`crate::downloads::source`]), and
//! its tab's window and the URLs it opens through [`source`]; its query is `Ui::downloads_query`.

pub mod download_card;
pub mod downloads_page;
pub mod source;

pub use downloads_page::view;
