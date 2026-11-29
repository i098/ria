// Ported from ardia apps/browser/src/components/plugins/PluginSidebarViews.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginSidebarViews` (PluginSidebarViews.tsx:10-42): the sidebar sections plugins contribute, each a row with
//! a chevron over its surface.
//!
//! Changes from Ardia:
//! - A view shows a mounted case of the surface gallery ([`plugin_surface`]), since no plugin runs yet.
//! - Whether a section is open lives in the fixture (`closed_views`), not in component state.

use rune::{El, Tx, col, el, row};

use super::fixture::{SidebarEntry, fixture, update};
use crate::host::Host;
use crate::plugins::surface_kit::surface::plugin_surface;
use crate::plugins::surface_kit::tokens::{CHEVRON, ICON, ICON_BOX};
use crate::ui::primitives::{ListRow, Text, symbol};
use crate::ui::theme::{ColorRoles, WeightName, layout, space, use_theme};

/// `PluginSidebarViews` (PluginSidebarViews.tsx:10-21): nothing in a window that may not show plugin chrome.
pub fn plugin_sidebar_views<S: Host>(state: &S, window: &str) -> El {
    let f = fixture();
    if !f.eligible(window) || f.sidebar_views.is_empty() {
        return el();
    }
    col()
        .w_full()
        .gap(space::XS)
        .children(f.sidebar_views.iter().map(|v| section::<S>(state, v)))
}

/// `SidebarViewSection` (PluginSidebarViews.tsx:23-38): open at first; a press flips the chevron and the surface.
fn section<S: Host>(state: &S, view: &SidebarEntry) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let f = fixture();
    let id = format!("{}:{}", view.plugin, view.view.id);
    let open = !f.closed_views.contains(&id);
    let row_key = format!("plugin-sidebar-view-{id}");
    let hovered = f.hovered.as_deref() == Some(row_key.as_str());
    let icon = Some(view.view.icon.as_str())
        .filter(|i| !i.is_empty())
        .unwrap_or("puzzlepiece");
    let chevron = if open {
        "chevron.down"
    } else {
        "chevron.right"
    };
    let head = ListRow::new()
        .height(layout::row_height())
        .hovered(hovered)
        .build(|_| {
            row()
                .w_full()
                .center_y()
                .child(el().size(ICON_BOX / 1.5, ICON_BOX).center().child(symbol(
                    chevron,
                    CHEVRON,
                    WeightName::Semibold,
                    roles.text_tertiary,
                )))
                .child(el().size(ICON_BOX, ICON_BOX).center().child(symbol(
                    icon,
                    ICON,
                    WeightName::Regular,
                    roles.icon,
                )))
                .child(
                    Text::new(view.view.title.clone())
                        .lines(1)
                        .weight(WeightName::Medium)
                        .tone(|r: &ColorRoles| r.text_secondary)
                        .build()
                        .grow(1.0)
                        .shrink(),
                )
        })
        .key(row_key.clone())
        .role("button")
        .label(view.view.title.clone())
        .expanded(open)
        .on_press(move |_: &mut S| {
            update(|f| {
                if !f.closed_views.remove(&id) {
                    f.closed_views.insert(id.clone());
                }
            })
        })
        .on_hover_change(move |_: &mut S, on, _: &mut Tx| {
            update(|f| {
                if on {
                    f.hovered = Some(row_key.clone());
                } else if f.hovered.as_deref() == Some(row_key.as_str()) {
                    f.hovered = None;
                }
            })
        });
    let ui = &state.ui().surface_kit;
    let surface = open
        .then(|| plugin_surface::<S>(ui, &theme, view.case.unwrap_or_else(|| ui.sidebar_case())));
    col().w_full().child(head).children(surface)
}
