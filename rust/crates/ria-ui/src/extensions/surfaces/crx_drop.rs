// Ported from ardia apps/browser/src/components/extensions/CrxDropArea.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `CrxDropArea`: the page area of a window takes dropped extension packages, except in a private window.
//!
//! Changes from Ardia: Rune reports file drags only, and only the drop carries the paths (`El::on_drop_files`), so
//! the final drop phase with its file items is the one call there is. `accepts="extensionPackages"` is
//! [`is_crx`]; the hover sets the fixture's `drop_over` so the screen can show the drag.

use rune::El;

use super::fixture::{is_crx, update};

/// `CrxDropArea` around `child`; `private` windows draw `child` alone.
pub fn crx_drop_area<S: 'static>(private: bool, child: El) -> El {
    if private {
        return child;
    }
    child
        .accepts_files(is_crx)
        .on_drop_hover(|_: &mut S, over, _| update(|f| f.drop_over = over))
        .on_drop_files(|_: &mut S, paths, _| {
            update(|f| f.drop_crx(paths));
        })
}
