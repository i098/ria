// Ported from ardia apps/browser/src/components/ntp/NewTabPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The New Tab page (`components/ntp/`): the page, its mark, the incognito heading, the layout rules and the
//! tokens. `Route::NewTab` draws [`view`].

pub mod incognito_heading;
pub mod layout;
#[allow(clippy::module_inception)]
pub mod page;
pub mod tokens;

pub use page::view;
