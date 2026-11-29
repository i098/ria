// Ported from ardia apps/browser/src/components/plugins/PageBarScope.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PageBarScope` (PageBarScope.tsx:14-39): the page bars a window published, scoped by window and tab, and the
//! developer tools of a bar in the address field.
//!
//! Changes from Ardia:
//! - The scope is a value the host builds each frame with [`page_bar_scope_value`] and passes down, not a React
//!   context: Rune has no context. The subscription is the fixture's `watched` set.
//! - `PageBarPublisher` is not built: the fixture holds the published bars, and no pane layout publishes them yet.

use ria_state::plugins::{PageBarButton, PageBarMatch};
use rune::El;

use super::fixture::{PageBars, update};
use super::page_bar_buttons::{Look, OnFocus, page_bar_buttons};
use crate::ui::theme::ToolbarPalette;

/// `FIELD_ACTIONS` (PageBarScope.tsx:34): the actions the address field shows.
pub const FIELD_ACTIONS: [PageBarButton; 3] = [
    PageBarButton::Console,
    PageBarButton::Network,
    PageBarButton::Inspect,
];

/// `PageBarScopeValue`: the window, whether it wants bars, and its bars by tab. The default is `OFF`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageBarScope {
    pub window: Option<String>,
    pub wanted: bool,
    pub bars: PageBars,
}

/// `usePageBarScopeValue` (PageBarScope.tsx:14-21): subscribe to the bars of a window that wants them; a window
/// that does not ends its subscription and has no bars.
pub fn page_bar_scope_value(window: Option<&str>, wanted: bool) -> PageBarScope {
    match window {
        Some(window) if wanted => PageBarScope {
            window: Some(window.to_owned()),
            wanted,
            bars: update(|f| f.watch(window)),
        },
        Some(window) => {
            update(|f| f.unwatch(window));
            PageBarScope::default()
        }
        None => PageBarScope::default(),
    }
}

impl PageBarScope {
    /// `usePageBarOf` (PageBarScope.tsx:25-28): the bar of `tab`, only in the scope of its own window.
    pub fn bar_of(&self, window: &str, tab: &str) -> Option<&PageBarMatch> {
        if self.window.as_deref() != Some(window) {
            return None;
        }
        self.bars.get(tab)
    }
}

/// `PageBarFieldButtons` (PageBarScope.tsx:36-39): the Console, Network and Inspect buttons of a bar, in the
/// address field.
pub fn page_bar_field_buttons<S: 'static>(
    window: &str,
    tab: &str,
    bar: &PageBarMatch,
    palette: &ToolbarPalette,
    on_focus: OnFocus<S>,
) -> El {
    let buttons: Vec<PageBarButton> = bar
        .spec
        .buttons
        .iter()
        .copied()
        .filter(|b| FIELD_ACTIONS.contains(b))
        .collect();
    page_bar_buttons::<S>(
        window,
        tab,
        &buttons,
        palette,
        Look::Field,
        None,
        Some(on_focus),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::chrome::fixture::{WINDOW, fixture};

    #[test]
    fn a_window_that_stops_wanting_bars_ends_its_subscription() {
        let on = page_bar_scope_value(Some(WINDOW), true);
        assert!(fixture().watched.contains(WINDOW));
        assert!(on.bar_of(WINDOW, "tab-dev").is_some());
        assert!(on.bar_of("window-2", "tab-dev").is_none());
        let off = page_bar_scope_value(Some(WINDOW), false);
        assert!(!fixture().watched.contains(WINDOW));
        assert_eq!(off, PageBarScope::default());
    }
}
