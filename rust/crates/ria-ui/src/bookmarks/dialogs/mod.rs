// Ported from ardia apps/browser/src/state/bookmarks/actions.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The bookmark dialogs (`Route::BookmarkDialog`, issue #263): Bookmark Added and Bookmark N Tabs anchored under
//! the toolbar or the sidebar field ([`bookmark_dialog`]), the centered editor ([`edit_bookmark_dialog`]), and the
//! folder picker ([`dialog_parts`], [`folder_tree`]) over the placeholder store of [`source`].
//!
//! Changes from Ardia:
//! - Both dialogs open as the one overlay route of the window. [`open`] sets the form and shows the route;
//!   `RIA_OPEN=bookmark-dialog` opens the fixture form that `RIA_BOOKMARK_DIALOG` names.
//! - The New Folder prompt is a Rune dialog over the small dialog: the native prompt of `platform/dialogs` is not
//!   ported.

pub mod bookmark_dialog;
pub mod dialog_parts;
pub mod edit_bookmark_dialog;
pub mod folder_tree;
pub mod source;

use std::rc::Rc;

use rune::{Cx, El, TextEdit, el};

use crate::host::Host;
use crate::route::Route;
use folder_tree::OnFolder;
use source::{BookmarkDialogAction, DialogUi, Form, parent_of, title_of, with_source};

/// A press or a key of the dialogs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogAction {
    /// Done, Save of the batch form, Enter or Escape in its field, or a press outside (`done`).
    Done,
    /// Remove: the page bookmark goes.
    Remove,
    /// Cancel of the batch form or of the editor, Escape in the editor, or a press outside the editor.
    Cancel,
    /// Save of the editor, or Enter in one of its fields.
    Save,
    /// New Folder: the prompt shows.
    NewFolder,
    /// Create in the prompt.
    CreateFolder,
    /// Cancel in the prompt.
    CancelPrompt,
    /// A press on a folder row.
    Select(String),
    /// A press on the chevron of a folder row.
    Toggle(String),
}

/// The dialog of the window: the editor, the small dialog, and the New Folder prompt over the small dialog.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let d = &state.ui().bookmark_dialogs;
    let prompt = d.prompt.as_ref();
    let dialog = match &d.form {
        None => return el(),
        Some(Form::Editor { .. }) => edit_bookmark_dialog::view::<S>(d),
        Some(form) => bookmark_dialog::view::<S>(d, form, prompt.is_none()),
    };
    match prompt {
        None => dialog,
        Some(edit) => el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(dialog)
            .child(bookmark_dialog::new_folder_prompt::<S>(edit)),
    }
}

/// Show `form`: `openBookmarkDialog` and `openBookmarkEditor`.
pub fn open<S: Host>(state: &mut S, form: Form) {
    let ui = state.ui_mut();
    ui.bookmark_dialogs = DialogUi::opened(form);
    ui.open(Route::BookmarkDialog);
}

/// `closeBookmarkDialog` and `closeBookmarkEditor`.
pub fn close<S: Host>(state: &mut S) {
    let ui = state.ui_mut();
    ui.bookmark_dialogs.form = None;
    ui.bookmark_dialogs.prompt = None;
    ui.overlays.retain(|shown| *shown != Route::BookmarkDialog);
}

/// Run a press or a key of the dialogs.
pub fn act<S: Host>(state: &mut S, action: DialogAction) {
    let d = &mut state.ui_mut().bookmark_dialogs;
    match action {
        DialogAction::Select(id) => {
            let b = with_source(|s| s.bookmarks());
            d.select(&b, id);
        }
        DialogAction::Toggle(id) => {
            if !d.expanded.remove(&id) {
                d.expanded.insert(id);
            }
        }
        DialogAction::NewFolder => d.prompt = Some(TextEdit::new("")),
        DialogAction::CancelPrompt => d.prompt = None,
        DialogAction::CreateFolder => new_folder(d),
        DialogAction::Remove => {
            if let Some(Form::Page { bookmark }) = d.form.clone() {
                with_source(|s| s.act(BookmarkDialogAction::Remove { id: bookmark }));
            }
            close(state);
        }
        DialogAction::Cancel => close(state),
        DialogAction::Done => {
            done(d);
            close(state);
        }
        DialogAction::Save => {
            if edit_bookmark_dialog::save(d) {
                close(state);
            }
        }
    }
}

/// `newFolder` after the prompt (`BookmarkDialog.tsx:63-68`): create the folder in the selected one, then select it.
fn new_folder(d: &mut DialogUi) {
    // `if (!title || !profileId) return`: an empty name creates nothing and selects nothing.
    let title = d.prompt.take().map(|e| e.text.clone()).unwrap_or_default();
    if title.is_empty() {
        return;
    }
    let parent = d.folder.clone();
    let made = with_source(|s| {
        s.act(BookmarkDialogAction::AddFolder {
            title,
            parent,
            index: None,
        })
        .map(|id| (id, s.bookmarks()))
    });
    if let Some((id, b)) = made {
        d.select(&b, id);
    }
}

/// `done` (`BookmarkDialog.tsx:47-56`).
fn done(d: &DialogUi) {
    match &d.form {
        Some(Form::Page { bookmark }) => with_source(|s| {
            let b = s.bookmarks();
            let Some(title) = title_of(&b, bookmark) else {
                return;
            };
            let name = &d.name.text;
            if !name.trim().is_empty() && *name != title {
                s.act(BookmarkDialogAction::Update {
                    id: bookmark.clone(),
                    title: name.trim().to_owned(),
                    url: None,
                });
            }
            if let Some(folder) = &d.folder
                && Some(folder) != parent_of(&b, bookmark).as_ref()
            {
                s.act(BookmarkDialogAction::Move {
                    id: bookmark.clone(),
                    parent: folder.clone(),
                });
            }
        }),
        Some(Form::AllTabs { tabs }) => {
            let title = match d.name.text.trim() {
                "" => "Tabs".to_owned(),
                name => name.to_owned(),
            };
            with_source(|s| {
                s.act(BookmarkDialogAction::AddTree {
                    title,
                    links: tabs.clone(),
                    parent: d.folder.clone(),
                })
            });
        }
        Some(Form::Editor { .. }) | None => {}
    }
}

/// A press on a folder row selects it.
fn on_select<S: Host>() -> OnFolder<S> {
    Rc::new(|s: &mut S, id: &str| act(s, DialogAction::Select(id.to_owned())))
}

/// A press on a chevron opens or closes the folder.
fn on_toggle<S: Host>() -> OnFolder<S> {
    Rc::new(|s: &mut S, id: &str| act(s, DialogAction::Toggle(id.to_owned())))
}
