// Ported from ardia apps/browser/src/components/settings/panes/ProfileSearch.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `EngineSheet` (ProfileSearch.tsx:129-180): the sheet that adds or edits one custom search engine.
//!
//! Changes from Ardia:
//! - The `useState` values live in [`EngineSheet`], in the window's `Ui`, because a text field edits a `TextEdit` of
//!   the host state.

use ria_core::search::engines::{EngineInput, SearchEngine};
use rune::{El, TextEdit, Tx, col};

use super::placeholder::{SearchEngineSource, placeholder_search_engines};
use super::{close_sheet, sheet_mut};
use crate::host::Host;
use crate::settings::form::form_field;
use crate::ui::controls::{FieldKeys, Push, PushKind, TextField};
use crate::ui::floating::{SheetSize, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// The state of `EngineSheet` (ProfileSearch.tsx:130-133).
#[derive(Clone, Default)]
pub struct EngineSheet {
    /// The engine being edited; `None` adds one.
    pub engine: Option<SearchEngine>,
    pub name: TextEdit,
    pub keyword: TextEdit,
    pub url: TextEdit,
    pub error: Option<String>,
}

impl EngineSheet {
    /// The sheet prefilled from `engine`.
    pub fn new(engine: Option<SearchEngine>) -> EngineSheet {
        let (name, keyword, url) = engine.as_ref().map_or(("", "", ""), |e| {
            (e.name.as_str(), e.keyword.as_str(), e.url.as_str())
        });
        let (name, keyword, url) = (
            TextEdit::new(name),
            TextEdit::new(keyword),
            TextEdit::new(url),
        );
        EngineSheet {
            engine,
            name,
            keyword,
            url,
            error: None,
        }
    }

    /// `save` (ProfileSearch.tsx:134-146): check and store the engine. True when the sheet must close.
    pub fn save(&mut self, src: &dyn SearchEngineSource) -> bool {
        let input = EngineInput {
            name: self.name.text.clone(),
            keyword: self.keyword.text.clone(),
            url: self.url.text.clone(),
        };
        let result = match &self.engine {
            Some(engine) => src.update_custom(&engine.id, &input),
            None => src.add_custom(&input),
        };
        match result {
            Ok(()) => true,
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }
}

/// Save, and close the sheet when the engine is stored.
fn save<S: Host>(s: &mut S) {
    if sheet_mut(s).save(&placeholder_search_engines()) {
        close_sheet(s);
    }
}

/// Enter saves and Escape closes (ProfileSearch.tsx:148).
fn field_keys<S: Host>() -> FieldKeys<S> {
    FieldKeys {
        submit: Some(Box::new(|s: &mut S, _, _: &mut Tx| save(s))),
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| close_sheet(s))),
        ..FieldKeys::default()
    }
}

/// `field` (ProfileSearch.tsx:147-151): a captioned text field; the first one takes focus.
fn field<S: Host>(
    label: &str,
    edit: &TextEdit,
    access: fn(&mut EngineSheet) -> &mut TextEdit,
    placeholder: &str,
) -> El {
    let mut input =
        TextField::new(edit, move |s: &mut S| access(sheet_mut(s)), placeholder).keys(field_keys());
    if label == "Name" {
        input = input.autofocus();
    }
    form_field(label, false, input.build(&use_theme()))
}

/// `EngineSheet` (ProfileSearch.tsx:129-180).
pub fn view<S: Host>(state: &EngineSheet) -> El {
    let theme = use_theme();
    let editing = state.engine.is_some();
    let mut body = col()
        .w_full()
        .child(dialog_title(
            if editing {
                "Edit Search Engine"
            } else {
                "Add Search Engine"
            },
            None,
            None,
        ))
        .child(field::<S>(
            "Name",
            &state.name,
            |s| &mut s.name,
            "Wikipedia",
        ))
        .child(field::<S>(
            "Shortcut",
            &state.keyword,
            |s| &mut s.keyword,
            "w",
        ))
        .child(field::<S>(
            "URL with %s in place of the query",
            &state.url,
            |s| &mut s.url,
            "https://en.wikipedia.org/w/index.php?search=%s",
        ));
    if let Some(error) = &state.error {
        body = body.child(
            Text::new(error.clone())
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::ML),
        );
    }
    let leading = state.engine.as_ref().map(|engine| {
        let id = engine.id.clone();
        Push::new("Delete")
            .kind(PushKind::Destructive)
            .build(&theme, move |s: &mut S| {
                placeholder_search_engines().remove_custom(&id);
                close_sheet(s);
            })
    });
    body = body.child(dialog_actions(
        leading,
        None,
        vec![
            Push::new("Cancel").build(&theme, close_sheet::<S>),
            Push::new(if editing { "Save" } else { "Add" })
                .kind(PushKind::Primary)
                .build(&theme, save::<S>),
        ],
    ));
    sheet::<S>(SheetSize::M, true, |s: &mut S, _| close_sheet(s)).build("engine-sheet", || body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_save_keeps_the_sheet_with_the_error_and_an_edit_saves_in_place() {
        let src = placeholder_search_engines();
        let mut add = EngineSheet::new(None);
        add.name = TextEdit::new("Docs");
        add.keyword = TextEdit::new("d");
        add.url = TextEdit::new("https://docs.rs/");
        assert!(!add.save(&src));
        assert_eq!(
            add.error.as_deref(),
            Some("The URL must contain %s where the search terms go.")
        );
        let wiki = src.engines().into_iter().find(|e| e.custom).unwrap();
        let mut edit = EngineSheet::new(Some(wiki.clone()));
        assert_eq!(edit.keyword.text, "w");
        edit.name = TextEdit::new("Wiki");
        assert!(edit.save(&src));
        let saved = src.engines().into_iter().find(|e| e.id == wiki.id).unwrap();
        assert_eq!((saved.name.as_str(), saved.keyword.as_str()), ("Wiki", "w"));
    }
}
