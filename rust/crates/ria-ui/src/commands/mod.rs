// Ria original, no Ardia source.

//! The browser commands (issue #249): the catalog, the key notation, the shortcut table, the menu state, the main
//! menu tree, the dispatcher and the background proof view of `Route::AppMenu`.
//!
//! The host installs [`main_menu::main_menu`] as its native menu, sends each click and key press through
//! [`dispatch`], and runs the [`dispatch::Outcome`]. This crate runs no OS command.

pub mod catalog;
pub mod dispatch;
pub mod key_notation;
pub mod main_menu;
pub mod menu_state;
pub mod preview;
pub mod shortcuts;
pub mod source;

use rune::{Cx, El};

use crate::host::Host;

/// `Route::AppMenu`: the menu preview.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    preview::view(state)
}
