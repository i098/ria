// Ria original, no Ardia source.

//! The window card of Ardia's `components/window/` (issue #313): the content card with its frame, panes, pane
//! chrome and theme scope. [`view`] is the screen of the route `window-card`.

pub mod chrome;
pub mod content;
pub mod empty_card;
pub mod frame;
pub mod geometry;
pub mod overlays_root;
pub mod pane_layout;
pub mod state;
pub mod theme_scope;
pub mod tokens;
pub mod window_profile;

pub use content::view;
