// Ported from ardia apps/browser/src/components/sidebar/HoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab and group hover card of the sidebar (issue #233): the tab card with its actions, the folder peek and
//! the group panel, over the placeholder stores of [`placeholder`]. This file draws the route and gives the card
//! its content.
//!
//! Changes from Ardia:
//! - The route draws a sidebar-width panel of placeholder rows, one per [`CardKind`], with the card of the first
//!   row open. Resting on a row opens its card through the hover store.
//! - The files form no cycle: this file reads each of them, [`tab_card`] and [`group_panel`] read [`card`] and
//!   [`placeholder`] only, and [`card`] reads [`placeholder`] only.

pub mod address;
pub mod card;
pub mod group_panel;
pub mod placeholder;
pub mod summary;
pub mod tab_card;

use rune::{Cx, El, TextEdit, Tx, col, el};

use self::card::{
    CardState, Content, FALLBACK_WINDOW, HOST_KEY, act, card_frame, content_for, row_origin,
    with_state,
};
use self::placeholder::{CardKind, CardWindow, ROW_HEIGHT, ROW_INSET, ROWS_TOP, WINDOW};

use crate::host::Host;
use crate::sidebar::kit::hover::{Point, RowPointer, hover_card_origin, hover_card_shell};
use crate::sidebar::kit::labels::section_label;
use crate::sidebar::kit::placeholder::{HoverFeed, RowAnchors, anchor};
use crate::sidebar::kit::row::{sidebar_list_row, sidebar_row_label};
use crate::ui::theme::look::WeightName;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// A placeholder row of the sidebar panel: resting on it opens the card of its kind, and a press dismisses the
/// card (`hover.ts:181-187`).
fn placeholder_row<S: Host>(st: &mut CardState, index: usize, kind: CardKind) -> El {
    let theme = use_theme();
    let (x, y) = row_origin(index);
    let width = st.fixture.sidebar_width - ROW_INSET * 2.0;
    let target = kind.target();
    st.store.register_row(
        WINDOW,
        &target.id,
        anchor(x as f64, y as f64, width as f64, ROW_HEIGHT as f64),
    );
    let label = sidebar_row_label(
        kind.title(),
        theme.text_tab,
        WeightName::Regular,
        false,
        false,
    );
    sidebar_list_row(ROW_HEIGHT, None, space::XS, [label])
        .w(width)
        .hover(theme.row_hover)
        .key(format!("hover-card-row-{index}"))
        .on_hover_change(move |s: &mut S, inside, tx: &mut Tx| {
            let target = target.clone();
            act(s, tx, |st| {
                let height = st.window[1];
                let row = st.rows[index].clone();
                if inside {
                    let player = st.fixture.media_controls(&target.id);
                    let pointer = RowPointer {
                        window_id: WINDOW.into(),
                        target: Some(target),
                        on_current_page: true,
                        away: false,
                        player,
                        // The store measures from the bottom of the hover space, as a screen point does.
                        at: st.pointer.map(|p| Point {
                            x: p.x,
                            y: height - p.y,
                        }),
                    };
                    row.enter(&mut st.store, &pointer);
                } else {
                    row.leave(&mut st.store);
                }
            });
        })
        .on_press_tx(move |s: &mut S, tx: &mut Tx| act(s, tx, |st| st.store.dismiss_hover()))
}

/// The screen of `Route::SidebarHoverCard`: a sidebar-width panel of placeholder rows, and the card in a
/// full-window host over it (`HoverCard.tsx:55-61`).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let window = cx
        .layout(HOST_KEY)
        .map_or(FALLBACK_WINDOW, |[_, _, w, h]| [w, h]);
    with_state(|st| {
        st.window = window;
        st.store.set_hover_space(WINDOW, window[1]);
        note_field(st, &state.ui().hover_card.query);
        st.advance();
        let mut panel = col()
            .w(st.fixture.sidebar_width)
            .h_full()
            .pt(ROWS_TOP - 30.0)
            .px(ROW_INSET)
            .fill(theme.panel)
            .child(section_label(
                &theme,
                "Hover cards",
                space::XS,
                0.0,
                space::M,
                None,
            ));
        for (index, kind) in CardKind::ALL.into_iter().enumerate() {
            panel = panel.child(placeholder_row::<S>(st, index, kind));
        }
        let mut host = el()
            .key(HOST_KEY)
            .w_full()
            .h_full()
            .on_pointer_move(|_: &mut S, p| {
                with_state(|st| st.pointer = Some(Point { x: p.x, y: p.y }));
            })
            .child(panel);
        if let Some(body) = content(state, st, window) {
            host = host.child(
                el().key("hover-card-overlay")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .child(hover_card_shell(&st.motion, body)),
            );
        }
        host
    })
}

/// Notes the field of the panel: a change of its query holds or frees the card, and a lost focus is a blur.
fn note_field(st: &mut CardState, query: &TextEdit) {
    if query.focused {
        st.panel.saw_focus = true;
    } else if st.panel.saw_focus {
        group_panel::field_blurred(st);
    }
    let text = query.text.trim();
    if text != st.seen_query {
        st.seen_query = text.to_owned();
        group_panel::query_changed(st, text);
    }
}

/// The content of the card that the fade draws (`HoverContent`, `HoverCard.tsx:64-71`).
fn content<S: Host>(state: &S, st: &CardState, window: [f32; 2]) -> Option<El> {
    let target = st.motion.drawn()?.clone();
    let hover = st.store.hover().filter(|h| h.id == target.id);
    // A card that fades out keeps the anchor that it opened at.
    let anchor = hover
        .map(|h| h.anchor)
        .or_else(|| st.store.measure_row(WINDOW, &target.id))?;
    let at = hover_card_origin(&anchor, card_frame(&st.fixture, window[0]));
    match content_for(&target) {
        Content::Tab(id) => tab_card::tab_card::<S>(&st.fixture, &id, at),
        Content::Folder(id) => tab_card::folder_peek::<S>(&st.fixture, &id, at),
        Content::Group(id) => group_panel::group_panel(state, st, &id, at, window[1], st.now_ms()),
    }
}

#[cfg(test)]
mod tests;
