// Ported from ardia apps/browser/src/components/sidebar/LiveFolderBlock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The block of a live folder (`LiveFolderBlock`, `LiveFolderBlock.tsx:44-94`): the group box, the header and
//! the fold of its rows, its note, its stray tabs and its completed footer.
//!
//! Changes from Ardia:
//! - The drag kit does not wrap the block here: `useDragItem` and `useDragFolded` belong to `sidebar-drag`, and
//!   the frame route embeds the block in it.
//! - The rows of a live folder have different heights (a section label, a stack with its members, the
//!   completed footer), and the kit fold sets one row height. The body here folds the same way, on the fold
//!   spring and the `curve.enter` fade of `SIDEBAR_MOTION.fold` (A-108, A-109), with each member at its own
//!   height; the active row stays (`keep`, A-114).

use rune::{El, Spring, Transition, col, el};

use super::LiveCx;
use super::completed::completed_footer;
use super::header::folder_header;
use super::item::live_item_row;
use super::provider::{FolderRow, LiveFolderStore, LiveUi, PAGE_SIZE, error_text, folder_rows};
use super::rows::{more_row, note_row, section_title, stack_row};
use crate::host::Host;
use crate::sidebar::kit::geometry::{
    GROUP_BORDER, GROUP_RADIUS, LIVE_FOLDER_BOX_PAD, LIVE_FOLDER_HEADER_MARGIN, LIVE_FOLDER_PAD,
};
use crate::sidebar::kit::hover::hover_card_fade;
use crate::sidebar::kit::tokens::{group_box_at_rest, group_surface, sidebar_motion};
use crate::sidebar::rows::tab_row_view::tab_row;
use crate::ui::motion::curve;
use crate::ui::theme::layout;
use ria_state::live::{FolderStatusState, LiveFolderKind};

/// One member of the body: its key, its node, and whether it stays while the block is folded.
struct Member {
    key: String,
    node: El,
    kept: bool,
}

/// `FolderNote` (`LiveFolderBlock.tsx:114-123`): loading, the error, the hidden count, or the empty note.
fn folder_note<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    kind: LiveFolderKind,
) -> El {
    let status = live.status(folder_id).cloned();
    let hidden = live.hidden(folder_id).len();
    let loading = match &status {
        None => true,
        Some(s) => {
            s.state == FolderStatusState::Initializing
                || (s.state == FolderStatusState::Updating && s.last_fetch.is_none())
        }
    };
    if loading {
        return note_row::<S>(cx, live, folder_id, "Loading…", None, true, None);
    }
    if let Some(error) = status.and_then(|s| s.error) {
        let message = error.message.clone();
        let text = error_text(error.kind, error.source);
        let press: super::rows::NotePress<S> =
            Box::new(move |s: &mut S| super::header::fix_error(s, Some(&message)));
        return note_row::<S>(
            cx,
            live,
            folder_id,
            &text,
            Some("exclamationmark.triangle.fill"),
            false,
            Some(press),
        );
    }
    if hidden > 0 {
        let text = format!("{hidden} hidden until you refresh");
        let press: super::rows::NotePress<S> =
            Box::new(|_: &mut S| super::provider::with_live(|l| l.refresh()));
        return note_row::<S>(cx, live, folder_id, &text, None, false, Some(press));
    }
    let text = match kind {
        LiveFolderKind::PullRequests => "No open pull requests",
        LiveFolderKind::Documents => "No recent documents",
    };
    note_row::<S>(cx, live, folder_id, text, None, false, None)
}

/// `FolderRowView` (`LiveFolderBlock.tsx:96-107`).
fn folder_row_view<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    row: &FolderRow,
) -> El {
    match row {
        FolderRow::Header { title, .. } => section_title(cx, title),
        FolderRow::More { section, count, .. } => {
            more_row::<S>(cx, live, folder_id, section, *count)
        }
        FolderRow::Stack {
            id, repo, items, ..
        } => stack_row::<S>(cx, live, folder_id, id, repo, items),
        FolderRow::Item { item, .. } => live_item_row::<S>(cx, live, folder_id, item, false),
    }
}

/// The layout spring of the fold: `SIDEBAR_MOTION.fold` with no bounce, as the kit fold.
fn fold_spring() -> Spring {
    Spring::new(sidebar_motion::FOLD / 1000.0, 0.0)
}

/// The body of the block: every member folds to no height and no opacity, except a kept one.
fn fold_body(key: String, collapsed: bool, members: Vec<Member>, pad_bottom: f32) -> El {
    let gap = layout::row_gap();
    let fade = curve::ENTER.tween(sidebar_motion::FOLD);
    let folding = collapsed && !members.iter().any(|m| m.kept);
    let slots = members.into_iter().map(|Member { key, node, kept }| {
        let slot = el().key(key).w_full().child(node);
        if !collapsed || kept {
            return slot.opacity(1.0).opacity_motion(fade);
        }
        slot.h(0.0)
            .mb(-gap)
            .opacity(0.0)
            .opacity_motion(fade)
            .clip_rounded(0.0)
            .inert()
    });
    let body = col()
        .key(key)
        .w_full()
        .gap(gap)
        .pt(gap)
        .pb(if folding { 0.0 } else { pad_bottom })
        .motion(fold_spring())
        .transition(Transition::none())
        .children(slots);
    if folding {
        body.h(0.0).pt(0.0).clip_rounded(0.0)
    } else {
        body
    }
}

/// The block of the folder `folder_id`, or `None` when the store has no such folder.
pub fn live_folder_block<S: Host>(cx: &LiveCx, live: &mut LiveUi, folder_id: &str) -> Option<El> {
    let folder = live.folders.iter().find(|f| f.id == folder_id)?.clone();
    let collapsed = folder.collapsed;
    let items = live.items(folder_id).to_vec();
    let rows = folder_rows(&folder, &items, live.show_all(), PAGE_SIZE);
    let strays = live.strays.clone();
    let active_item = live.active_item().map(str::to_owned);
    let active_stray = live.active_tab.clone().filter(|tab| strays.contains(tab));
    let completed = !live.completed_shown(folder_id).is_empty();

    let mut members: Vec<Member> = if rows.is_empty() {
        vec![Member {
            key: "note".into(),
            node: folder_note::<S>(cx, live, folder_id, folder.kind),
            kept: false,
        }]
    } else {
        rows.iter()
            .map(|row| {
                let kept = match row {
                    FolderRow::Item { item, .. } => {
                        active_item.as_deref() == Some(item.id.as_str())
                    }
                    FolderRow::Stack { items, .. } => items
                        .iter()
                        .any(|i| active_item.as_deref() == Some(i.id.as_str())),
                    _ => false,
                };
                Member {
                    key: row.key().to_owned(),
                    node: folder_row_view::<S>(cx, live, folder_id, row),
                    kept,
                }
            })
            .collect()
    };
    for id in &strays {
        members.push(Member {
            key: format!("stray:{id}"),
            node: tab_row::<S>(&cx.rows, id),
            kept: active_stray.as_deref() == Some(id.as_str()),
        });
    }
    if completed {
        members.push(Member {
            key: "completed".into(),
            node: completed_footer::<S>(cx, live, folder_id),
            kept: false,
        });
    }

    let header = folder_header::<S>(cx, live, folder_id, collapsed)?;
    let color = live.color(folder_id);
    let surface = group_surface(color, &cx.tokens);
    let box_key = format!("box:{folder_id}");
    let box_shown = live.hovered(&box_key) || group_box_at_rest(color);
    let group_box = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(GROUP_RADIUS)
        .fill(surface.fill)
        .border(GROUP_BORDER, surface.stroke)
        .opacity(if box_shown { 1.0 } else { 0.0 })
        .opacity_motion(hover_card_fade())
        .inert();
    let body = fold_body(
        format!("live-body-{folder_id}"),
        collapsed,
        members,
        LIVE_FOLDER_PAD,
    );
    Some(
        col()
            .key(format!("live-folder-{folder_id}"))
            .w_full()
            .py(GROUP_BORDER)
            .px(LIVE_FOLDER_BOX_PAD)
            .on_hover_change(move |_: &mut S, on, _: &mut rune::Tx| {
                super::provider::with_live(|l| l.set_hovered(&box_key, on))
            })
            .child(group_box)
            .child(el().w_full().mx(LIVE_FOLDER_HEADER_MARGIN).child(header))
            .child(body),
    )
}
