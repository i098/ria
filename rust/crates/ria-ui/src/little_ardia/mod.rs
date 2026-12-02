// Ria original, no Ardia source.

//! Little Ardia, the small browser window (issue #292): the window and its gestures ([`window`]), the compact bar
//! and the page label that the Peek bar reuses ([`small_chrome`]), the bar layout ([`bar_layout`]), the sizes
//! ([`tokens`]) and the placeholder stores ([`placeholder`]).

pub mod bar_layout;
pub mod placeholder;
pub mod small_chrome;
pub mod tokens;
pub mod window;

pub use small_chrome::{SMALL_INSET, SmallBar, SmallBarButton, page_label};
pub use window::view;
