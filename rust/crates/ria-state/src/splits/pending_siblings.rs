// Ria original, no Ardia source.

//! The sibling helpers that the `splits` folder calls and that their own slices have not ported yet.
//!
//! Each function names its Ardia source. A sibling slice replaces the body of its function and deletes it from here;
//! until then a replay that reaches one stops at its `todo!` and is listed in `rust/replay/splits/PENDING.md`.
//! This file holds no logic of its own.

/// `noteSplit` (`telemetry/usage.ts`).
pub fn note_split(kind: &str) {
    todo!("telemetry: noteSplit({kind})")
}

/// `returnFocusToPage` (`sidebar/actions.ts`).
pub fn return_focus_to_page(window_id: &str) {
    todo!("sidebar: returnFocusToPage({window_id})")
}

/// `showMenu` (`platform/menus.ts`) with the split menu: the platform call is not in `PlatformCall` yet.
pub fn show_split_menu(tab_id: &str) {
    todo!("platform: showMenu for showSplitMenu({tab_id})")
}
