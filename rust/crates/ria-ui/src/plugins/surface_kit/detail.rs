// Ported from ardia apps/browser/src/components/plugins/SurfaceDetail.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DetailNode`: the scrolling detail of a plugin item, with Markdown, children, metadata rows and actions.
//!
//! Changes from Ardia:
//! - A metadata row with a web URL opens it through the placeholder provider in place of `newTab`.

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::PluginNode;
use rune::{El, ScrollSpec, col, row, text};

use super::basics::{loading_spinner, panel_buttons, secondary, surface_icon};
use super::markdown::markdown;
use super::surface::{Surface, children, kit, node_prop};
use super::tokens;
use crate::host::Host;
use crate::plugins::surface_runtime::nodes::{
    bool_, field, is_web_url, prop, records, str_, tone_of,
};
use crate::ui::primitives::{Divider, Role};
use crate::ui::theme::{ColorRoles, TypeSize, font, space};

/// `DetailNode` (SurfaceDetail.tsx:12-38).
pub fn detail_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let p = |k| prop(node, k);
    let metadata = records(p("metadata"));
    let actions = node_prop(node, "actions");
    let body = col()
        .w_full()
        .gap(space::L)
        .padding(space::M)
        .children(bool_(p("isLoading")).then(loading_spinner))
        .children(
            str_(p("markdown"))
                .filter(|m| !m.is_empty())
                .map(|m| markdown::<S>(cx, &m, key)),
        )
        .children(children::<S>(cx.deeper(), node, key))
        .children((!metadata.is_empty()).then(|| {
            col()
                .w_full()
                .gap(space::S)
                .child(Divider::new().build())
                .children(metadata.iter().map(|r| metadata_row::<S>(cx, r)))
        }))
        .children(panel_buttons::<S>(
            cx,
            actions.as_ref(),
            &format!("{key}/actions"),
            true,
        ));
    col()
        .key(format!("{key}/scroll"))
        .w_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body)
}

/// `MetadataRow` (SurfaceDetail.tsx:40-55): a label, and a selectable value that opens its URL when it has one.
fn metadata_row<S: Host>(cx: Surface, r: &[(String, Json)]) -> El {
    let roles = &cx.theme.roles;
    let url = is_web_url(field(r, "url")).map(str::to_owned);
    let shown = str_(field(r, "text"))
        .or_else(|| url.clone())
        .unwrap_or_default();
    let tone: Role = if url.is_some() {
        |r: &ColorRoles| r.accent
    } else {
        tone_of(field(r, "tone"), |r: &ColorRoles| r.text_primary)
    };
    let mut value = row()
        .grow(1.0)
        .gap(space::XS)
        .center_y()
        .children(surface_icon(
            cx,
            str_(field(r, "icon")),
            field(r, "tone"),
            tokens::SMALL_ICON,
        ))
        .child(
            text(shown)
                .font(font(TypeSize::Small))
                .color(tone(roles))
                .max_lines(2)
                .selectable(true)
                .shrink(),
        );
    if let Some(url) = url {
        let instance = cx.instance.to_owned();
        value = value
            .role("link")
            .on_press(move |s: &mut S| kit(s).open_tab(&instance, &url));
    }
    row()
        .w_full()
        .gap(space::M)
        .items_start()
        .child(
            col().w(tokens::META_LABEL).child(
                text(str_(field(r, "label")).unwrap_or_default())
                    .font(font(TypeSize::Small))
                    .color(secondary(roles)),
            ),
        )
        .child(value)
}
