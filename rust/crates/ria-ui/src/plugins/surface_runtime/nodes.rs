// Ported from ardia apps/browser/src/components/plugins/surfaceNodes.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The readers of plugin UI nodes: props with their fallbacks, child keys, nested fragments, fuzzy search and the
//! scroll that reveals the active row.
//!
//! Changes from Ardia:
//! - `unknown` is `Option<&Json>`: `None` is `undefined`. `isNode` has no port: a child is typed as
//!   [`PluginChild`] already.
//! - `isHandlerRef` returns the handler ID, not a type guard.
//! - `spaceOf` gives the points of the space token, `sizeOf` a [`TypeSize`] and the tones a [`Role`], because
//!   Rune takes those and not the names.
//! - `fuzzyScore` and `isWebUrl` count characters, not UTF-16 units; the two differ only outside the BMP.
//! - `useRevealRow` is [`RowFrames`] and [`reveal_target`]: the screen keeps the measured frames and scrolls with
//!   `Tx::scroll_to_y`, as Ardia keeps refs and calls `scrollTo`.
//! - `SurfaceContext`, `useSurface` and `pluginFileUrl` have no port here: the placeholder of
//!   [`super::fixture`] stands in for the surface dispatch and draws no plugin files.

use std::collections::HashMap;

use ria_core::identity::telemetry_wire::{Json, js_number_to_string};
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};

use crate::ui::primitives::Role;
use crate::ui::theme::{ColorRoles, TypeSize, space};

/// `node.props[key]`.
pub fn prop<'a>(node: &'a PluginNode, key: &str) -> Option<&'a Json> {
    node.props.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `isHandlerRef` (surfaceNodes.ts:10): the ID of `{ __handler: string }`.
pub fn handler_ref(value: Option<&Json>) -> Option<&str> {
    match value? {
        Json::Object(fields) => match fields.iter().find(|(k, _)| k == "__handler") {
            Some((_, Json::String(id))) => Some(id),
            _ => None,
        },
        _ => None,
    }
}

/// `str` (surfaceNodes.ts:16): a nonempty string, or a finite number as JS prints it.
pub fn str_(value: Option<&Json>) -> Option<String> {
    match value? {
        Json::String(s) if !s.is_empty() => Some(s.clone()),
        Json::Number(n) if n.is_finite() => Some(js_number_to_string(*n)),
        _ => None,
    }
}

/// `num` (surfaceNodes.ts:17).
pub fn num(value: Option<&Json>) -> Option<f64> {
    match value? {
        Json::Number(n) if n.is_finite() => Some(*n),
        _ => None,
    }
}

/// `bool` (surfaceNodes.ts:18): only `true` is true.
pub fn bool_(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Bool(true)))
}

/// `strings` (surfaceNodes.ts:19): the items of a list that [`str_`] reads.
pub fn strings(value: Option<&Json>) -> Vec<String> {
    match value {
        Some(Json::Array(items)) => items.iter().filter_map(|v| str_(Some(v))).collect(),
        _ => Vec::new(),
    }
}

/// `records` (surfaceNodes.ts:20): the objects of a list.
pub fn records(value: Option<&Json>) -> Vec<&[(String, Json)]> {
    match value {
        Some(Json::Array(items)) => items
            .iter()
            .filter_map(|v| match v {
                Json::Object(fields) => Some(fields.as_slice()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `record[key]`.
pub fn field<'a>(record: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    record.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `textOf` (surfaceNodes.ts:23): the text of the children, nested nodes included.
pub fn text_of(children: &[PluginChild]) -> String {
    children
        .iter()
        .map(|c| match c {
            PluginChild::Text(t) => t.clone(),
            PluginChild::Node(n) => text_of(&n.children),
        })
        .collect()
}

/// `nodeKey` (surfaceNodes.ts:27): `t<i>` for text, `k<key>` for a keyed node, else `<type><i>`.
pub fn node_key(child: &PluginChild, index: usize) -> String {
    match child {
        PluginChild::Text(_) => format!("t{index}"),
        PluginChild::Node(n) => match &n.key {
            Some(Json::String(k)) => format!("k{k}"),
            Some(Json::Number(k)) => format!("k{}", js_number_to_string(*k)),
            _ => format!("{}{index}", n.r#type),
        },
    }
}

/// `spaceOf` (surfaceNodes.ts:30): the points of a space token, or `None` for another value.
pub fn space_of(value: Option<&Json>) -> Option<f32> {
    let Some(Json::String(name)) = value else {
        return None;
    };
    Some(match name.as_str() {
        "none" => space::NONE,
        "xxs" => space::XXS,
        "xs" => space::XS,
        "s" => space::S,
        "m" => space::M,
        "l" => space::L,
        "xl" => space::XL,
        _ => return None,
    })
}

/// `sizeOf` (surfaceNodes.ts:32-33): the type size of a plugin size name; body for another value.
pub fn size_of(value: Option<&Json>) -> TypeSize {
    match str_(value).as_deref() {
        Some("caption") => TypeSize::Caption,
        Some("small") => TypeSize::Small,
        Some("heading") => TypeSize::Title,
        Some("title") => TypeSize::Large,
        _ => TypeSize::Body,
    }
}

/// `TEXT_TONES` (surfaceNodes.ts:35-45) and `FILL_TONES` (:48): the role of a tone name.
fn role_of(name: &str, text: bool) -> Option<Role> {
    Some(match name {
        "default" | "neutral" if text => |r: &ColorRoles| r.text_primary,
        "secondary" if text => |r: &ColorRoles| r.text_secondary,
        "tertiary" if text => |r: &ColorRoles| r.text_tertiary,
        "accent" => |r: &ColorRoles| r.accent,
        "success" => |r: &ColorRoles| r.success,
        "warning" => |r: &ColorRoles| r.warning,
        "destructive" | "danger" => |r: &ColorRoles| r.destructive,
        _ => return None,
    })
}

/// `toneOf` (surfaceNodes.ts:46): the text role of a tone, or `fallback`.
pub fn tone_of(value: Option<&Json>, fallback: Role) -> Role {
    str_(value)
        .and_then(|name| role_of(&name, true))
        .unwrap_or(fallback)
}

/// `fillToneOf` (surfaceNodes.ts:49): the fill role of a tone; `None` for a neutral or unknown one.
pub fn fill_tone_of(value: Option<&Json>) -> Option<Role> {
    str_(value).and_then(|name| role_of(&name, false))
}

/// `flattenNodes` (surfaceNodes.ts:51-59): the nodes that `keep` takes, through fragments, action panels and
/// their sections, in order.
pub fn flatten_nodes<'a>(
    children: &'a [PluginChild],
    keep: &dyn Fn(&PluginNode) -> bool,
) -> Vec<&'a PluginNode> {
    let mut out = Vec::new();
    for child in children {
        let PluginChild::Node(node) = child else {
            continue;
        };
        if keep(node) {
            out.push(node);
        } else if matches!(
            node.r#type.as_str(),
            "Fragment" | "ActionPanel" | "ActionPanelSection"
        ) {
            out.extend(flatten_nodes(&node.children, keep));
        }
    }
    out
}

/// `actionsIn` (surfaceNodes.ts:61): the actions of a panel, or the panel when it is one action.
pub fn actions_in(panel: Option<&PluginNode>) -> Vec<&PluginNode> {
    match panel {
        Some(p) if p.r#type == "Action" => vec![p],
        Some(p) => flatten_nodes(&p.children, &|n| n.r#type == "Action"),
        None => Vec::new(),
    }
}

/// `fuzzyScore` (surfaceNodes.ts:76-93): 100 for a prefix, 80 less the offset (at most 40) for a substring, 20 for
/// the letters in order, else 0; the best of `haystack`. An empty query scores 1.
pub fn fuzzy_score(query: &str, haystack: &[Option<&str>]) -> u32 {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return 1;
    }
    let q_chars: Vec<char> = q.chars().collect();
    let mut best = 0;
    for raw in haystack.iter().flatten() {
        if raw.is_empty() {
            continue;
        }
        let text = raw.to_lowercase();
        let score = match text.find(&q) {
            Some(0) => 100,
            Some(at) => 80 - text[..at].chars().count().min(40) as u32,
            None => {
                let mut qi = 0;
                for c in text.chars() {
                    if qi < q_chars.len() && c == q_chars[qi] {
                        qi += 1;
                    }
                }
                if qi == q_chars.len() { 20 } else { 0 }
            }
        };
        best = best.max(score);
    }
    best
}

/// `fuzzyFilter` (surfaceNodes.ts:95-103): the items that match, best score first, ties in their order. A blank
/// query keeps every item in order.
pub fn fuzzy_filter<'a, T>(
    items: &'a [T],
    query: &str,
    fields: impl Fn(&T) -> Vec<Option<&str>>,
) -> Vec<&'a T> {
    if query.trim().is_empty() {
        return items.iter().collect();
    }
    let mut scored: Vec<(u32, usize, &T)> = items
        .iter()
        .enumerate()
        .map(|(index, item)| (fuzzy_score(query, &fields(item)), index, item))
        .filter(|(score, _, _)| *score > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, item)| item).collect()
}

/// `isWebUrl` (surfaceNodes.ts:110): an `http` or `https` URL of at most 4096 characters.
pub fn is_web_url(url: Option<&Json>) -> Option<&str> {
    let Some(Json::String(url)) = url else {
        return None;
    };
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let web = lower.starts_with("http://") || lower.starts_with("https://");
    (web && url.chars().count() <= 4096).then_some(url.as_str())
}

/// `RowFrame` (surfaceNodes.ts:112): a row's top and height in the scroll content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowFrame {
    pub y: f32,
    pub height: f32,
}

/// The refs of `useRevealRow` (surfaceNodes.ts:115-117): the viewport's offset and height and each row's frame,
/// as their layouts report them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowFrames {
    pub viewport: RowFrame,
    pub rows: HashMap<String, RowFrame>,
}

impl RowFrames {
    /// The offset that reveals `key` (surfaceNodes.ts:118-127). It moves the viewport only as far as the row needs,
    /// and records the new offset, as Ardia sets `view.y` before it scrolls.
    pub fn reveal(&mut self, key: &str) -> Option<f32> {
        let target = reveal_target(*self.rows.get(key)?, self.viewport)?;
        self.viewport.y = target;
        Some(target)
    }
}

/// The scroll offset that brings `row` inside `view`: its top when it is above, its bottom edge at the
/// viewport's bottom when it is below, `None` when it shows already or the viewport is not measured.
pub fn reveal_target(row: RowFrame, view: RowFrame) -> Option<f32> {
    if view.height == 0.0 {
        return None;
    }
    if row.y < view.y {
        Some(row.y)
    } else if row.y + row.height > view.y + view.height {
        Some(row.y + row.height - view.height)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind: &str, children: Vec<PluginChild>) -> PluginChild {
        PluginChild::Node(PluginNode {
            r#type: kind.into(),
            key: None,
            props: vec![("title".into(), Json::String(kind.into()))],
            children,
        })
    }

    #[test]
    fn values_fall_back_as_ardia_reads_them() {
        assert_eq!(str_(Some(&Json::Number(3.0))).as_deref(), Some("3"));
        assert_eq!(str_(Some(&Json::String(String::new()))), None);
        assert_eq!(str_(Some(&Json::Number(f64::NAN))), None);
        assert!(!bool_(Some(&Json::String("true".into()))));
        assert_eq!(space_of(Some(&Json::String("m".into()))), Some(space::M));
        assert_eq!(space_of(Some(&Json::String("huge".into()))), None);
        assert_eq!(
            size_of(Some(&Json::String("title".into()))),
            TypeSize::Large
        );
        assert_eq!(size_of(None), TypeSize::Body);
        assert!(fill_tone_of(Some(&Json::String("secondary".into()))).is_none());
        let list = Json::Array(vec![
            Json::Number(1.5),
            Json::Null,
            Json::String("a".into()),
        ]);
        assert_eq!(strings(Some(&list)), ["1.5", "a"]);
    }

    #[test]
    fn actions_flatten_through_fragments_and_sections() {
        let panel = PluginNode {
            r#type: "ActionPanel".into(),
            key: None,
            props: Vec::new(),
            children: vec![
                node("Action", vec![]),
                PluginChild::Text("x".into()),
                node(
                    "ActionPanelSection",
                    vec![
                        node("Fragment", vec![node("Action", vec![])]),
                        node("Text", vec![]),
                    ],
                ),
            ],
        };
        assert_eq!(actions_in(Some(&panel)).len(), 2);
        let keyed = PluginChild::Node(PluginNode {
            key: Some(Json::Number(7.0)),
            ..panel.clone()
        });
        assert_eq!(node_key(&keyed, 2), "k7");
        assert_eq!(node_key(&panel.children[0], 0), "Action0");
        assert_eq!(node_key(&panel.children[1], 1), "t1");
    }

    #[test]
    fn fuzzy_ranks_prefix_then_substring_then_letters() {
        assert_eq!(fuzzy_score("ru", &[Some("Rust UI")]), 100);
        assert_eq!(fuzzy_score("ui", &[Some("Rust UI")]), 75);
        assert_eq!(fuzzy_score("rsu", &[Some("Rust UI")]), 20);
        assert_eq!(fuzzy_score("zz", &[Some("Rust UI"), None]), 0);
        let items = ["about rust", "rust notes", "r-u-s-t", "go"];
        let ranked = fuzzy_filter(&items, "rust", |s| vec![Some(*s)]);
        assert_eq!(ranked, [&"rust notes", &"about rust", &"r-u-s-t"]);
        assert_eq!(fuzzy_filter(&items, "  ", |s| vec![Some(*s)]).len(), 4);
    }

    #[test]
    fn reveal_scrolls_only_as_far_as_the_row_needs() {
        let view = RowFrame {
            y: 100.0,
            height: 200.0,
        };
        let row = |y| RowFrame { y, height: 40.0 };
        assert_eq!(reveal_target(row(150.0), view), None);
        assert_eq!(reveal_target(row(60.0), view), Some(60.0));
        assert_eq!(reveal_target(row(280.0), view), Some(120.0));
        assert_eq!(reveal_target(row(0.0), RowFrame::default()), None);
        let mut frames = RowFrames {
            viewport: view,
            ..RowFrames::default()
        };
        frames.rows.insert("a".into(), row(400.0));
        assert_eq!(frames.reveal("a"), Some(240.0));
        assert_eq!(
            frames.reveal("a"),
            None,
            "the row shows after the first reveal"
        );
    }

    #[test]
    fn web_urls_need_http() {
        let url = |s: &str| Json::String(s.into());
        assert!(is_web_url(Some(&url("HTTPS://a.test"))).is_some());
        assert!(is_web_url(Some(&url("file:///etc"))).is_none());
        assert!(is_web_url(Some(&url(&format!("http://{}", "a".repeat(4096))))).is_none());
    }
}
