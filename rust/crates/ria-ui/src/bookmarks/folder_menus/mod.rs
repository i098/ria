// Ria original, no Ardia source.
//! The cascading folder menus of Ardia's `components/bookmarks/`. `folder_menus` ports `FolderMenus.tsx` (the
//! layer, the close rules, the drag of a row and the ghost), `folder_menu` ports `FolderMenu.tsx` (one panel and its
//! rows), `placement` ports `placeMenu` and the menu tokens, and `source` ports `state/bookmarks/folderMenus.ts`.
//!
//! The shell draws the layer as the overlay screen of `Route::BookmarkFolderMenus` ([`view`]). A press on a folder
//! chip, Other Bookmarks or More bookmarks of the bar opens it.

pub mod folder_menu;
#[allow(clippy::module_inception)]
mod folder_menus;
pub mod placement;
pub mod source;

pub use folder_menus::view;
