// Ported from ardia apps/browser/src/state/sidebar/rowState.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The rows of the sidebar: the tab row, the split row with its preview, the New Tab row, the fold of a block of
//! rows, and the profile surfaces they paint with. `Route::SidebarTabRows` draws one of each state from the
//! placeholder store; the sidebar frame later embeds the rows.
//!
//! Changes from Ardia:
//! - The row flags are the bits of `rowState.ts`, plus [`AWAY_FROM_PIN`], which Ardia reads from `awayFromPin`.
//! - A row reads its facts from the traits of [`placeholder`] through a [`RowCx`]; its presses change the
//!   placeholder store [`placeholder::RowsUi`] of the window, or the host's tabs in the sidebar of the browser
//!   window ([`HOST_WINDOW`]).

pub mod fold;
pub mod new_tab_row;
pub mod placeholder;
pub mod row_parts;
pub mod split_preview;
pub mod split_row;
pub mod surfaces;
pub mod tab_row_view;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use rune::{Cx, El, col, el, text};

use self::fold::FoldMember;
use self::placeholder::{FIXTURE_WINDOW, RowEntry, RowFlags, RowSource, RowUi, RowsUi};
use crate::host::{Host, StripAction};
use crate::sidebar::kit::labels::section_label;
use crate::sidebar::kit::placeholder::{FixtureImages, IconImages};
use crate::sidebar::kit::row_look::SidebarRowLook;
use crate::sidebar::kit::tokens::{SidebarTokens, sidebar_tokens};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, layout, look};

pub use crate::sidebar::kit::icons::{FADED, ICON_MARKS};

pub const ACTIVE: u32 = 1;
pub const SELECTED: u32 = 2;
pub const PLAYING: u32 = 4;
pub const LOADING: u32 = 8;
pub const TAB_MUTED: u32 = 128;
pub const SITE_MUTED: u32 = 256;
pub const IN_SPLIT: u32 = 512;
pub const SLEEPING: u32 = 1024;
pub const STRUCK: u32 = 2048;
/// The tab shows a page away from its pin (`awayFromPin`, `state/pins/organize.ts`).
pub const AWAY_FROM_PIN: u32 = 4096;

/// What the tab is muted by (`MuteState`, `state/tabs/mute.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Muted {
    Tab,
    Site,
}

/// `mutedBy` (`rowState.ts:36`).
pub fn muted_by(flags: u32) -> Option<Muted> {
    if flags & SITE_MUTED != 0 {
        Some(Muted::Site)
    } else if flags & TAB_MUTED != 0 {
        Some(Muted::Tab)
    } else {
        None
    }
}

/// What every row of one window reads: the theme, the look, and the facts as trait objects.
pub struct RowCx<'a> {
    pub window_id: &'a str,
    pub theme: Rc<Theme>,
    pub tokens: SidebarTokens,
    pub look: SidebarRowLook,
    pub source: &'a dyn RowSource,
    pub flags: &'a dyn RowFlags,
    pub ui: &'a dyn RowUi,
    pub images: &'a dyn IconImages,
    /// The width of the sidebar, which the title fades at.
    pub width: f32,
}

/// The placeholder store of the window, which the presses of a row change.
pub fn store<S: Host>(state: &mut S) -> &mut RowsUi {
    &mut state.ui_mut().rows
}

/// The window id of the sidebar of the browser window ([`crate::sidebar::window`]): its rows are the host's tabs,
/// so their presses go to the host and not to the placeholder store.
pub const HOST_WINDOW: &str = "browser";

/// Activate the tab of a row: the host's tab in the browser window, else the placeholder row.
pub fn activate<S: Host>(state: &mut S, window_id: &str, tab_id: &str) {
    if window_id == HOST_WINDOW {
        state.strip(StripAction::Select(tab_id.to_owned()));
    } else {
        store(state).activate(tab_id);
    }
}

/// Close the tab of a row, in the store that [`activate`] picks.
pub fn close<S: Host>(state: &mut S, window_id: &str, tab_id: &str) {
    if window_id == HOST_WINDOW {
        state.strip(StripAction::Close(tab_id.to_owned()));
    } else {
        store(state).close(tab_id);
    }
}

/// The width of the column of the route, as a sidebar of the default width.
pub const ROUTE_WIDTH: f32 = 280.0;

/// The screen of `Route::SidebarTabRows`: every row of the placeholder store, a fold, and the New Tab row.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let rows = &state.ui().rows;
    let theme = crate::ui::theme::use_theme();
    let cx = RowCx {
        window_id: FIXTURE_WINDOW,
        tokens: sidebar_tokens(theme.dark, theme.high_contrast_text),
        theme,
        look: SidebarRowLook {
            quiet: rows.quiet,
            ..SidebarRowLook::default()
        },
        source: rows,
        flags: rows,
        ui: rows,
        images: &FixtureImages,
        width: ROUTE_WIDTH,
    };
    // The fold keeps the active row when the block folds, as a folded list section keeps it.
    let members = rows
        .rows()
        .into_iter()
        .map(|entry| {
            let (id, node) = match &entry {
                RowEntry::Tab(id) => (id, tab_row_view::tab_row::<S>(&cx, id)),
                RowEntry::Split(id) => (id, split_row::split_row::<S>(&cx, id)),
            };
            FoldMember {
                key: format!("member-{id}"),
                node,
                ghost: false,
                kept: rows.flags(id) & ACTIVE != 0,
            }
        })
        .collect();
    let header = section_label(
        &cx.theme,
        if rows.folded { "Tabs ▸" } else { "Tabs ▾" },
        space::S,
        0.0,
        space::XS,
        None,
    )
    .key("tabs-fold-header")
    .label("Fold the tab rows")
    .on_press(|s: &mut S| store(s).folded ^= true);
    let note = rows.last_action.as_deref().map(|action| {
        text(format!("Last press: {action}"))
            .font(look::sidebar_font(look::TypeSize::Caption))
            .color(cx.theme.text_secondary)
            .mt(space::S)
    });
    el().key("sidebar-tab-rows").w_full().h_full().child(
        col()
            .w(ROUTE_WIDTH)
            .padding(space::M)
            .child(header)
            .child(fold::fold(
                "tab-rows",
                rows.folded,
                members,
                layout::row_height(),
                None,
            ))
            .child(new_tab_row::new_tab_row::<S>(&cx, rows))
            .children(note),
    )
}
