// Ria original, no Ardia source.
//! The import window (`apps/browser/src/components/import`): the window, its shared parts, the Safari and access
//! pages, the model and its placeholder flow, the tokens, and the development handle.

pub mod dev_handle;
pub mod model;
pub mod parts;
pub mod safari;
pub mod tokens;
// The issue names the file `window.rs`, after `ImportWindow.tsx`.
#[allow(clippy::module_inception)]
mod window;

pub use window::view;
