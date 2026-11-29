// Ported from ardia apps/browser/src/components/plugins/PluginFileView.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `WebViewNode` and `PluginFileView`: a page from the plugin's own files, at the height the node asks for.
//!
//! Changes from Ardia:
//! - Ria has no plugin page view yet, so the preview draws the model that Ardia passes to `PluginPageView`: the
//!   file URL, the network grant, the folder, the approval, the run, the context and the theme CSS. The grants
//!   come from [`super::fixture::plugin_files`] in place of the plugin store hooks.
//! - A file outside the plugin's files shows the missing-file notice, as a page that fails to load would.
//! - The page sends no messages; two sample buttons stand in, one with valid JSON and one without. Only the
//!   valid one reaches `onMessage`, as `parsedMessage` drops a body that does not parse.

use ria_core::identity::telemetry_wire::Json;
use ria_core::search::bangs::{Json as Parsed, parse_json};
use ria_core::search::js_text::encode_uri_component;
use ria_state::shared::plugin_checks::is_plugin_path;
use ria_state::shared::plugin_protocol::PluginNode;
use rune::{El, col, row, text};

use super::basics::{secondary, tertiary};
use super::fixture::plugin_files;
use super::surface::{Surface, kit};
use super::theme_css::{plugin_theme_css, theme_roles};
use super::tokens;
use crate::host::Host;
use crate::plugins::surface_runtime::nodes::{handler_ref, num, prop, str_};
use crate::ui::controls::Push;
use crate::ui::primitives::Text;
use crate::ui::theme::{RadiusName, TypeSize, font, hairline, radius, space, with_mono};

/// The message bodies the sample buttons send.
const SAMPLE_MESSAGES: [&str; 2] = [r#"{"ready":true,"rows":3}"#, "{ready"];

/// `pluginFileUrl` (surfaceNodes.ts:105-108): the URL of `file` in the plugin's folder, or `None` for a path
/// outside it.
pub fn plugin_file_url(plugin: &str, file: Option<&str>) -> Option<String> {
    let file = file.filter(|f| is_plugin_path(f))?;
    let parts: Vec<String> = file.split('/').map(encode_uri_component).collect();
    Some(format!("ardia-plugin://{plugin}/{}", parts.join("/")))
}

/// `parsedMessage`: the JSON of a message body, or `None` when it does not parse.
fn parsed_message(body: &str) -> Option<Json> {
    fn wire(v: &Parsed) -> Json {
        match v {
            Parsed::Null => Json::Null,
            Parsed::Bool(b) => Json::Bool(*b),
            Parsed::Number(n) => Json::Number(*n),
            Parsed::String(s) => Json::String(s.clone()),
            Parsed::Array(items) => Json::Array(items.iter().map(wire).collect()),
            Parsed::Object(fields) => {
                Json::Object(fields.iter().map(|(k, v)| (k.clone(), wire(v))).collect())
            }
        }
    }
    parse_json(body).ok().as_ref().map(wire)
}

/// `WebViewNode` (SurfaceBasics.tsx:143-152): the preview at its height, or the missing-file notice.
pub fn web_view_node<S: Host>(cx: Surface, node: &PluginNode) -> El {
    let src = str_(prop(node, "src"));
    let files = plugin_files(cx.plugin);
    let url = plugin_file_url(cx.plugin, src.as_deref()).filter(|_| {
        src.as_deref()
            .is_some_and(|f| files.files.iter().any(|known| *known == f))
    });
    let Some(url) = url else {
        return Text::new("This view points at a file the plugin doesn't have.")
            .size(TypeSize::Small)
            .tone(tertiary)
            .build();
    };
    let height = num(prop(node, "height")).map_or(tokens::LIST_MAX_HEIGHT, |h| h as f32);
    let themed = !matches!(prop(node, "themed"), Some(Json::Bool(false)));
    col()
        .w_full()
        .h(height)
        .clip_rounded(0.0)
        .child(plugin_file_view::<S>(
            cx,
            &url,
            themed,
            handler_ref(prop(node, "onMessage")),
        ))
}

/// `PluginFileView`: the page model of `url` with the plugin's grants and, when `themed`, the page theme CSS.
fn plugin_file_view<S: Host>(cx: Surface, url: &str, themed: bool, on_message: Option<&str>) -> El {
    let files = plugin_files(cx.plugin);
    let roles = &cx.theme.roles;
    let yes_no = |on: bool| if on { "yes" } else { "no" };
    let theme = if themed {
        let css = plugin_theme_css(cx.theme);
        let scheme = if cx.theme.roles.dark { "dark" } else { "light" };
        format!(
            "page theme, {scheme}, {} roles, {} bytes of CSS",
            theme_roles(roles).len(),
            css.len()
        )
    } else {
        "the page's own style".to_owned()
    };
    let rows = [
        ("Network", yes_no(files.network).to_owned()),
        ("Folder", files.folder_id.to_owned()),
        ("Approved", yes_no(files.approved).to_owned()),
        ("Run", files.run.to_string()),
        ("Context", "none".to_owned()),
        ("Theme", theme),
    ];
    let mut card = col()
        .w_full()
        .h_full()
        .gap(space::S)
        .padding(space::M)
        .radius(radius(RadiusName::Panel))
        .fill(roles.panel)
        .border(hairline::PANEL, roles.panel_border)
        .child(
            text(url.to_owned())
                .font(with_mono(font(TypeSize::Small)))
                .color(roles.text_primary)
                .max_lines(1),
        )
        .children(rows.into_iter().map(|(label, value)| {
            row()
                .gap(space::S)
                .child(
                    Text::new(label)
                        .size(TypeSize::Small)
                        .tone(secondary)
                        .build()
                        .w(tokens::META_LABEL),
                )
                .child(Text::new(value).size(TypeSize::Small).build())
        }));
    if let Some(handler) = on_message {
        let buttons = SAMPLE_MESSAGES.iter().map(|body| {
            let (instance, handler, body) = (cx.instance.to_owned(), handler.to_owned(), *body);
            Push::new(format!("Send {body}")).build(cx.theme, move |s: &mut S| {
                let kit = kit(s);
                match parsed_message(body) {
                    Some(value) => {
                        kit.fire(&instance, Some(&handler), &[value], false);
                    }
                    None => kit.log(format!(
                        "{instance} drops a message that is not JSON: {body}"
                    )),
                }
            })
        });
        card = card.child(row().gap(space::S).children(buttons));
    }
    card
}
