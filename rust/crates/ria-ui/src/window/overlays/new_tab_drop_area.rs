// Ported from ardia apps/browser/src/components/window/NewTabDropArea.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The drop area of the new tab page (`NewTabDropArea.tsx:5-12`): while it accepts, a drop opens the dropped
//! items in the tab.
//!
//! Changes from Ardia: Ardia's area takes links and text. Rune reports file drags only (`El::on_drop_files`), so
//! this area takes dropped files and opens them in the tab through the same `openDroppedInTab`.
//! shortcut: links and text need a Rune drop API for them; take them, and stop taking files, when Rune has it.

use std::path::PathBuf;

use rune::{El, Tx, el};

use super::state::with_store_mut;
use super::tab_drop_area::DroppedItem;

/// `child` in an area that opens drops in `tab` while `accepting`.
pub fn new_tab_drop_area<S: 'static>(tab: &str, accepting: bool, child: El) -> El {
    let area = el().w_full().grow(1.0).child(child);
    if !accepting {
        return area;
    }
    let tab = tab.to_string();
    area.on_drop_files(move |_: &mut S, paths: &[PathBuf], _: &mut Tx| {
        let items: Vec<_> = paths.iter().map(|path| DroppedItem::file(path)).collect();
        with_store_mut(|store| store.open_dropped_in_tab(&tab, &items));
    })
}
