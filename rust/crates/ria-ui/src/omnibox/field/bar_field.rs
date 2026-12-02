// Ported from ardia apps/browser/src/components/omnibox/BarField.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The text field of the bar: its type per form, its placeholder and colours, the selection echo guard and the
//! revert repair.
//!
//! Changes from Ardia:
//! - The field text is [`FieldText`]: the Rune model of the field, its revert repair and the focus echo flag. The
//!   bar keeps it in its state and hands the field a way to reach it; `ria_state::omnibox` replaces it later.
//! - Rune reports a change after the model took it, so [`FieldText::changed`] reads the new text and caret from
//!   the model, runs the revert repair and writes a repaired text back with its caret.
//! - The focus claim runs where the bar focuses the field ([`super::claim_follows_focus::claim_on_focus`]):
//!   Rune moves the focus to a field whose model asks for it, and gives the field no focus event.
//! - `barFieldMarks` (the field trace) is not ported: Ria has no trace store.
//! - The field pastes plain text only (`PASTED_TYPES = ["string"]`), which is what a Rune field does without an
//!   `on_input_paste` hook. Rune centres capitals in a single-line field itself.

use ria_core::search::site_search::SearchScope;
use rune::{El, TextEdit, Tx, edit_access, text_input};

use super::chrome::{BarChrome, BarVariant};
use super::revert_repair::RevertRepair;
use super::reverted_text::Selection;
use super::tokens::{BarType, bar, bar_type};
use crate::ui::theme::use_theme;

/// The text of a bar field.
#[derive(Clone, Debug, Default)]
pub struct FieldText {
    pub edit: TextEdit,
    pub repair: RevertRepair,
    /// The bar focused the field and selected its text: the next caret report may be an echo of that.
    pub focus_echo: bool,
}

impl FieldText {
    /// The text of the field.
    pub fn value(&self) -> &str {
        &self.edit.text
    }

    /// The caret or selection, start before end.
    pub fn selection(&self) -> Selection {
        let (start, end) = self.edit.range();
        Selection { start, end }
    }

    /// The model changed at `now_ms`: run the revert repair (`useRevertRepair.ts:36-47`, `:21-34`), then the
    /// selection echo guard. Returns the selection to report to the bar, if any.
    pub fn changed(&mut self, now_ms: u64) -> Option<Selection> {
        let native = self.edit.text.clone();
        let text = self.repair.changed(&native, now_ms);
        if text != native {
            self.edit.replace_text(text.clone());
        }
        if let Some(caret) = self.repair.value_changed(&text) {
            self.edit.set_caret(caret.end);
        }
        self.selected(self.selection())
    }

    /// `onSelectionChange` (`BarField.tsx:59-72`): an echo of the focus, a caret at the end of the text or a
    /// selection of all of it, is not reported; another caret move clears the echo and is reported.
    pub fn selected(&mut self, next: Selection) -> Option<Selection> {
        self.repair.selected(next);
        let length = self.edit.text.len();
        if self.focus_echo {
            let at_end = next.start == length && next.end == length;
            if at_end || (next.start == 0 && next.end == length) {
                if at_end {
                    self.focus_echo = false;
                }
                return None;
            }
            self.focus_echo = false;
        }
        Some(next)
    }
}

/// The placeholder of the field (`BarField.tsx:74`).
pub fn placeholder(scope: Option<&SearchScope>, incognito: bool) -> String {
    match scope {
        Some(scope) => format!("Search {}", scope.name),
        None if incognito => "Search privately or enter address".into(),
        None => "Search or enter address".into(),
    }
}

/// The type of the field for the form of the bar (`BarField.tsx:47`).
pub fn field_type(chrome: &BarChrome) -> BarType {
    match chrome.variant {
        BarVariant::Hero => BarType::HeroField,
        BarVariant::Sidebar => BarType::FloatingField,
        BarVariant::Panel if chrome.floating => BarType::FloatingField,
        BarVariant::Panel => BarType::PanelField,
    }
}

/// The look of the field (`BarField.tsx:73-86`), without its handlers.
pub fn field_look(chrome: &BarChrome, edit: &TextEdit) -> El {
    let roles = &use_theme().roles;
    let lift = if chrome.variant == BarVariant::Panel {
        bar::PANEL_FIELD_LIFT
    } else {
        0.0
    };
    text_input(edit, bar_type(field_type(chrome)))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .mt(lift)
        .color(roles.text_primary)
        .placeholder(
            placeholder(chrome.scope.as_ref(), chrome.incognito),
            roles.placeholder,
        )
        .caret(roles.text_primary, roles.selection)
        .no_focus_ring()
        .label("Address and search bar")
}

/// `BarField` (`BarField.tsx:13-89`). `access` reaches the [`FieldText`] in the state; `on_change` gets the
/// selection to report after each change, once the repair ran.
pub fn bar_field<S: 'static>(
    chrome: &BarChrome,
    field: &FieldText,
    access: impl Fn(&mut S) -> &mut FieldText + Clone + 'static,
    on_change: impl Fn(&mut S, Option<Selection>, &mut Tx) + 'static,
) -> El {
    let edit = access.clone();
    field_look(chrome, &field.edit)
        .on_edit(edit_access(move |s: &mut S| &mut edit(s).edit))
        .on_input_change(move |s: &mut S, tx| {
            let now_ms = (tx.clock() * 1000.0) as u64;
            let selection = access(s).changed(now_ms);
            on_change(s, selection, tx);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str) -> FieldText {
        FieldText {
            edit: TextEdit::new(text),
            ..FieldText::default()
        }
    }

    #[test]
    fn the_focus_echo_hides_the_end_caret_and_the_full_select_once() {
        let mut f = field("abc");
        f.focus_echo = true;
        assert_eq!(f.selected(Selection { start: 0, end: 3 }), None);
        assert!(
            f.focus_echo,
            "a full select keeps waiting for the end caret"
        );
        assert_eq!(f.selected(Selection::caret(3)), None);
        assert!(!f.focus_echo);
        assert_eq!(f.selected(Selection::caret(3)), Some(Selection::caret(3)));
    }

    #[test]
    fn a_real_caret_move_clears_the_echo_and_is_reported() {
        let mut f = field("abc");
        f.focus_echo = true;
        assert_eq!(f.selected(Selection::caret(1)), Some(Selection::caret(1)));
        assert!(!f.focus_echo);
    }

    #[test]
    fn the_placeholder_names_the_scope_or_the_private_search() {
        let scope = super::super::demo_scope();
        assert_eq!(placeholder(Some(&scope), true), "Search YouTube");
        assert_eq!(placeholder(None, true), "Search privately or enter address");
        assert_eq!(placeholder(None, false), "Search or enter address");
    }
}
