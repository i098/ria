// Ria original, no Ardia source.

//! Peek (issue #306), Ardia's `components/peek/`: the overlay of the peeks of a window ([`overlay`]), its geometry
//! ([`geometry`]), the top of its page ([`page_top`]), the mark on a tab with a peek open ([`mark`]) and the tokens
//! ([`tokens`]). The shell draws [`view`] in the overlay layer for `Route::Peek`; the poll hook of the host calls
//! [`poll`].

pub mod geometry;
pub mod mark;
pub mod overlay;
pub mod page_top;
pub mod tokens;

pub use mark::peek_mark;
pub use overlay::{poll, view};
