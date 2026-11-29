// Ported from ardia apps/browser/src/state/settings/sheet.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The one sheet slot of the Settings window.
//!
//! Changes from Ardia:
//! - Ardia keeps a React node in a store. A Rune element is built for one view, so the slot keeps the function that
//!   builds the sheet, and it lives in [`super::SettingsUi`], where the window's handlers reach it.

use std::rc::Rc;

use rune::El;

use super::SettingsUi;

/// What the slot keeps: the builder of the sheet's element.
pub type Sheet = Rc<dyn Fn() -> El>;

/// `showSettingsSheet` (sheet.ts:5).
pub fn show_settings_sheet(ui: &mut SettingsUi, sheet: Sheet) {
    ui.sheet = Some(sheet);
}

/// `closeSettingsSheet` (sheet.ts:6).
pub fn close_settings_sheet(ui: &mut SettingsUi) {
    ui.sheet = None;
}
