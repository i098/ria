// Ported from ardia apps/browser/src/components/tabstrip/context.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! What the chips of the strip read from their strip (`context.ts`): whether the strip floats in the peek panel,
//! and the strip record.
//!
//! Changes from Ardia:
//! - The React contexts are scopes over a thread-local, as the theme scopes of `crate::ui::theme` are: the strip
//!   sets them while it builds its chips.

use std::cell::{Cell, RefCell};

use super::model::Strip;

thread_local! {
    static FLOATING: Cell<bool> = const { Cell::new(false) };
    static STRIP: RefCell<Option<Strip>> = const { RefCell::new(None) };
}

/// `FloatingStrip`: build `body` as a strip that floats (`true`) or not.
pub fn with_floating<R>(floating: bool, body: impl FnOnce() -> R) -> R {
    let before = FLOATING.with(|f| f.replace(floating));
    let out = body();
    FLOATING.with(|f| f.set(before));
    out
}

/// `useContext(FloatingStrip)`.
pub fn floating() -> bool {
    FLOATING.with(Cell::get)
}

/// `DockContext`: build `body` with `strip` as the strip of its chips.
pub fn with_strip<R>(strip: Strip, body: impl FnOnce() -> R) -> R {
    let before = STRIP.with(|s| s.replace(Some(strip)));
    let out = body();
    STRIP.with(|s| *s.borrow_mut() = before);
    out
}

/// `useContext(DockContext)`.
pub fn strip() -> Option<Strip> {
    STRIP.with(|s| s.borrow().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_holds_only_while_it_builds() {
        assert!(!floating());
        assert!(with_floating(true, floating));
        assert!(!floating());
        let chip = with_strip(
            Strip {
                chip: 40.0,
                ..Strip::default()
            },
            || strip().map(|s| s.chip),
        );
        assert_eq!(chip, Some(40.0));
        assert_eq!(strip(), None);
    }
}
