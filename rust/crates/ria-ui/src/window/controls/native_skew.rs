// Ported from ardia apps/browser/src/components/window/NativeApiSkew.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `startSkewed`: the screen that shows when the app and its native side disagree on their API, with the message.
//!
//! Changes from Ardia:
//! - Ardia registers a `main` component in place of the app; [`start_skewed`] returns the view the window draws.
//! - `openSkewWindow` and `answerWithSkew` (`platform/nativeApi`) are not ported: Ria builds the screens and the
//!   native host into one binary, so no skew reaches them. The message comes from the caller.

use rune::{El, col};

use super::dev_error::{dev_error_background, dev_error_body};
use crate::ui::theme::space;
use crate::window::card::tokens::NATIVE_SKEW_PAD_TOP;

/// `startSkewed` (`NativeApiSkew.tsx:6-17`): log the message and give the screen that shows it.
pub fn start_skewed(message: &str) -> El {
    eprintln!("[ria] {message}");
    col()
        .key("native-skew")
        .w_full()
        .h_full()
        .fill(dev_error_background())
        .padding(space::XXXL)
        .pt(NATIVE_SKEW_PAD_TOP)
        .child(dev_error_body(message).selectable(true))
}
