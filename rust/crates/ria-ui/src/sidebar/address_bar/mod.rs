// Ported from ardia apps/browser/src/components/sidebar/AddressBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sidebar address bar and the sidebar header tools (issue #227).
//!
//! - [`header_tools`]: the Hide Tabs button and the back, forward and reload buttons.
//! - [`address_row`]: the field row, the page field, the empty field and the extension accessory.
//! - [`field_fill`]: the fill of the field and its site button (`SidebarField.tsx`).
//! - [`placeholder`]: the data the row reads until the stores land.

pub mod address_row;
pub mod field_fill;
pub mod header_tools;
pub mod placeholder;

use rune::{Cx, El};

use crate::host::Host;

/// The screen of `Route::SidebarAddressBar`.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    address_row::screen(cx)
}
