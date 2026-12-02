// Ria original, no Ardia source.

//! The Bookmarks page (issue #288): the folder tree and the rows of the open folder or of a search of both roots,
//! with selection, the row and Organize menus, drag and drop, and the undo of a removal. `crate::shell` draws it for
//! `Route::BookmarksPage` (`RIA_OPEN=bookmarks-page`).
//!
//! The page reads its bookmarks and posts its changes through [`source`]; its folder, query, selection, drag and
//! undo live in [`BookmarksPageUi`], the `bookmarks_page` field of the window's `Ui`.

pub mod bookmark_results;
pub mod bookmark_row;
pub mod bookmarks_page;
pub mod drop_targets;
pub mod source;

pub use bookmarks_page::{BookmarksPageUi, view};
