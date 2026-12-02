// Ported from ardia apps/browser/src/components/plugins/surfaceFormValues.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The values of a plugin form: its fields by ID, with a controlled value before the user's edit and the edit
//! before the default.
//!
//! Changes from Ardia:
//! - `FormValue` (`string | boolean`) is an enum, and the records of edits and values are ordered pairs.

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};

use super::nodes::{field, prop, records, str_};

/// `FormValue` (surfaceFormValues.ts:4).
#[derive(Clone, Debug, PartialEq)]
pub enum FormValue {
    Text(String),
    Bool(bool),
}

impl FormValue {
    /// The value as a plugin receives it.
    pub fn to_json(&self) -> Json {
        match self {
            FormValue::Text(t) => Json::String(t.clone()),
            FormValue::Bool(b) => Json::Bool(*b),
        }
    }
}

/// `FIELD_TYPES` (surfaceFormValues.ts:6).
const FIELD_TYPES: [&str; 4] = ["TextField", "PasswordField", "Toggle", "Select"];

/// `fieldNodes` (surfaceFormValues.ts:8-15): the fields under `node`, in order; a field's own children are not
/// searched.
pub fn field_nodes(node: &PluginNode) -> Vec<&PluginNode> {
    let mut out = Vec::new();
    collect_fields(node, &mut out);
    out
}

fn collect_fields<'a>(node: &'a PluginNode, out: &mut Vec<&'a PluginNode>) {
    for child in &node.children {
        let PluginChild::Node(child) = child else {
            continue;
        };
        if FIELD_TYPES.contains(&child.r#type.as_str()) {
            out.push(child);
        } else {
            collect_fields(child, out);
        }
    }
}

/// `optionValue` (surfaceFormValues.ts:17): a string as it is, even empty, else what [`str_`] reads.
pub fn option_value(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::String(s)) => Some(s.clone()),
        other => str_(other),
    }
}

/// `selectValues` (surfaceFormValues.ts:19).
pub fn select_values(field_node: &PluginNode) -> Vec<String> {
    records(prop(field_node, "options"))
        .into_iter()
        .filter_map(|o| option_value(field(o, "value")))
        .collect()
}

/// `shownSelectValue` (surfaceFormValues.ts:21-24): the value when it is an option, else the first option.
pub fn shown_select_value(field_node: &PluginNode, value: &FormValue) -> String {
    let allowed = select_values(field_node);
    match value {
        FormValue::Text(t) if allowed.contains(t) => t.clone(),
        _ => allowed.into_iter().next().unwrap_or_default(),
    }
}

/// `initialOf` (surfaceFormValues.ts:26-33): a toggle's value or `defaultValue === true`; a text's value, its
/// default, a select's first option, or empty.
pub fn initial_of(field_node: &PluginNode) -> FormValue {
    let value = prop(field_node, "value");
    let default = prop(field_node, "defaultValue");
    if field_node.r#type == "Toggle" {
        return FormValue::Bool(match value {
            Some(Json::Bool(b)) => *b,
            _ => matches!(default, Some(Json::Bool(true))),
        });
    }
    FormValue::Text(match (value, default) {
        (Some(Json::String(v)), _) => v.clone(),
        (_, Some(Json::String(d))) => d.clone(),
        _ if field_node.r#type == "Select" => select_values(field_node)
            .into_iter()
            .next()
            .unwrap_or_default(),
        _ => String::new(),
    })
}

/// `controlledValueOf` (surfaceFormValues.ts:35-39): the `value` prop when its type fits the field.
pub fn controlled_value_of(field_node: &PluginNode) -> Option<FormValue> {
    match (field_node.r#type == "Toggle", prop(field_node, "value")) {
        (true, Some(Json::Bool(b))) => Some(FormValue::Bool(*b)),
        (false, Some(Json::String(s))) => Some(FormValue::Text(s.clone())),
        _ => None,
    }
}

/// `formValues` (surfaceFormValues.ts:41-49): each field with an ID, as controlled value, else edit, else initial
/// value; a select shows an allowed option.
pub fn form_values(
    fields: &[&PluginNode],
    edits: &[(String, FormValue)],
) -> Vec<(String, FormValue)> {
    let mut out: Vec<(String, FormValue)> = Vec::new();
    for field_node in fields {
        let Some(id) = str_(prop(field_node, "id")) else {
            continue;
        };
        let value = controlled_value_of(field_node)
            .or_else(|| edits.iter().find(|(k, _)| *k == id).map(|(_, v)| v.clone()))
            .unwrap_or_else(|| initial_of(field_node));
        let value = if field_node.r#type == "Select" {
            FormValue::Text(shown_select_value(field_node, &value))
        } else {
            value
        };
        // A repeated ID keeps its first place and takes the last value, as an object assignment does.
        match out.iter_mut().find(|(k, _)| *k == id) {
            Some(entry) => entry.1 = value,
            None => out.push((id, value)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field_node(kind: &str, props: Vec<(&str, Json)>) -> PluginNode {
        PluginNode {
            r#type: kind.into(),
            key: None,
            props: props.into_iter().map(|(k, v)| (k.into(), v)).collect(),
            children: Vec::new(),
        }
    }

    fn s(v: &str) -> Json {
        Json::String(v.into())
    }

    #[test]
    fn controlled_beats_edit_beats_default() {
        let options = Json::Array(vec![
            Json::Object(vec![("value".into(), s("inbox"))]),
            Json::Object(vec![("value".into(), Json::Number(2.0))]),
            Json::Null,
        ]);
        let fields = [
            field_node(
                "TextField",
                vec![("id", s("note")), ("defaultValue", s("Read later"))],
            ),
            field_node(
                "Toggle",
                vec![("id", s("pinned")), ("value", Json::Bool(false))],
            ),
            field_node(
                "Toggle",
                vec![("id", s("notify")), ("defaultValue", Json::Bool(true))],
            ),
            field_node(
                "Select",
                vec![
                    ("id", s("folder")),
                    ("value", s("gone")),
                    ("options", options.clone()),
                ],
            ),
            field_node("Select", vec![("id", s("lane")), ("options", options)]),
            field_node("TextField", vec![("defaultValue", s("no id"))]),
        ];
        let refs: Vec<&PluginNode> = fields.iter().collect();
        let edits = vec![
            ("note".to_owned(), FormValue::Text("Typed".into())),
            ("pinned".to_owned(), FormValue::Bool(true)),
            ("lane".to_owned(), FormValue::Text("2".into())),
        ];
        assert_eq!(
            form_values(&refs, &edits),
            [
                ("note".to_owned(), FormValue::Text("Typed".into())),
                ("pinned".to_owned(), FormValue::Bool(false)),
                ("notify".to_owned(), FormValue::Bool(true)),
                ("folder".to_owned(), FormValue::Text("inbox".into())),
                ("lane".to_owned(), FormValue::Text("2".into())),
            ]
        );
    }

    #[test]
    fn fields_are_found_through_containers_only() {
        let mut form = field_node("Form", vec![]);
        let mut section = field_node("Section", vec![]);
        let mut toggle = field_node("Toggle", vec![]);
        toggle.children = vec![PluginChild::Node(field_node("TextField", vec![]))];
        section.children = vec![PluginChild::Node(toggle), PluginChild::Text("x".into())];
        form.children = vec![
            PluginChild::Node(field_node("TextField", vec![])),
            PluginChild::Node(section),
        ];
        let kinds: Vec<&str> = field_nodes(&form)
            .iter()
            .map(|n| n.r#type.as_str())
            .collect();
        assert_eq!(kinds, ["TextField", "Toggle"]);
    }
}
