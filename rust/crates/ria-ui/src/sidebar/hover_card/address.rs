// Ported from ardia apps/browser/src/components/sidebar/tabCardAddress.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The address line of a tab card (`tabCardAddress.ts`).

use ria_core::omnibox::omnibox::{host_of, url_for_display};
use ria_core::url::idn::display_host;
use ria_core::url::page_text::display_url;

/// `displayUrl` of `@ardia/core`. A URL that `urlForDisplay` rejects shows as it is.
pub fn shown_url(url: &str) -> String {
    display_url(url, |u| url_for_display(u).unwrap_or_else(|_| u.to_owned()))
}

/// `tabCardAddress` (`tabCardAddress.ts:3-8`): the domain of the page, or its full address with `full_url`. A
/// page without a host keeps its full address, and a tab without an address shows none.
pub fn tab_card_address(url: &str, full_url: bool) -> String {
    if url.is_empty() {
        return String::new();
    }
    if full_url {
        return shown_url(url);
    }
    let host = host_of(url);
    if host.is_empty() {
        shown_url(url)
    } else {
        display_host(&host)
    }
}
