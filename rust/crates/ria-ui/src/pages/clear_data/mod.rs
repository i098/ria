// Ported from ardia apps/browser/src/components/pages/ClearDataDialog.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Clear Browsing Data dialog (issue #289). `crate::shell` draws it for the `Route::ClearDataDialog` overlay,
//! which the History page opens from its Clear Browsing Data… button and from a clear-data request
//! (`RIA_OPEN=clear-data-dialog`; `RIA_CLEAR_DATA` picks the fixture of [`source::PlaceholderClearData`]).
//!
//! The dialog reads its profile and runs its clear through [`source`]; its range, choices and pending request are
//! [`clear_data_dialog::ClearDataUi`]. The app's poll hook calls [`poll`] to settle a request when it is due.

pub mod clear_data_dialog;
pub mod source;

pub use clear_data_dialog::{ClearDataUi, poll, view};
