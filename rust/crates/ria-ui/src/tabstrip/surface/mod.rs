// Ria original, no Ardia source.
//! The surface of the top tab strip (issue #316): the frame, the fit, the scroll and its edge fade, the drag engine
//! and the top-edge peek panel. [`top_strip::view`] is the screen of `Route::TopTabStrip`.

pub mod context;
pub mod drag;
pub mod edge_fade;
pub mod layout;
pub mod model;
pub mod page;
pub mod reorder;
pub mod scroll;
pub mod state;
pub mod tokens;
pub mod top_strip;
