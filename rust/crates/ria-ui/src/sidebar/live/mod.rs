// Ported from ardia apps/browser/src/components/sidebar/LiveFolderBlock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The live folder of the sidebar: the block with its header, the rows of its items and stacks, and the completed
//! footer. `Route::SidebarLiveFolders` draws one block of the placeholder store in a column of the sidebar width.
//!
//! Changes from Ardia:
//! - The block reads the placeholder store ([`provider::LiveUi`]) through a `&mut` for the run of the view, so
//!   the parts can take their press and hover handles from it.
//! - The timers of the placeholder engine (a refresh, a completion, the close of the completed list) run in
//!   [`poll`], which a host calls from its poll hook; a view run also brings the store to the clock.

pub mod block;
pub mod completed;
pub mod header;
pub mod item;
pub mod provider;
pub mod rows;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::{Cx, El, Tx, col, el};

use self::provider::{LiveUi, WINDOW, with_live};
use crate::host::Host;
use crate::live::tokens::{LiveColors, live_colors};
use crate::sidebar::kit::placeholder::FixtureImages;
use crate::sidebar::kit::row_look::SidebarRowLook;
use crate::sidebar::kit::tokens::{SidebarTokens, sidebar_tokens};
use crate::sidebar::rows::{ROUTE_WIDTH, RowCx};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, use_theme};

/// What the parts of a block read: the theme, its sidebar and live tokens, the row look, and the tab rows of
/// the window for the stray tabs.
pub struct LiveCx<'a> {
    pub theme: Rc<Theme>,
    pub tokens: SidebarTokens,
    pub colors: LiveColors,
    pub look: SidebarRowLook,
    pub rows: RowCx<'a>,
}

/// The screen of `Route::SidebarLiveFolders`: the block of each folder of the placeholder store.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let tabs = &state.ui().rows;
    let look = SidebarRowLook {
        quiet: tabs.quiet,
        ..SidebarRowLook::default()
    };
    let cx = LiveCx {
        tokens: sidebar_tokens(theme.dark, theme.high_contrast_text),
        colors: live_colors(),
        look: look.clone(),
        rows: RowCx {
            window_id: WINDOW,
            theme: theme.clone(),
            tokens: sidebar_tokens(theme.dark, theme.high_contrast_text),
            look,
            source: tabs,
            flags: tabs,
            ui: tabs,
            images: &FixtureImages,
            width: ROUTE_WIDTH,
        },
        theme,
    };
    let blocks = with_live(|live| {
        live.advance(Instant::now());
        let ids: Vec<String> = live.folders.iter().map(|f| f.id.clone()).collect();
        ids.iter()
            .filter_map(|id| block::live_folder_block::<S>(&cx, live, id))
            .collect::<Vec<_>>()
    });
    el().key("sidebar-live-folders").w_full().h_full().child(
        col()
            .w(ROUTE_WIDTH)
            .padding(space::M)
            .gap(space::S)
            .children(blocks),
    )
}

/// The poll of the placeholder engine: brings the store to now and asks for a wake at its next deadline.
/// True when the store changed.
pub fn poll<S>(_state: &mut S, tx: &mut Tx) -> bool {
    with_live(|live| {
        let before = live.version();
        let now = Instant::now();
        live.advance(now);
        if let Some(due) = live.next_due(now) {
            tx.wake_after(due);
        }
        live.version() != before
    })
}

/// Asks for the wake of the next deadline of the store after a press started a timer.
pub(crate) fn schedule(live: &LiveUi, tx: &mut Tx) {
    if let Some(due) = live.next_due(Instant::now()) {
        tx.wake_after(due.max(Duration::from_millis(1)));
    }
}
