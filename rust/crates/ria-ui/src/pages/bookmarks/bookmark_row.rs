// Ported from ardia apps/browser/src/components/pages/BookmarkRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `BookmarkRow` (`BookmarkRow.tsx`): one link or folder of the list, with its favicon or folder symbol, its title,
//! its host, child count or folder path, and the more-actions button that shows on hover.
//!
//! Changes from Ardia:
//! - One Rune `on_drag` takes the press, the double click and the drag of the row (`Drag::clicks`), where Ardia
//!   has a `PanResponder`, a `Pressable` and `onDoubleClick`. A press that moves less than the drag threshold
//!   (`BookmarkRow.tsx:64`) selects the row when it comes up; a second one opens it.
//! - The row reports its drawn rectangle as a drop target through `on_drawn_layout`, not a `ref`.
//! - The dragged row follows the pointer with Rune's `offset` and comes back with no animation (A-211).
//! - The row reads the page's state from a [`RowContext`]; the page passes its actions as [`Actions`].

use ria_state::browser::BookmarkNode;
use rune::{Drag, El, Mods, Phase, PopupAnchor, Tx, el, row};

use super::drop_targets::Rect;
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::pages::layout::host_label;
use crate::pages::layout::tokens::bookmark_list::{
    DRAG_OPACITY, FOLDER_ICON, FOLDER_ICON_BOX, ROW,
};
use crate::pages::layout::tokens::pages_colors;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{RadiusName, TypeSize, radius};
use crate::ui::theme::{Theme, WeightName, space};

/// `onMoveShouldSetPanResponder` (`BookmarkRow.tsx:64`): the travel that starts a drag.
const DRAG_DY: f32 = 4.0;
const DRAG_DX: f32 = 8.0;

/// The key of the row of `id`.
pub fn row_key(id: &str) -> String {
    format!("bookmark-row-{id}")
}

/// What the page does for a row. The page draws the list, so the row takes its actions from the page.
pub struct Actions<S> {
    /// `onSelect`: a click, with the modifiers it had.
    pub select: fn(&mut S, &str, Mods, &mut Tx),
    /// The double click: a folder opens in the page, a link in the current tab.
    pub activate: fn(&mut S, &str),
    /// The middle click: a link opens in the background.
    pub middle: fn(&mut S, &str),
    /// The row menu, from the more-actions button or a secondary press.
    pub menu: fn(&mut S, &str, PopupAnchor, &mut Tx),
    /// `onDragStart`.
    pub drag_start: fn(&mut S, &str),
    /// `onDragMove`: the vertical travel and the pointer in window points.
    pub drag_move: fn(&mut S, f32, [f32; 2]),
    /// `onDragEnd`: the pointer, or `None` for a cancelled drag.
    pub drag_end: fn(&mut S, Option<[f32; 2]>),
    /// The drawn rectangle of the row, for the drop targets.
    pub report: fn(&mut S, &str, Rect),
}

impl<S> Clone for Actions<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for Actions<S> {}

/// What a row reads from the page when the list builds it.
pub struct RowContext<'a, S> {
    pub theme: &'a Theme,
    pub favicons: &'a PlaceholderFavicons,
    pub profile_id: &'a str,
    pub actions: Actions<S>,
    pub selected: bool,
    /// The drop goes into this folder.
    pub highlighted: bool,
    /// The vertical travel of the drag that moves this row.
    pub dragged: Option<f32>,
    /// The folder path of a search result (`showPath`).
    pub path: Option<String>,
}

/// `plural(n, word)` (`state/browser/model.ts:219-221`).
pub fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// The press, double click and drag of the row of `id` (`BookmarkRow.tsx:61-85,103-105`).
fn on_drag<S: Host>(
    actions: Actions<S>,
    id: String,
) -> impl Fn(&mut S, &mut Drag, &mut Tx) + 'static {
    move |s: &mut S, d: &mut Drag, tx: &mut Tx| match d.phase {
        Phase::Down => d.data = 0.0,
        Phase::Move => {
            if d.data == 0.0 && (d.dy.abs() > DRAG_DY || d.dx.abs() > DRAG_DX) {
                d.data = 1.0;
                (actions.drag_start)(s, &id);
            }
            if d.data != 0.0 {
                (actions.drag_move)(s, d.dy, d.window_point());
            }
        }
        Phase::Up if d.data != 0.0 => {
            let at = (!d.cancelled()).then(|| d.window_point());
            (actions.drag_end)(s, at);
        }
        Phase::Up if d.cancelled() => {}
        Phase::Up if d.clicks >= 2 => (actions.activate)(s, &id),
        Phase::Up => {
            let mods = tx.mods();
            (actions.select)(s, &id, mods, tx)
        }
    }
}

/// `BookmarkRow` (`BookmarkRow.tsx:94-127`): the row of `node`.
pub fn bookmark_row<S: Host>(node: &BookmarkNode, cx: &RowContext<S>) -> El {
    let actions = cx.actions;
    let theme = cx.theme;
    let colors = pages_colors(theme);
    let (id, title, detail, icon) = match node {
        BookmarkNode::Url {
            id,
            title,
            url,
            favicon: image,
            ..
        } => {
            let mut props = FaviconProps::new(url.clone());
            props.favicon = image.clone();
            props.profile_id = Some(cx.profile_id.to_owned());
            let title = if title.is_empty() { url } else { title };
            (
                id,
                title.clone(),
                host_label(url),
                favicon(cx.favicons, &props),
            )
        }
        BookmarkNode::Folder {
            id,
            title,
            children,
            ..
        } => {
            let icon = el()
                .size(FOLDER_ICON_BOX, FOLDER_ICON_BOX)
                .center()
                .child(symbol(
                    "folder",
                    FOLDER_ICON,
                    WeightName::Regular,
                    theme.icon,
                ));
            (id, title.clone(), plural(children.len(), "item"), icon)
        }
    };
    let detail = cx.path.clone().unwrap_or(detail);

    let menu_key = format!("{}-more", row_key(id));
    let (button_id, button_key) = (id.clone(), menu_key.clone());
    let more = IconButton::new("ellipsis")
        .size(IconSize::L)
        .tooltip("More actions")
        .build(theme, &Lit::new(false), |_: &mut S, _| {}, None)
        .key(menu_key)
        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
            (actions.menu)(s, &button_id, PopupAnchor::Key(button_key.clone()), tx)
        })
        .group_opacity(0.0, 1.0);

    let (menu_id, middle_id, report_id) = (id.clone(), id.clone(), id.clone());
    let mut body = row()
        .w_full()
        .h(ROW)
        .radius(radius(RadiusName::Tile))
        .items_center()
        .px(space::ML)
        .gap(space::ML)
        .label(title.clone())
        .hover_group()
        .on_drag(on_drag(actions, id.clone()))
        .on_middle_press(move |s: &mut S, _: &mut Tx| (actions.middle)(s, &middle_id))
        .on_secondary_press(move |s: &mut S, at, tx: &mut Tx| {
            (actions.menu)(s, &menu_id, PopupAnchor::from(at), tx)
        })
        .child(icon)
        .child(Text::new(title).lines(1).build().shrink())
        .child(
            Text::new(detail)
                .size(TypeSize::Small)
                .tone(|r| r.text_tertiary)
                .lines(1)
                .build()
                .grow(1.0)
                .shrink(),
        )
        .child(more);
    body = if cx.selected {
        body.fill(colors.row_selected)
    } else if cx.highlighted {
        body.fill(colors.drop_target)
    } else {
        body.hover(theme.row_hover)
    };

    let frame = el()
        .key(row_key(id))
        .w_full()
        .h(ROW)
        .child(body)
        .on_drawn_layout_tx(move |s: &mut S, rect, tx| {
            (actions.report)(s, &report_id, rect);
            tx.live_only();
        });
    match cx.dragged {
        Some(dy) => frame.offset(0.0, dy).raise().opacity(DRAG_OPACITY),
        None => frame,
    }
}

#[cfg(test)]
mod tests {
    use super::plural;

    #[test]
    fn plural_counts() {
        assert_eq!(plural(1, "item"), "1 item");
        assert_eq!(plural(0, "item"), "0 items");
    }
}
