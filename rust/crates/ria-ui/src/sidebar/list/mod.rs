// Ria original, no Ardia source.

//! The tab list of the sidebar page (issue #267): the pinned section, the clear divider, the groups, splits and
//! tabs with their motion and ghosts, the New Tab row and the clean-up card. `view` is the screen of
//! `Route::SidebarTabList`; the sidebar frame embeds the page later.

pub mod clear_divider;
pub mod ghost;
pub mod group_block;
pub mod model;
pub mod motion;
pub mod page_layout;
pub mod pages;
pub mod settle;
#[cfg(test)]
mod tests;
pub mod upsell;

pub use pages::view;
