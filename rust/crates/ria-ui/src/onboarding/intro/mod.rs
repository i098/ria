// Ria original, no Ardia source.

//! The intro curtain of the onboarding: its view (`intro.rs`), words (`copy.rs`), cues (`cues.rs`), keyboard
//! (`keys.rs`) and the timeline the live Meadow scene reads (`page.rs`).

pub mod copy;
pub mod cues;
#[allow(clippy::module_inception)] // the issue names `intro/intro.rs`
pub mod intro;
pub mod keys;
pub mod page;

#[cfg(test)]
mod tests;

pub use intro::{poll, view};
