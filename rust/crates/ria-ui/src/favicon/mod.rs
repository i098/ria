// Ported from ardia apps/browser/src/components/favicon/Favicon.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The favicon folder of Ardia (`apps/browser/src/components/favicon`).

#[allow(clippy::module_inception)] // the file is `favicon.rs` as in Ardia
pub mod favicon;
pub mod gallery;
pub mod site_icons;
pub mod source;

pub use favicon::{
    FaviconProps, Look, favicon, favicon_fallback, host_initial, new_tab_icon, site_favicon,
};
pub use gallery::gallery;
pub use source::{FaviconSource, IconTheme, PlaceholderFavicons, ResolvedFavicon};
