// Ported from ardia apps/browser/src/components/split/SplitChrome.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SplitToast` (`SplitChrome.tsx:318-353`): the toast of the window's split, docked over the bottom.
//!
//! Changes from Ardia: the source drops a toast whose time ran out (`TOAST_MS`, `TOAST_ACTION_MS`; a sticky toast
//! stays), and the toast kit's Rune presence fades it out over 250 ms, so the `closing` state has no port.

use rune::El;

use super::placeholder::{SplitSource, WINDOW};
use crate::host::Host;
use crate::ui::floating::Toast;

/// The icon of a toast that names none (`SplitChrome.tsx:345`).
pub const DEFAULT_ICON: &str = "rectangle.split.3x1";

/// The toast of the window, while one shows.
pub fn view<S: Host>(source: &dyn SplitSource) -> Option<El> {
    let shown = source.toast(WINDOW)?;
    let mut toast =
        Toast::new(shown.title).icon(shown.icon.unwrap_or_else(|| DEFAULT_ICON.to_owned()));
    if let Some(message) = shown.message {
        toast = toast.message(message);
    }
    if let Some(action) = shown.action {
        let id = shown.id;
        // The action runs, then the toast hides (`SplitChrome.tsx:346-349`).
        toast = toast.action(action.clone(), move |s: &mut S| {
            let split = &mut s.ui_mut().split;
            split.data.log.push(format!("toast action {action}"));
            split.source_mut().hide_toast(WINDOW, id);
        });
    }
    Some(toast.build(&format!("split-toast-{}", shown.id)))
}
