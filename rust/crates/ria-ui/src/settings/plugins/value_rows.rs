// Ported from ardia apps/browser/src/components/settings/panes/Plugins.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ValueRow`, `TextRow`, `NumberRow` and `SecretRow` (Plugins.tsx:134-216): the rows of a plugin's manifest
//! settings.
//!
//! Changes from Ardia:
//! - A field saves on Enter. Rune has no per-field blur callback (see `ui/controls/field.rs`), so leaving the field
//!   keeps the draft until Enter saves it or Escape drops it.
//! - The secret store answers at once, so a secret row is never busy.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ria_state::plugins::RowSpec;
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{El, TextEdit, Tx};

use super::placeholder::{PluginSource, RowValue, placeholder_plugins, seeded_draft};
use super::{PluginsUi, knob, ui_mut};
use crate::host::Host;
use crate::settings::form::Row;
use crate::ui::controls::{FieldKeys, PickOption, PopUp, Push, Switch, TextField};
use crate::ui::theme::use_theme;

thread_local! {
    static INTERNED: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// `text` as a `'static` string, made once per distinct text, because the pop-up takes `'static` values.
// shortcut: each distinct manifest choice leaks its text once; drop when `PopUp` takes owned values.
fn intern(text: &str) -> &'static str {
    INTERNED.with(|set| {
        let mut set = set.borrow_mut();
        match set.get(text) {
            Some(&kept) => kept,
            None => {
                let kept: &'static str = Box::leak(text.to_owned().into_boxed_str());
                set.insert(kept);
                kept
            }
        }
    })
}

/// The draft key of the field of row `key` in plugin `name`.
fn draft_id(name: &str, key: &str) -> String {
    format!("{name}:{key}")
}

/// The text a field shows: its draft, else `fallback`.
fn shown(ui: &PluginsUi, id: &str, fallback: &str) -> TextEdit {
    ui.drafts
        .get(id)
        .cloned()
        .unwrap_or_else(|| TextEdit::new(fallback.to_owned()))
}

/// Where the draft of `id` lives; a field edited first starts from `initial`.
fn draft_mut<'a, S: Host>(s: &'a mut S, id: &str, initial: &str) -> &'a mut TextEdit {
    ui_mut(s)
        .drafts
        .entry(id.to_owned())
        .or_insert_with(|| TextEdit::new(initial))
}

/// The text of the draft of `id`, if the field was edited.
fn draft_text<S: Host>(s: &S, id: &str) -> Option<String> {
    s.ui().plugins_pane.drafts.get(id).map(|e| e.text.clone())
}

/// `ValueRow` (Plugins.tsx:134-145).
pub fn value_row<S: Host>(
    ui: &PluginsUi,
    name: &str,
    row: &RowSpec,
    values: &HashMap<String, RowValue>,
) -> Option<El> {
    let value = values.get(row_key(row));
    match row {
        RowSpec::Toggle { .. } => toggle_row::<S>(name, row, value),
        RowSpec::Choice { .. } => choice_row::<S>(name, row, value),
        RowSpec::Number { default, .. } => {
            let number = match value {
                Some(RowValue::Number(v)) => *v,
                _ => default.0,
            };
            number_row::<S>(ui, name, row, number)
        }
        RowSpec::Secret { .. } => secret_row::<S>(ui, name, row),
        RowSpec::Text { .. } => {
            let text = match value {
                Some(RowValue::Text(v)) => v.clone(),
                _ => String::new(),
            };
            text_row::<S>(ui, name, row, text)
        }
    }
}

/// A `toggle` row: a switch that saves at once.
fn toggle_row<S: Host>(name: &str, row: &RowSpec, value: Option<&RowValue>) -> Option<El> {
    let RowSpec::Toggle {
        key,
        title,
        description,
        default,
    } = row
    else {
        return None;
    };
    let on = match value {
        Some(RowValue::Bool(v)) => *v,
        Some(_) => false,
        None => *default,
    };
    let (plugin, k) = (name.to_owned(), key.clone());
    let toggle = Switch::new(on).label(title.clone()).build(
        &use_theme(),
        &knob(&format!("value:{name}:{key}")),
        move |_: &mut S, on| placeholder_plugins().set_value(&plugin, &k, RowValue::Bool(on)),
    );
    described::<S>(title, description.as_deref())
        .child(toggle)
        .build()
}

/// A `choice` row: a pop-up that saves the picked value.
fn choice_row<S: Host>(name: &str, row: &RowSpec, value: Option<&RowValue>) -> Option<El> {
    let RowSpec::Choice {
        key,
        title,
        description,
        default,
        choices,
    } = row
    else {
        return None;
    };
    let value = match value {
        Some(RowValue::Text(v)) => v.clone(),
        Some(RowValue::Bool(v)) => v.to_string(),
        Some(RowValue::Number(v)) => v.to_string(),
        None => default.clone(),
    };
    let options = choices
        .iter()
        .map(|c| PickOption::new(intern(&c.value), intern(&c.title)))
        .collect();
    let (plugin, k) = (name.to_owned(), key.clone());
    let pop_up = PopUp::new(
        intern(&format!("plugin-{name}-{key}")),
        intern(&value),
        options,
    )
    .accessibility_label(title.clone())
    .build(&use_theme(), move |_: &mut S, picked| {
        placeholder_plugins().set_value(&plugin, &k, RowValue::Text(picked.to_owned()))
    });
    described::<S>(title, description.as_deref())
        .child(pop_up)
        .build()
}

fn row_key(row: &RowSpec) -> &str {
    match row {
        RowSpec::Toggle { key, .. }
        | RowSpec::Text { key, .. }
        | RowSpec::Number { key, .. }
        | RowSpec::Choice { key, .. }
        | RowSpec::Secret { key, .. } => key,
    }
}

fn described<S: Host>(title: &str, description: Option<&str>) -> Row<S> {
    let row = Row::<S>::new().title(title.to_owned());
    match description {
        Some(d) => row.description(d.to_owned()),
        None => row,
    }
}

/// The keys of a field: Enter runs `submit`, Escape runs `escape` when there is one.
fn field_keys<S: Host>(
    submit: impl Fn(&mut S) + 'static,
    escape: Option<impl Fn(&mut S) + 'static>,
) -> FieldKeys<S> {
    FieldKeys {
        submit: Some(Box::new(move |s: &mut S, _shift: bool, _: &mut Tx| {
            submit(s)
        })),
        escape: match escape {
            Some(f) => Some(Box::new(move |s: &mut S, _: &mut Tx| f(s))),
            None => None,
        },
        ..FieldKeys::default()
    }
}

/// `TextRow` (Plugins.tsx:147-156): a 200-point field that saves when its text changed.
fn text_row<S: Host>(ui: &PluginsUi, name: &str, row: &RowSpec, value: String) -> Option<El> {
    let RowSpec::Text {
        key,
        title,
        description,
        ..
    } = row
    else {
        return None;
    };
    let id = draft_id(name, key);
    let edit = shown(ui, &id, &value);
    let (plugin, k, saved_id) = (name.to_owned(), key.clone(), id.clone());
    let save = move |s: &mut S| {
        let Some(draft) = draft_text(s, &saved_id) else {
            return;
        };
        ui_mut(s).drafts.remove(&saved_id);
        if draft != value {
            placeholder_plugins().set_value(&plugin, &k, RowValue::Text(draft));
        }
    };
    let initial = edit.text.clone();
    let field = TextField::new(&edit, move |s: &mut S| draft_mut(s, &id, &initial), "")
        .width(200.0)
        .keys(field_keys(save, None::<fn(&mut S)>))
        .build(&use_theme());
    described::<S>(title, description.as_deref())
        .child(field)
        .build()
}

/// `numberProblem` (Plugins.tsx:158-168).
pub fn number_problem(
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    text: &str,
) -> Option<String> {
    let n = match text.trim().parse::<f64>() {
        Ok(n) if n.is_finite() => n,
        _ => return Some("Enter a number.".to_owned()),
    };
    if let Some(min) = min.filter(|&min| n < min) {
        return Some(format!("At least {min}."));
    }
    if let Some(max) = max.filter(|&max| n > max) {
        return Some(format!("At most {max}."));
    }
    if let Some(step) = step.filter(|&step| step > 0.0) {
        let steps = (n - min.unwrap_or(0.0)) / step;
        if (steps - steps.round()).abs() > 1e-9 {
            return Some(format!("In steps of {step}."));
        }
    }
    None
}

/// `NumberRow` (Plugins.tsx:170-185): a 120-point field, red while its text is no allowed number, with the range
/// as its hint. Escape and a bad save go back to the saved value.
fn number_row<S: Host>(ui: &PluginsUi, name: &str, row: &RowSpec, value: f64) -> Option<El> {
    let RowSpec::Number {
        key,
        title,
        description,
        min,
        max,
        step,
        ..
    } = row
    else {
        return None;
    };
    let (min, max, step) = (min.map(|n| n.0), max.map(|n| n.0), step.map(|n| n.0));
    let id = draft_id(name, key);
    let saved = value.to_string();
    let edit = shown(
        ui,
        &id,
        &seeded_draft(name, key).unwrap_or_else(|| saved.clone()),
    );
    let problem = number_problem(min, max, step, &edit.text);
    let range = [
        min.map(|n| format!("min {n}")),
        max.map(|n| format!("max {n}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    let hint = match &problem {
        Some(p) if edit.text != saved => Some(p.clone()),
        _ => (!range.is_empty()).then_some(range),
    };
    let shown_description = [description.clone(), hint]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let (plugin, k, save_id, escape_id) = (name.to_owned(), key.clone(), id.clone(), id.clone());
    let (reset, back) = (saved.clone(), saved.clone());
    let save = move |s: &mut S| {
        let Some(draft) = draft_text(s, &save_id) else {
            return;
        };
        if number_problem(min, max, step, &draft).is_some() {
            ui_mut(s)
                .drafts
                .insert(save_id.clone(), TextEdit::new(reset.clone()));
            return;
        }
        ui_mut(s).drafts.remove(&save_id);
        let n = draft.trim().parse::<f64>().unwrap_or(value);
        if n != value {
            placeholder_plugins().set_value(&plugin, &k, RowValue::Number(n));
        }
    };
    let escape: Box<dyn Fn(&mut S)> = Box::new(move |s: &mut S| {
        ui_mut(s)
            .drafts
            .insert(escape_id.clone(), TextEdit::new(back.clone()));
    });
    let initial = edit.text.clone();
    let mut field = TextField::new(&edit, move |s: &mut S| draft_mut(s, &id, &initial), "")
        .width(120.0)
        .keys(field_keys(save, Some(escape)));
    if problem.is_some() {
        field = field.invalid();
    }
    let mut row = Row::<S>::new().title(title.clone());
    if !shown_description.is_empty() {
        row = row.description(shown_description);
    }
    row.child(field.build(&use_theme())).build()
}

/// `SecretRow` (Plugins.tsx:187-216): a secure 180-point field, Save, and Clear once a secret is saved.
fn secret_row<S: Host>(ui: &PluginsUi, name: &str, row: &RowSpec) -> Option<El> {
    let RowSpec::Secret {
        key,
        title,
        description,
        placeholder,
        ..
    } = row
    else {
        return None;
    };
    let theme = use_theme();
    let id = draft_id(name, key);
    let edit = shown(ui, &id, "");
    let saved = placeholder_plugins().secret_is_set(name, key);
    let status = ui.secret_problems.get(&id).cloned().unwrap_or_else(|| {
        if saved {
            format!("Saved in {}", PLATFORM_TERMS.secret_store)
        } else {
            "Not set".to_owned()
        }
    });
    let shown_description = [description.clone(), Some(status)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let write = std::rc::Rc::new({
        let (plugin, k, id) = (name.to_owned(), key.clone(), id.clone());
        move |s: &mut S, value: Option<String>| write_secret(s, &plugin, &k, &id, value.as_deref())
    });
    let on_submit = {
        let (write, id) = (write.clone(), id.clone());
        move |s: &mut S| {
            if let Some(draft) = draft_text(s, &id).filter(|d| !d.is_empty()) {
                write(s, Some(draft));
            }
        }
    };
    let hint = if saved {
        "••••••••"
    } else {
        placeholder.as_deref().unwrap_or("")
    };
    let field_id = id.clone();
    let field = TextField::new(&edit, move |s: &mut S| draft_mut(s, &field_id, ""), hint)
        .width(180.0)
        .secure()
        .keys(field_keys(on_submit.clone(), None::<fn(&mut S)>))
        .build(&theme);
    let mut row = Row::<S>::new()
        .title(title.clone())
        .description(shown_description)
        .child(field)
        .child(
            Push::new("Save")
                .disabled(edit.text.is_empty())
                .build(&theme, on_submit),
        );
    if saved {
        row = row.child(Push::new("Clear").build(&theme, move |s: &mut S| write(s, None)));
    }
    row.build()
}

/// Saves or clears a secret, and keeps the problem when the store refuses it.
fn write_secret<S: Host>(s: &mut S, plugin: &str, key: &str, id: &str, value: Option<&str>) {
    let ui = ui_mut(s);
    match placeholder_plugins().set_secret(plugin, key, value) {
        Err(problem) => {
            ui.secret_problems.insert(id.to_owned(), problem);
        }
        Ok(()) => {
            ui.secret_problems.remove(id);
            ui.drafts.remove(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_problem_checks_range_and_steps() {
        let check = |t| number_problem(Some(5.0), Some(100.0), Some(5.0), t);
        assert_eq!(check("abc").as_deref(), Some("Enter a number."));
        assert_eq!(check(" ").as_deref(), Some("Enter a number."));
        assert_eq!(check("2").as_deref(), Some("At least 5."));
        assert_eq!(check("250").as_deref(), Some("At most 100."));
        assert_eq!(check("12").as_deref(), Some("In steps of 5."));
        assert_eq!(check(" 20 "), None);
    }
}
