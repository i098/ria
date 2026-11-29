// Ported from ardia apps/browser/src/components/settings/panes/Shortcuts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ShortcutField`, `KeyField` and `MouseField` (Shortcuts.tsx:247-299): the key cap of a command, which records
//! a new key when pressed, and the key cap of its mouse button.
//!
//! Changes from Ardia: a press on the key field also focuses the pane, so the pane's key handler hears the key
//! that the field records (see `mod.rs`). The hover of each field is the form's hover tracker.

use std::rc::Rc;

use rune::{El, Tx, col, el, row};

use super::PANE_KEY;
use crate::commands::key_notation::{Shortcut, format_shortcut};
use crate::settings::form::{hovered, track_hover};
use crate::ui::primitives::{KeyCap, Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{WeightName, use_theme};

/// `FIXED_KEYS.minWidth` and `KEY_FIELD.minWidth` (Shortcuts.tsx:306, :308).
const FIELD_MIN_WIDTH: f32 = 110.0;

/// A press handler of a field.
pub type OnPress<S> = Rc<dyn Fn(&mut S)>;

/// The props of a [`shortcut_field`] (`ShortcutFieldProps`, Shortcuts.tsx:247).
pub struct ShortcutField<S> {
    /// The id of the command, which keys the hover of its fields.
    pub id: String,
    pub combo: Shortcut,
    pub mouse: Option<Shortcut>,
    pub remappable: bool,
    pub recording: bool,
    pub on_record: OnPress<S>,
    pub on_clear: OnPress<S>,
    pub on_clear_mouse: OnPress<S>,
}

/// `ShortcutField` (Shortcuts.tsx:249-258): the key field, and the mouse field beside it when the command has one.
pub fn shortcut_field<S: 'static>(props: ShortcutField<S>) -> El {
    let ShortcutField {
        id,
        combo,
        mouse,
        remappable,
        recording,
        on_record,
        on_clear,
        on_clear_mouse,
    } = props;
    let keys = key_field::<S>(&id, &combo, remappable, recording, on_record, on_clear);
    let Some(mouse) = mouse else {
        return keys;
    };
    row()
        .items_center()
        .gap(space::S)
        .child(keys)
        .child(mouse_field::<S>(&id, &mouse, on_clear_mouse))
}

/// `MouseField` (Shortcuts.tsx:260-274).
fn mouse_field<S: 'static>(id: &str, button: &Shortcut, on_clear: OnPress<S>) -> El {
    let key = format!("shortcut-mouse:{id}");
    let hover = hovered(&key);
    let mut field = key_box().child(
        KeyCap::new(&[format_shortcut(button)])
            .hovered(hover)
            .build(),
    );
    if hover {
        field = field.child(clear_glyph::<S>("Remove Mouse Shortcut", on_clear));
    }
    track_hover::<S>(field, key)
}

/// `KeyField` (Shortcuts.tsx:276-299).
fn key_field<S: 'static>(
    id: &str,
    combo: &Shortcut,
    remappable: bool,
    recording: bool,
    on_record: OnPress<S>,
    on_clear: OnPress<S>,
) -> El {
    let text = if recording {
        "Type Shortcut".to_owned()
    } else {
        format_shortcut(combo)
    };
    if !remappable {
        let shown = if text.is_empty() {
            "—".to_owned()
        } else {
            text
        };
        return col()
            .min_w(FIELD_MIN_WIDTH)
            .items_end()
            .help("(not remappable)")
            .child(Text::new(shown).tone(|r| r.text_tertiary).build());
    }
    let key = format!("shortcut-key:{id}");
    let hover = hovered(&key);
    let cap = KeyCap::new(&[if text.is_empty() {
        "None"
    } else {
        text.as_str()
    }])
    .editing(recording)
    .empty(text.is_empty())
    .hovered(hover)
    .build()
    .on_press_tx(move |s: &mut S, tx: &mut Tx| {
        on_record(s);
        tx.focus(PANE_KEY, false);
    });
    let mut field = key_box().child(cap);
    if hover && !recording && !combo.key.is_empty() {
        field = field.child(clear_glyph::<S>("Remove Shortcut", on_clear));
    }
    track_hover::<S>(field, key)
}

/// `KEY_FIELD` (Shortcuts.tsx:308): the box that holds a key cap and its clear glyph.
fn key_box() -> El {
    row().min_w(FIELD_MIN_WIDTH).justify_center().items_center()
}

/// The `xmark.circle.fill` glyph at the trailing edge of a field (`CLEAR`, Shortcuts.tsx:309).
fn clear_glyph<S: 'static>(tooltip: &'static str, on_clear: OnPress<S>) -> El {
    let theme = use_theme();
    el().pin(None, Some(0.0), Some(space::XS), Some(0.0))
        .items_center()
        .justify_center()
        .help(tooltip)
        .child(
            col()
                .w(14.0)
                .h(14.0)
                .items_center()
                .justify_center()
                .child(symbol(
                    "xmark.circle.fill",
                    11.0,
                    WeightName::Regular,
                    theme.roles.text_tertiary,
                )),
        )
        .on_press(move |s: &mut S| on_clear(s))
}
