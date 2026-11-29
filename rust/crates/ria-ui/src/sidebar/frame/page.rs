// Ported from ardia apps/browser/src/components/sidebar/SidebarPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! One profile page of the sidebar (`SidebarPage.tsx`): the glow room at the top, the list, the scroll edge line
//! and the slot of the media player above the bottom.
//!
//! Changes from Ardia:
//! - The live page draws the tab list of `crate::sidebar::list`, which owns the scroll view, the docked New Tab
//!   row and the sidebar menu. A neighbour page draws the name of its profile until the rows store gives each
//!   profile its own rows.
//! - The list does not report its scroll offset yet, so the shift of A-123 (`scrollY` over `0..GLOW_ROOM -
//!   edgeLift`) stays at 0 and the edge line shows at its rest place.

use rune::{Cx, El, col, el};

use super::frame::Page;
use crate::host::Host;
use crate::media::players::sidebar_player::{sidebar_player, sidebar_player_tab};
use crate::sidebar::kit::scroll_edge::{ScrollEdge, scroll_edge_line};
use crate::sidebar::list::page_layout::GLOW_ROOM;
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, layout, use_theme};

/// `SidebarPage` (`SidebarPage.tsx:52-257`): the page of `page` at `x`, `width` points wide, as high as the page
/// area. A resting page draws nothing (`display: none`); `live` marks the current page, the only one with the
/// list and the player.
pub fn page<S: Host>(
    state: &S,
    cx: &mut Cx<S>,
    page: &Page,
    width: f32,
    x: f32,
    live: bool,
) -> Option<El> {
    if page.resting {
        return None;
    }
    let theme = use_theme();
    let inner = width - layout::SIDEBAR_INSET * 2.0;
    let body = if live {
        crate::sidebar::list::pages::view(state, cx)
    } else {
        col().w_full().px(layout::SIDEBAR_INSET).child(
            Text::new(page.name.clone())
                .size(TypeSize::Caption)
                .color(theme.roles.text_secondary)
                .build(),
        )
    };
    let mut content = col()
        .w_full()
        .h_full()
        .pt(GLOW_ROOM)
        .child(el().w_full().grow(1.0).min_h(0.0).child(body));
    if let Some(line) = scroll_edge_line(&theme, Some(&ScrollEdge::new())) {
        content = content.child(line);
    }
    if live && let Some(tab) = sidebar_player_tab() {
        content = content.children(sidebar_player::<S>(
            "sidebar-frame-player",
            &tab,
            inner,
            true,
            false,
        ));
    }
    Some(
        el().key(format!("sidebar-page-{}", page.id))
            .pin(Some(x), Some(0.0), None, Some(0.0))
            .w(width)
            .animate_layout()
            .child(
                // The empty page area: a double click toggles the New Tab bar, else opens a new tab
                // (`SidebarPage.tsx:232-235`).
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .on_double_press(|s: &mut S| {
                        let rows = &mut s.ui_mut().rows;
                        if !rows.toggle_new_tab_bar() {
                            rows.new_tab(false);
                        }
                    }),
            )
            .child(content),
    )
}
