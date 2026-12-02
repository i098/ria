// Ported from ardia apps/browser/src/components/bookmarks/DialogParts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `FolderPicker`: the folder tree in a scrolling field frame.

use rune::{El, ScrollSpec, col};

use super::folder_tree::{OnFolder, folder_tree};
use super::source::{DialogUi, folder_rows, with_source};
use crate::ui::primitives::Frame;
use crate::ui::theme::{RadiusName, radius, space};

/// `folderPicker` (`components/bookmarks/tokens.ts:8`).
pub mod tokens {
    pub const HEIGHT: f32 = 180.0;
    pub const ROW: f32 = 24.0;
}

/// `FolderPicker` (`DialogParts.tsx:6-15`) over the selection and the open folders of `ui`.
pub fn folder_picker<S: 'static>(
    ui: &DialogUi,
    on_select: OnFolder<S>,
    on_toggle: OnFolder<S>,
) -> El {
    let (b, roots) = with_source(|s| (s.bookmarks(), s.roots()));
    let mut content = col().w_full().padding(space::XS);
    if let Some(roots) = roots {
        let rows = folder_rows(&b, &roots, &ui.expanded);
        content = content.child(folder_tree(
            &rows,
            ui.folder.as_deref(),
            &ui.expanded,
            tokens::ROW,
            on_select,
            on_toggle,
        ));
    }
    let viewport = col()
        .key("folder-picker")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content);
    Frame::new()
        .radius(RadiusName::Tile)
        .fill(|r| r.field)
        .border(|r| r.field_border)
        .build()
        .w_full()
        .h(tokens::HEIGHT)
        .clip_rounded(radius(RadiusName::Tile))
        .child(viewport)
}
