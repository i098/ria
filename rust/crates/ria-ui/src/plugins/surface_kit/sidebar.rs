// Ported from ardia apps/browser/src/components/plugins/SurfaceSidebar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sidebar view of a plugin: its header, collapsible sections and indented items.
//!
//! Changes from Ardia:
//! - The collapse of a section and the open state of an item are flips of their default, kept in
//!   [`super::fixture::SurfaceKitUi::flipped`] under the node key, in place of `useState`.
//! - The row height is the surface row height, as Ardia's `layout.rowHeight`.

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};
use rune::{El, Tx, col, el, row};

use super::basics::{
    context_menu, loading_spinner, menu_button, primary, secondary, surface_icon, tertiary,
};
use super::surface::{Surface, child_key, children, kit, node_prop, render};
use super::tokens;
use crate::host::Host;
use crate::plugins::surface_runtime::nodes::{
    bool_, fill_tone_of, handler_ref, prop, str_, tone_of,
};
use crate::ui::primitives::{Badge, BadgeSize, BadgeTone, ListRow, Role, Text, symbol};
use crate::ui::theme::{TypeSize, WeightName, space};

/// The section header's or item's disclosure chevron.
fn chevron(cx: Surface, open: bool) -> El {
    let name = if open {
        "chevron.down"
    } else {
        "chevron.right"
    };
    el().size(tokens::ICON_BOX / 1.5, tokens::ICON_BOX)
        .center()
        .child(symbol(
            name,
            tokens::CHEVRON,
            WeightName::Semibold,
            cx.theme.roles.text_tertiary,
        ))
}

fn header_title(title: String) -> El {
    Text::new(title)
        .size(TypeSize::Small)
        .weight(WeightName::Semibold)
        .tone(secondary)
        .lines(1)
        .build()
}

/// `SidebarViewNode` (SurfaceSidebar.tsx:10-25): the title, spinner and action menu, then the children.
pub fn sidebar_view_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let title = str_(prop(node, "title"));
    let loading = bool_(prop(node, "isLoading"));
    let panel = node_prop(node, "actions");
    let menu = menu_button::<S>(cx, panel.as_ref(), &format!("{key}/menu"));
    let header = (title.is_some() || loading || menu.is_some()).then(|| {
        row()
            .w_full()
            .min_h(tokens::ROW_HEIGHT)
            .gap(space::S)
            .px(space::M)
            .center_y()
            .child(match title {
                Some(t) => header_title(t).grow(1.0),
                None => el().grow(1.0),
            })
            .children(loading.then(loading_spinner))
            .children(menu)
    });
    col()
        .w_full()
        .gap(space::XXS)
        .children(header)
        .children(children::<S>(cx, node, key))
}

/// `SidebarSectionNode` (SurfaceSidebar.tsx:27-47): a titled section collapses unless `collapsible` is false.
pub fn sidebar_section_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let title = str_(prop(node, "title"));
    let collapsible =
        title.is_some() && !matches!(prop(node, "collapsible"), Some(Json::Bool(false)));
    let collapsed = bool_(prop(node, "defaultCollapsed")) != cx.ui.flipped.contains(key);
    let panel = node_prop(node, "actions");
    let header = title.map(|t| {
        let mut press = row()
            .grow(1.0)
            .gap(tokens::CHEVRON / 2.0)
            .center_y()
            .children(collapsible.then(|| chevron(cx, !collapsed)))
            .child(header_title(t));
        if collapsible {
            let at = key.to_owned();
            press = press
                .role("button")
                .expanded(!collapsed)
                .on_press(move |s: &mut S| kit(s).flip(&at));
        }
        row()
            .w_full()
            .min_h(tokens::ROW_HEIGHT)
            .gap(space::XS)
            .px(space::M)
            .center_y()
            .child(press)
            .children(menu_button::<S>(cx, panel.as_ref(), &format!("{key}/menu")))
    });
    let body = if collapsed {
        Vec::new()
    } else {
        children::<S>(cx, node, key)
    };
    col()
        .w_full()
        .gap(space::XXS)
        .children(header)
        .children(body)
}

/// Children with their index among the node's children.
type Indexed<'a> = Vec<(usize, &'a PluginChild)>;

/// `SidebarItemNode` (SurfaceSidebar.tsx:49-79): an indented row with selection, chevron, icon, title, subtitle
/// and badge; nested items show while it is open, other children under it.
pub fn sidebar_item_node<S: Host>(cx: Surface, node: &PluginNode, key: &str, depth: usize) -> El {
    let p = |k| prop(node, k);
    let (nested, others): (Indexed, Indexed) = node
        .children
        .iter()
        .enumerate()
        .partition(|(_, c)| matches!(c, PluginChild::Node(n) if n.r#type == "SidebarItem"));
    let open = !cx.ui.flipped.contains(key);
    let role = fill_tone_of(p("tone"));
    let title_tone: Role = if role.is_some() {
        tone_of(p("tone"), primary)
    } else {
        primary
    };
    let badge = item_badge(cx, node, role);
    let disclosure = (!nested.is_empty()).then(|| {
        let at = key.to_owned();
        chevron(cx, open)
            .role("button")
            .expanded(open)
            .on_press(move |s: &mut S| kit(s).flip(&at))
    });
    let title = str_(p("title")).unwrap_or_default();
    let subtitle = str_(p("subtitle"));
    let icon = surface_icon(cx, str_(p("icon")), p("tone"), tokens::ICON);
    let hovered = cx.ui.hover.as_deref() == Some(key);
    let row_el = ListRow::new()
        .selected(bool_(p("selected")))
        .hovered(hovered)
        .height(tokens::ROW_HEIGHT)
        .build(|_| {
            row()
                .w_full()
                .gap(space::M)
                .center_y()
                .child(el().w(depth as f32 * tokens::INDENT))
                .children(disclosure)
                .children(icon)
                .child(
                    row()
                        .grow(1.0)
                        .gap(space::S)
                        .center_y()
                        .child(Text::new(title).tone(title_tone).lines(1).build().shrink())
                        .children(subtitle.map(|t| {
                            Text::new(t)
                                .size(TypeSize::Small)
                                .tone(tertiary)
                                .lines(1)
                                .build()
                                .shrink()
                        })),
                )
                .children(badge)
        })
        .key(key.to_owned());
    let row_el = item_handlers::<S>(cx, node, key, !nested.is_empty(), row_el);
    let panel = node_prop(node, "actions");
    let row_el = context_menu::<S>(cx, row_el, panel.as_ref());
    let others: Vec<El> = others
        .into_iter()
        .filter_map(|(index, c)| render::<S>(cx, c, &child_key(key, c, index)))
        .collect();
    let nested: Vec<El> = if open {
        nested
            .into_iter()
            .filter_map(|(index, c)| match c {
                PluginChild::Node(n) => Some(sidebar_item_node::<S>(
                    cx,
                    n,
                    &child_key(key, c, index),
                    depth + 1,
                )),
                PluginChild::Text(_) => None,
            })
            .collect()
    } else {
        Vec::new()
    };
    col()
        .w_full()
        .child(row_el)
        .children((!others.is_empty()).then(|| {
            col()
                .pl((depth + 1) as f32 * tokens::INDENT)
                .children(others)
        }))
        .children(nested)
}

/// The badge of an item, filled with its tone when it has one.
fn item_badge(cx: Surface, node: &PluginNode, role: Option<Role>) -> Option<El> {
    let roles = &cx.theme.roles;
    str_(prop(node, "badge")).map(|b| {
        let badge = Badge::new(b).size(BadgeSize::S).tone(BadgeTone::Chip);
        match role {
            Some(role) => badge.fill(role(roles)).color(roles.on_accent),
            None => badge,
        }
        .build()
    })
}

/// A press fires `onPress`, else opens or closes the nested items; the hover lights the row.
fn item_handlers<S: Host>(
    cx: Surface,
    node: &PluginNode,
    key: &str,
    has_nested: bool,
    row_el: El,
) -> El {
    let (instance, handler, at, hover_key) = (
        cx.instance.to_owned(),
        handler_ref(prop(node, "onPress")).map(str::to_owned),
        key.to_owned(),
        key.to_owned(),
    );
    row_el
        .on_press(move |s: &mut S| {
            let kit = kit(s);
            if handler.is_some() {
                kit.fire(&instance, handler.as_deref(), &[], true);
            } else if has_nested {
                kit.flip(&at);
            }
        })
        .on_hover_change(move |s: &mut S, on: bool, _: &mut Tx| {
            let kit = kit(s);
            if on {
                kit.hover = Some(hover_key.clone());
            } else if kit.hover.as_deref() == Some(hover_key.as_str()) {
                kit.hover = None;
            }
        })
}
