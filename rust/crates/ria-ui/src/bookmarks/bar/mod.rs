// Ria original, no Ardia source.

//! The bookmarks bar of Ardia's `components/bookmarks/`. `bar` ports `BookmarksBar.tsx`, `bar_item` ports
//! `BarItem.tsx`, `source` ports the state math of `state/bookmarks/`, and the other modules port the tokens, the
//! size, the chip frame and the motion.
//!
//! The bar is an overlay route ([`crate::route::Route::BookmarksBar`]). The shell calls [`view`]. The data comes
//! from the fixture of [`source`] until the stores land.

#[allow(clippy::module_inception)]
mod bar;
pub mod bar_item;
mod chip_frame;
mod motion;
mod size;
pub mod source;
pub mod tokens;

pub use bar::{placeholder, poll, view};
