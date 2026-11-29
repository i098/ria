// Ported from ardia apps/browser/src/components/bookmarks/FolderTree.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The folder tree of the bookmark dialogs and of the bookmarks page: both roots, nested folders with a chevron
//! that opens and closes their child folders.
//!
//! Changes from Ardia:
//! - The open folders live in the caller's state (`expanded`), and the rows come from
//!   [`super::source::folder_rows`]; Ardia keeps them in `useState` and a memo.
//! - `wrapRow` has no prop: a caller that wraps rows draws them with [`tree_row`] itself.
//! - The hover fill is Rune's hover overlay of the row.

use std::collections::BTreeSet;
use std::rc::Rc;

use rune::{Color, El, col, el, row};

use super::source::FolderRow;
use crate::ui::controls::button::press_scale;
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{RadiusName, WeightName, radius, space, use_theme};

/// `folderTree` (`components/bookmarks/tokens.ts:6`).
pub mod tokens {
    pub const INDENT: f32 = 16.0;
    pub const INSET: f32 = crate::ui::theme::space::XS;
    pub const CHEVRON_BOX: f32 = 16.0;
    pub const CHEVRON: f32 = 9.0;
    pub const FOLDER_ICON: f32 = 13.0;
    pub const FOLDER_BOX: f32 = 18.0;
}

/// `folderTreeInk.selectedChevron` (`tokens.ts:4`): `#FFFFFFCC`.
const SELECTED_CHEVRON: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.8,
};

/// A press on a row or on its chevron, with the id of the folder.
pub type OnFolder<S> = Rc<dyn Fn(&mut S, &str)>;

/// `FolderTree` (`FolderTree.tsx:39-89`).
pub fn folder_tree<S: 'static>(
    rows: &[FolderRow],
    selected: Option<&str>,
    expanded: &BTreeSet<String>,
    row_height: f32,
    on_select: OnFolder<S>,
    on_toggle: OnFolder<S>,
) -> El {
    col().w_full().children(rows.iter().map(|r| {
        tree_row(
            r,
            row_height,
            selected == Some(r.id.as_str()),
            expanded.contains(&r.id),
            on_select.clone(),
            on_toggle.clone(),
        )
    }))
}

/// `FolderTreeRow` (`FolderTree.tsx:91-152`).
pub fn tree_row<S: 'static>(
    r: &FolderRow,
    height: f32,
    selected: bool,
    expanded: bool,
    on_select: OnFolder<S>,
    on_toggle: OnFolder<S>,
) -> El {
    let roles = &use_theme().roles;
    let slot = el().w(tokens::CHEVRON_BOX).h(height).center();
    // A leaf keeps the slot, with no chevron and no press (`disabled={!row.hasChildren}`).
    let slot = if r.has_children {
        let ink = if selected {
            SELECTED_CHEVRON
        } else {
            roles.text_secondary
        };
        let name = if expanded {
            "chevron.down"
        } else {
            "chevron.right"
        };
        let chevron = el()
            .size(tokens::CHEVRON_BOX, tokens::CHEVRON_BOX)
            .center()
            .child(symbol(name, tokens::CHEVRON, WeightName::Semibold, ink));
        let id = r.id.clone();
        // A-158: the press spring runs only on a row with children.
        press_scale(
            slot.key(format!("folder-toggle-{}", r.id))
                .role("button")
                .label(if expanded { "Collapse" } else { "Expand" })
                .focusable(true)
                .expanded(expanded)
                .on_press(move |s: &mut S| on_toggle(s, &id))
                .child(chevron),
            true,
            button_motion::ICON_PRESS_SCALE,
        )
    } else {
        slot
    };
    let icon_ink = if selected {
        roles.on_accent
    } else {
        roles.icon
    };
    let folder = el()
        .size(tokens::FOLDER_BOX, tokens::FOLDER_BOX)
        .center()
        .child(symbol(
            "folder",
            tokens::FOLDER_ICON,
            WeightName::Regular,
            icon_ink,
        ));
    let title = if selected {
        Text::new(r.title.clone()).tone(|r| r.on_accent)
    } else {
        Text::new(r.title.clone())
    };
    let id = r.id.clone();
    let mut line = row()
        .key(format!("folder-row-{}", r.id))
        .role("treeitem")
        .label(r.title.clone())
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .h(height)
        .radius(radius(RadiusName::Control))
        .center_y()
        .pl(tokens::INSET + r.depth as f32 * tokens::INDENT)
        .pr(space::M)
        .on_press(move |s: &mut S| on_select(s, &id))
        .child(slot)
        .child(folder)
        .child(title.lines(1).build().grow(1.0).min_w(0.0).ml(space::S));
    line = if selected {
        line.fill(roles.form_accent)
    } else {
        line.hover(roles.row_hover)
    };
    line
}
