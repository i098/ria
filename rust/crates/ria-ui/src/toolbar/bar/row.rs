// Ported from ardia apps/browser/src/components/toolbar/useToolbarRow.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `useToolbarRow`: the regular or the compact row, by the Compact Toolbar setting.
//!
//! Changes from Ardia: the hook reads the setting where it draws; Rune has no hook, so [`with_store_row`] runs a
//! build under the row of the store, and every kit control inside it reads that row through `use_toolbar_row`.

use crate::ui::theme::scope::with_toolbar_row;
use crate::ui::theme::{ToolbarRow, ToolbarRowKind, use_toolbar_row};

use super::state::with_store;

/// The kind of row for the Compact Toolbar setting (`toolbarRowOf`).
pub fn row_kind(compact: bool) -> ToolbarRowKind {
    if compact {
        ToolbarRowKind::Compact
    } else {
        ToolbarRowKind::Regular
    }
}

/// `useToolbarRow` (useToolbarRow.ts:5): run `body` under the row of the store's setting and give it the row.
pub fn with_store_row<R>(body: impl FnOnce(ToolbarRow) -> R) -> R {
    let compact = with_store(|s| s.compact_toolbar());
    with_toolbar_row(row_kind(compact), || body(use_toolbar_row()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::TOOLBAR_ROWS;

    #[test]
    fn the_setting_picks_the_row() {
        assert_eq!(
            with_toolbar_row(row_kind(true), use_toolbar_row),
            TOOLBAR_ROWS[1]
        );
        assert_eq!(
            with_toolbar_row(row_kind(false), use_toolbar_row),
            TOOLBAR_ROWS[0]
        );
    }
}
