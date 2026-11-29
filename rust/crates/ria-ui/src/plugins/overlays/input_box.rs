// Ported from ardia apps/browser/src/components/plugins/PluginInputBox.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginInputBox`: the prompt of a plugin, with its title, message, field and confirmation.
//!
//! Changes from Ardia:
//! - The value is a `TextEdit` in the surface kit's edit store, keyed by the request ID, so a new request starts
//!   from its own initial value as the remount of `key={inputBox.id}` does.
//! - `selectOnFocus`: the edit starts with its whole text selected, and the field takes focus when it opens.

use std::rc::Rc;

use rune::{El, TextEdit, Tx, col};

use super::fixture::{InputBoxRequest, plugin_title};
use super::with;
use crate::host::Host;
use crate::plugins::surface_kit::surface::kit;
use crate::ui::controls::{FieldKeys, Push, PushKind, TextField};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// The key of the value in the edit store.
fn edit_key(id: &str) -> String {
    format!("plugin-input-box:{id}")
}

/// The edit of a new request: its initial value, all of it selected.
fn initial(value: &str) -> TextEdit {
    let mut edit = TextEdit::new(value);
    edit.anchor = 0;
    edit
}

/// `resolveInputBox`: answer the plugin and drop the value. `None` is a cancellation.
fn resolve<S: Host>(s: &mut S, id: &str, confirm: bool) {
    let edit = kit(s).edits.remove(&edit_key(id));
    let value = confirm.then(|| edit.map(|e| e.text.clone()).unwrap_or_default());
    with(|o| o.fixture.resolve_input_box(id, value));
}

/// `PluginInputBox` (PluginInputBox.tsx:7-30) for `request`.
pub fn view<S: Host>(state: &S, request: &InputBoxRequest) -> El {
    let theme = use_theme();
    let options = &request.options;
    let id: Rc<str> = request.id.as_str().into();
    let plugin = plugin_title(request.plugin);
    let key = edit_key(&id);
    let value = options.value.clone().unwrap_or_default();
    let fresh = initial(&value);
    let edit = state.ui().surface_kit.edits.get(&key).unwrap_or(&fresh);
    let (on_submit, on_escape) = (Rc::clone(&id), Rc::clone(&id));
    let keys = FieldKeys {
        submit: Some(Box::new(move |s: &mut S, _: bool, _: &mut Tx| {
            resolve(s, &on_submit, true)
        })),
        escape: Some(Box::new(move |s: &mut S, _: &mut Tx| {
            resolve(s, &on_escape, false)
        })),
        ..FieldKeys::default()
    };
    let mut field = TextField::new(
        edit,
        move |s: &mut S| {
            kit(s)
                .edits
                .entry(key.clone())
                .or_insert_with(|| initial(&value))
        },
        options.placeholder.as_deref().unwrap_or(""),
    )
    .autofocus()
    .keys(keys);
    if options.password {
        field = field.secure();
    }
    let subtitle = options
        .message
        .clone()
        .or(plugin.map(str::to_owned))
        .map(Subtitle::Text);
    let asked = options.message.as_ref().and(plugin).map(|p| {
        Text::new(format!("Asked by {p}"))
            .size(TypeSize::Caption)
            .tone(|r| r.text_tertiary)
            .build()
    });
    let (cancel, confirm, dismiss) = (Rc::clone(&id), Rc::clone(&id), Rc::clone(&id));
    let actions = vec![
        Push::new("Cancel").build(&theme, move |s: &mut S| resolve(s, &cancel, false)),
        Push::new(options.confirm_title.as_deref().unwrap_or("OK"))
            .kind(PushKind::Primary)
            .build(&theme, move |s: &mut S| resolve(s, &confirm, true)),
    ];
    let content = col()
        .w_full()
        .child(dialog_title(&options.title, None, subtitle))
        .child(
            col()
                .gap(space::XS)
                .mt(space::L)
                .child(field.build(&theme))
                .children(asked),
        )
        .child(dialog_actions(None, None, actions));
    Dialog::<S>::new(SheetSize::S)
        .animated(true)
        .on_dismiss(move |s: &mut S, _: &mut Tx| resolve(s, &dismiss, false))
        .build(&format!("plugin-input-box:{id}"), || content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_initial_value_starts_selected() {
        let edit = initial("Weekly plan");
        assert_eq!((edit.anchor, edit.focus), (0, "Weekly plan".len()));
    }
}
