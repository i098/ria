// Ported from ardia apps/browser/src/components/plugins/SurfaceForm.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `FormNode` and its fields: labels, help and error text, controlled and initial values, local edits, Enter to
//! submit, and the footer with the spinner, the secondary actions and the submit button.
//!
//! Changes from Ardia:
//! - `FormContext` is [`Surface::form`]. A field with an ID in a form keeps its edit under the form's key and the
//!   ID (`<form>/field:<id>`), so the submit reads every field's edit from the provider; a field outside a form
//!   keeps it under its own node key.
//! - A controlled text field restarts from the plugin's value when that value changes, as the list search does;
//!   a controlled toggle or select keeps the user's pick over the plugin's value until it unmounts.
//! - `onChange` of a text field fires after the render that shows the new text, from the change the provider
//!   records, because a kit field reports no change of its own.
//! - The select is a pop-up of its own over Rune's popup menu, because the kit `PopUp` takes only static names.

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::PluginNode;
use rune::{El, PopupItem, PopupMenu, ScrollSpec, TextEdit, Tx, col, el, row, text};

use super::basics::{loading_spinner, panel_buttons, secondary, tertiary};
use super::surface::{Surface, children, kit, node_prop};
use super::tokens;
use crate::host::Host;
use crate::plugins::surface_runtime::form_values::{
    FormValue, controlled_value_of, field_nodes, form_values, initial_of, option_value,
    shown_select_value,
};
use crate::plugins::surface_runtime::nodes::{bool_, field, handler_ref, prop, records, str_};
use crate::ui::controls::{FieldKeys, Push, PushKind, Switch, TextField};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{
    ColorRoles, RadiusName, Theme, TypeSize, WeightName, font, hairline, opacity, radius, space,
};

/// The key of a field's edit: under its form and ID, else its own node key.
fn field_key(cx: Surface, node: &PluginNode, key: &str) -> String {
    match (cx.form, str_(prop(node, "id"))) {
        (Some((form, _)), Some(id)) => format!("{form}/field:{id}"),
        _ => key.to_owned(),
    }
}

/// `FormNode` (SurfaceForm.tsx:15-46).
pub fn form_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let loading = bool_(prop(node, "isLoading"));
    let inner = Surface {
        form: Some((key, node)),
        ..cx.deeper()
    };
    let actions = node_prop(node, "actions");
    let submit = handler_ref(prop(node, "onSubmit")).map(|_| {
        let title = str_(prop(node, "submitTitle")).unwrap_or_else(|| "Submit".into());
        let (instance, form_key, form) = (cx.instance.to_owned(), key.to_owned(), node.clone());
        Push::new(title)
            .kind(PushKind::Primary)
            .disabled(loading)
            .build(cx.theme, move |s: &mut S| {
                submit_form(s, &instance, &form_key, &form)
            })
    });
    let footer = row()
        .w_full()
        .gap(space::S)
        .justify_end()
        .center_y()
        .children(loading.then(loading_spinner))
        .children(panel_buttons::<S>(
            cx,
            actions.as_ref(),
            &format!("{key}/actions"),
            false,
        ))
        .children(submit);
    col()
        .key(format!("{key}/scroll"))
        .w_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .gap(space::L)
                .padding(space::M)
                .children(children::<S>(inner, node, key))
                .child(footer),
        )
}

/// `submit` (SurfaceForm.tsx:24-28): the values of every field to `onSubmit`, unless the form loads.
fn submit_form<S: Host>(s: &mut S, instance: &str, form_key: &str, form: &PluginNode) {
    if bool_(prop(form, "isLoading")) {
        return;
    }
    let Some(handler) = handler_ref(prop(form, "onSubmit")) else {
        return;
    };
    let kit = kit(s);
    let fields = field_nodes(form);
    let edits: Vec<(String, FormValue)> = fields
        .iter()
        .filter_map(|f| {
            let id = str_(prop(f, "id"))?;
            let at = format!("{form_key}/field:{id}");
            let value = match kit.values.get(&at) {
                Some(value) => value.clone(),
                None => FormValue::Text(kit.edits.get(&at)?.text.clone()),
            };
            Some((id, value))
        })
        .collect();
    let values = form_values(&fields, &edits)
        .into_iter()
        .map(|(id, value)| (id, value.to_json()))
        .collect();
    kit.fire(instance, Some(handler), &[Json::Object(values)], true);
}

/// `FieldFrame` (SurfaceForm.tsx:64-75): the title, the field, then the error or the help text.
fn field_frame(node: &PluginNode, body: El) -> El {
    let title = str_(prop(node, "title")).filter(|t| !t.is_empty());
    let error = str_(prop(node, "error")).filter(|t| !t.is_empty());
    let info = str_(prop(node, "info")).filter(|t| !t.is_empty());
    let note = match (error, info) {
        (Some(error), _) => Some(
            Text::new(error)
                .size(TypeSize::Caption)
                .tone(|r: &ColorRoles| r.destructive)
                .build(),
        ),
        (None, Some(info)) => Some(
            Text::new(info)
                .size(TypeSize::Caption)
                .tone(tertiary)
                .build(),
        ),
        (None, None) => None,
    };
    col()
        .w_full()
        .gap(space::XS)
        .children(title.map(|t| {
            Text::new(t)
                .size(TypeSize::Small)
                .weight(WeightName::Medium)
                .tone(secondary)
                .build()
        }))
        .child(body)
        .children(note)
}

/// The value a toggle or select shows: the user's pick, else the plugin's controlled value, else the initial one.
fn picked_value(cx: Surface, node: &PluginNode, fkey: &str) -> FormValue {
    cx.ui
        .values
        .get(fkey)
        .cloned()
        .or_else(|| controlled_value_of(node))
        .unwrap_or_else(|| initial_of(node))
}

/// Keep `value` as the field's edit and tell the plugin (`set`, SurfaceForm.tsx:56-61).
fn set_value<S: Host>(s: &mut S, instance: &str, fkey: &str, node: &PluginNode, value: FormValue) {
    let kit = kit(s);
    let json = value.to_json();
    kit.values.insert(fkey.to_owned(), value);
    kit.fire(instance, handler_ref(prop(node, "onChange")), &[json], true);
}

/// `TextFieldNode` (SurfaceForm.tsx:77-99): a plain or masked field; Enter submits the form.
pub fn text_field_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let fkey = field_key(cx, node, key);
    let disabled = bool_(prop(node, "disabled"));
    let controlled = match controlled_value_of(node) {
        Some(FormValue::Text(t)) => Some(t),
        _ => None,
    };
    let initial = match initial_of(node) {
        FormValue::Text(t) => t,
        FormValue::Bool(_) => String::new(),
    };
    let fresh = TextEdit::new(controlled.clone().unwrap_or_else(|| initial.clone()));
    let edit = field_edit(cx, node, &fkey, controlled.as_deref(), &fresh);
    let mut keys = FieldKeys {
        extra: cx.field_keys::<S>(),
        ..FieldKeys::default()
    };
    if let Some((form_key, form)) = cx.form.filter(|_| !disabled) {
        let (instance, form_key, form) =
            (cx.instance.to_owned(), form_key.to_owned(), form.clone());
        keys.submit = Some(Box::new(move |s: &mut S, _: bool, _: &mut Tx| {
            submit_form(s, &instance, &form_key, &form);
        }));
    }
    let placeholder = str_(prop(node, "placeholder")).unwrap_or_default();
    let access_key = fkey.clone();
    let input = TextField::new(
        edit,
        move |s: &mut S| match &controlled {
            Some(c) => kit(s).search(&access_key, Some(c)),
            None => kit(s).edit(&access_key, &initial),
        },
        &placeholder,
    )
    .keys(keys);
    field_frame(node, field_flags(node, input).build(cx.theme).key(fkey))
}

/// The text a field shows: the user's edit, unless the plugin set a new controlled value. A change fires
/// `onChange`.
fn field_edit<'a>(
    cx: Surface<'a>,
    node: &PluginNode,
    fkey: &str,
    controlled: Option<&str>,
    fresh: &'a TextEdit,
) -> &'a TextEdit {
    let stale =
        controlled.is_some_and(|c| cx.ui.seen_search.get(fkey).map(String::as_str) != Some(c));
    let edit = match cx.ui.edits.get(fkey) {
        Some(edit) if !stale => edit,
        _ => fresh,
    };
    if cx.changed(fkey, &edit.text) {
        cx.ui.fire(
            cx.instance,
            handler_ref(prop(node, "onChange")),
            &[Json::String(edit.text.clone())],
            true,
        );
    }
    edit
}

/// Focus, masking, line breaks, the error state and the disabled state of a field.
fn field_flags<'a, S: Host>(node: &PluginNode, mut input: TextField<'a, S>) -> TextField<'a, S> {
    if bool_(prop(node, "autoFocus")) {
        input = input.autofocus();
    }
    if node.r#type == "PasswordField" {
        input = input.secure();
    }
    if node.r#type == "TextField" && bool_(prop(node, "multiline")) {
        input = input.multiline();
    }
    if str_(prop(node, "error")).is_some_and(|e| !e.is_empty()) {
        input = input.invalid();
    }
    if bool_(prop(node, "disabled")) {
        input = input.disabled();
    }
    input
}

/// `ToggleNode` (SurfaceForm.tsx:101-112): a label, its help text and a switch.
pub fn toggle_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let fkey = field_key(cx, node, key);
    let on = picked_value(cx, node, &fkey) == FormValue::Bool(true);
    let label = str_(prop(node, "label"))
        .or_else(|| str_(prop(node, "title")))
        .unwrap_or_default();
    let info = str_(prop(node, "info")).filter(|i| !i.is_empty());
    let (instance, owner, at) = (cx.instance.to_owned(), node.clone(), fkey.clone());
    let switch = Switch::new(on)
        .disabled(bool_(prop(node, "disabled")))
        .label(label.clone())
        .build(cx.theme, &cx.knob(&fkey), move |s: &mut S, value: bool| {
            set_value(s, &instance, &at, &owner, FormValue::Bool(value));
        });
    row()
        .w_full()
        .gap(space::M)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .gap(space::XXS)
                .child(Text::new(label).build())
                .children(
                    info.map(|i| Text::new(i).size(TypeSize::Caption).tone(tertiary).build()),
                ),
        )
        .child(switch)
}

/// `SelectNode` (SurfaceForm.tsx:114-129): a pop-up of the valid options; nothing without one.
pub fn select_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> Option<El> {
    let options: Vec<(String, String)> = records(prop(node, "options"))
        .into_iter()
        .filter_map(|o| {
            let value = option_value(field(o, "value"))?;
            let title = str_(field(o, "title")).unwrap_or_else(|| value.clone());
            Some((value, title))
        })
        .collect();
    if options.is_empty() {
        return None;
    }
    let fkey = field_key(cx, node, key);
    let shown = shown_select_value(node, &picked_value(cx, node, &fkey));
    let (instance, owner, at) = (cx.instance.to_owned(), node.clone(), fkey.clone());
    let pop_up = select::<S>(
        cx.theme,
        fkey,
        shown,
        options,
        bool_(prop(node, "disabled")),
        str_(prop(node, "title")),
        move |s: &mut S, value: String| {
            set_value(s, &instance, &at, &owner, FormValue::Text(value))
        },
    );
    Some(field_frame(node, pop_up))
}

/// A pop-up of owned options: the chosen title and the double chevron on a bordered plate; a press opens
/// Rune's popup menu with the current choice checked, and a new pick goes to `on_pick`.
fn select<S: Host>(
    theme: &Theme,
    key: String,
    value: String,
    options: Vec<(String, String)>,
    disabled: bool,
    label: Option<String>,
    on_pick: impl Fn(&mut S, String) + 'static,
) -> El {
    let roles = &theme.roles;
    let title = options
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, t)| t.clone())
        .unwrap_or_default();
    let plate = row()
        .min_w(tokens::SELECT_MIN_WIDTH)
        .h(tokens::ROW_HEIGHT)
        .radius(radius(RadiusName::Control))
        .pl(space::M)
        .pr(space::XS)
        .gap(space::S)
        .center_y()
        .fill(roles.control)
        .border(hairline::RING * 2.0, roles.control_border)
        .child(
            text(title.clone())
                .font(font(TypeSize::Body))
                .color(roles.text_primary)
                .max_lines(1)
                .grow(1.0),
        )
        .child(symbol(
            "chevron.up.chevron.down",
            tokens::SMALL_ICON,
            WeightName::Regular,
            roles.text_secondary,
        ));
    let mut press = el()
        .key(key.clone())
        .role("button")
        .focusable(!disabled)
        .disabled(disabled)
        .label(label.unwrap_or_default())
        .child(plate);
    if disabled {
        return press.opacity(opacity::DISABLED);
    }
    let on_pick = std::rc::Rc::new(on_pick);
    press = press.on_press_tx(move |_: &mut S, tx: &mut Tx| {
        let mut menu = PopupMenu::new();
        for (v, t) in &options {
            menu = menu.item(PopupItem::new(v.clone(), t.clone()).checked(*v == value));
        }
        let (on_pick, value) = (std::rc::Rc::clone(&on_pick), value.clone());
        tx.popup_menu(
            menu,
            key.clone(),
            move |s: &mut S, picked: Option<&str>, _: &mut Tx| {
                if let Some(picked) = picked.filter(|p| *p != value) {
                    on_pick(s, picked.to_owned());
                }
            },
        );
    });
    press
}
