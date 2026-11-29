// Ria original, no Ardia source.
//! The onboarding mock window and the development gallery of the previews (`components/onboarding/previews` of
//! Ardia): [`mock_window`] draws the window from the draft settings, [`gallery`] shows it and the scenes on the route
//! `onboarding-preview-gallery`.

pub mod exports;
pub mod gallery;
pub mod mock_window;

pub use gallery::view;
