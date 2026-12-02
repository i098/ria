// Ported from ardia apps/browser/src/components/sidebar/CompletedFooter.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The completed footer of a live folder (`CompletedFooter`): "N Completed", which opens the list of the
//! completed items of the last 24 hours while the pointer is on it and closes 250 ms after it leaves.
//!
//! Changes from Ardia:
//! - The open flag and the close timer live in the placeholder store ([`super::provider::LiveUi`]), so the
//!   poll of the module closes the list; Ardia keeps them in component state and a `setTimeout`.
//! - The pressed fill of a row is not drawn: the list rows have no press feedback in this port.

use rune::{El, el};

use super::LiveCx;
use super::provider::{LiveUi, completion_glyph, with_live};
use super::rows::glyph;
use crate::host::Host;
use crate::sidebar::kit::row::{sidebar_list_row, sidebar_row_label};
use crate::sidebar::kit::tokens::tab_row;
use crate::sidebar::rows::fold::{FoldMember, fold};
use crate::ui::primitives::text::Text;
use crate::ui::theme::layout;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;

/// The height of a completed row (`COMPLETED_ROW_HEIGHT`).
pub const COMPLETED_ROW_HEIGHT: f32 = 28.0;
/// The height of the footer row.
const FOOTER_HEIGHT: f32 = 24.0;
/// The most rows the open list shows.
const MAX_ROWS: usize = 8;

/// `CompletedFooter`; nothing while the folder has no completed item to show.
pub fn completed_footer<S: Host>(cx: &LiveCx, live: &mut LiveUi, folder_id: &str) -> El {
    let theme = &cx.theme;
    let shown: Vec<_> = live
        .completed_shown(folder_id)
        .into_iter()
        .cloned()
        .collect();
    if shown.is_empty() {
        return el();
    }
    let open = live.footer_open();
    let label = Text::new(format!("{} Completed", shown.len()))
        .size(TypeSize::Small)
        .color(theme.text_secondary)
        .build()
        .ml(tab_row::TITLE_GAP);
    let head = sidebar_list_row(
        FOOTER_HEIGHT,
        open.then_some(theme.row_hover),
        0.0,
        [
            glyph(
                "checkmark.circle",
                11.0,
                WeightName::Regular,
                theme.text_secondary,
                16.0,
            ),
            label,
        ],
    )
    .key(format!("live-completed-{folder_id}"));
    let members = shown
        .iter()
        .take(MAX_ROWS)
        .map(|c| {
            let (name, ink) = completion_glyph(c.state);
            let item_id = c.item.id.clone();
            let row = sidebar_list_row(
                COMPLETED_ROW_HEIGHT,
                None,
                space::M,
                [
                    glyph(name, 12.0, WeightName::Semibold, ink.of(&cx.colors), 16.0),
                    sidebar_row_label(
                        &c.item.title,
                        theme.text_secondary,
                        WeightName::Regular,
                        true,
                        false,
                    )
                    .ml(tab_row::TITLE_GAP),
                ],
            )
            .opacity(0.75)
            .role("button")
            .label(c.item.title.clone())
            .on_press(move |_: &mut S| with_live(|l| l.open_item(&item_id, false)));
            FoldMember {
                key: format!("done-{}", c.item.id),
                node: row,
                ghost: false,
                kept: false,
            }
        })
        .collect();
    let list = fold(
        &format!("completed-{folder_id}"),
        !open,
        members,
        COMPLETED_ROW_HEIGHT,
        None,
    );
    el().w_full()
        .on_hover_change(|_: &mut S, on, tx: &mut rune::Tx| {
            with_live(|l| {
                l.set_footer_hovered(on);
                super::schedule(l, tx);
            })
        })
        .child(
            rune::col().w_full().child(head).child(
                el().w_full()
                    .pt(if open { layout::row_gap() } else { 0.0 })
                    .child(list),
            ),
        )
}
