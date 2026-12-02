// Ported from ardia apps/browser/src/components/bookmarks/EditBookmarkDialog.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The centered editor: Add Bookmark, Edit Bookmark, New Folder and Rename Folder, with the name, the URL of a
//! link and the folder picker.

use rune::{El, Tx, col, el};

use super::dialog_parts::folder_picker;
use super::source::{
    BookmarkDialogAction, DialogUi, Form, bookmark_url_from, parent_of, with_source,
};
use super::{DialogAction, act, on_select, on_toggle};
use crate::host::Host;
use crate::settings::form::form_field;
use crate::ui::controls::{FieldKeys, Push, PushKind, TextField};
use crate::ui::floating::{Dialog, SheetSize, dialog_actions, dialog_title};
use crate::ui::theme::{space, use_theme};

/// `valid` (`EditBookmarkDialog.tsx:28`): a folder needs a name, a link a URL.
pub fn valid(folder: bool, title: &str, resolved_url: &str) -> bool {
    if folder {
        !title.trim().is_empty()
    } else {
        !resolved_url.is_empty()
    }
}

/// `save` (`EditBookmarkDialog.tsx:30-41`). False when the form is not valid, so the editor stays.
pub fn save(d: &DialogUi) -> bool {
    let Some(Form::Editor {
        bookmark,
        folder,
        index,
        ..
    }) = &d.form
    else {
        return false;
    };
    with_source(|s| {
        let resolved = bookmark_url_from(&d.url.text, &s.search_url_prefix());
        let title = d.name.text.trim().to_owned();
        if !valid(*folder, &title, &resolved) {
            return false;
        }
        let b = s.bookmarks();
        let node = bookmark.as_ref().filter(|id| b.nodes.contains_key(*id));
        let parent = d.folder.clone();
        if let Some(id) = node {
            s.act(BookmarkDialogAction::Update {
                id: id.clone(),
                title,
                url: (!folder).then_some(resolved),
            });
            if let Some(p) = parent
                && Some(&p) != parent_of(&b, id).as_ref()
            {
                s.act(BookmarkDialogAction::Move {
                    id: id.clone(),
                    parent: p,
                });
            }
        } else if *folder {
            s.act(BookmarkDialogAction::AddFolder {
                title,
                parent,
                index: *index,
            });
        } else {
            s.act(BookmarkDialogAction::AddLink {
                title: if title.is_empty() {
                    resolved.clone()
                } else {
                    title
                },
                url: resolved,
                parent,
                index: *index,
            });
        }
        true
    })
}

/// The keys of a field of the editor: Enter saves, Escape cancels.
fn keys<S: Host>() -> FieldKeys<S> {
    FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| {
            act(s, DialogAction::Save)
        })),
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| {
            act(s, DialogAction::Cancel)
        })),
        ..FieldKeys::default()
    }
}

/// `Sheet` (`EditBookmarkDialog.tsx:19-66`).
pub fn view<S: Host>(d: &DialogUi) -> El {
    let Some(Form::Editor {
        bookmark, folder, ..
    }) = &d.form
    else {
        return el();
    };
    let folder = *folder;
    let theme = use_theme();
    let (exists, resolved) = with_source(|s| {
        let exists = bookmark
            .as_ref()
            .is_some_and(|id| s.bookmarks().nodes.contains_key(id));
        (
            exists,
            bookmark_url_from(&d.url.text, &s.search_url_prefix()),
        )
    });
    let heading = match (folder, exists) {
        (true, true) => "Rename Folder",
        (true, false) => "New Folder",
        (false, true) => "Edit Bookmark",
        (false, false) => "Add Bookmark",
    };
    let name = TextField::new(
        &d.name,
        |s: &mut S| &mut s.ui_mut().bookmark_dialogs.name,
        "",
    )
    .autofocus()
    .keys(keys::<S>())
    .build(&theme);
    let mut content = col()
        .w_full()
        .child(dialog_title(heading, None, None))
        .child(form_field("Name", false, name));
    if !folder {
        let url = TextField::new(
            &d.url,
            |s: &mut S| &mut s.ui_mut().bookmark_dialogs.url,
            "https://",
        )
        .keys(keys::<S>())
        .build(&theme);
        content = content.child(form_field("URL", false, url));
    }
    // An existing folder keeps its place: its editor only renames it.
    if !folder || !exists {
        content = content.child(form_field(
            "Folder",
            false,
            folder_picker(d, on_select::<S>(), on_toggle::<S>()),
        ));
    }
    let content = content.child(dialog_actions(
        None,
        None,
        vec![
            Push::new("Cancel").build(&theme, |s: &mut S| act(s, DialogAction::Cancel)),
            Push::new("Save")
                .kind(PushKind::Primary)
                .disabled(!valid(folder, &d.name.text, &resolved))
                .build(&theme, |s: &mut S| act(s, DialogAction::Save)),
        ],
    ));
    Dialog::new(SheetSize::S)
        .pad(space::XL)
        .on_dismiss(|s: &mut S, _| act(s, DialogAction::Cancel))
        .build("bookmark-editor", || content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_needs_a_name_and_a_link_needs_a_url() {
        assert!(!valid(true, "  ", "https://a.example"));
        assert!(valid(true, "Work", ""));
        assert!(!valid(false, "Name", ""));
        assert!(valid(false, "", "https://a.example"));
    }
}
