// Ported from ardia apps/browser/src/components/bookmarks/BookmarkDialog.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Bookmark Added and Bookmark N Tabs: the small dialog under the toolbar, or under the address field of the
//! sidebar on its side, with the name, the folder picker, New Folder, Remove or Cancel, and Done or Save.
//!
//! Changes from Ardia:
//! - The New Folder prompt ([`new_folder_prompt`]) is a Rune dialog, not the native prompt.
//! - Under the prompt the dialog takes no outside press and no focus, so the prompt owns the keys.

use rune::{El, TextEdit, Tx, col, el};

use super::dialog_parts::folder_picker;
use super::source::{DialogAnchor, DialogUi, Form, title_of, with_source};
use super::{DialogAction, act, on_select, on_toggle};
use crate::host::Host;
use crate::settings::form::form_field;
use crate::sidebar::kit::geometry::sidebar_header_with_field;
use crate::ui::controls::{FieldKeys, Push, PushKind, TextField};
use crate::ui::floating::{Dialog, Place, SheetSize, dialog_actions, dialog_title};
use crate::ui::primitives::Text;
use crate::ui::theme::{WeightName, layout, space, use_theme};

/// `bookmarkDialog` (`components/bookmarks/tokens.ts:10`).
pub mod tokens {
    use crate::ui::theme::space;
    pub const BELOW_FIELD: f32 = space::XS;
    pub const BELOW_TOOLBAR: f32 = space::XXS;
    pub const RIGHT_INSET: f32 = space::ML;
}

/// Where the dialog sits (`BookmarkDialog.tsx:72-79`): under the sidebar field on the side of the sidebar when the
/// address field is in the sidebar, else under the toolbar at the right of the card.
pub fn place(a: &DialogAnchor) -> Place {
    if a.address_bar {
        let top = sidebar_header_with_field() + tokens::BELOW_FIELD;
        return if a.sidebar_right {
            Place {
                top: Some(top),
                right: Some(layout::SIDEBAR_INSET),
                ..Place::default()
            }
        } else {
            Place {
                top: Some(a.controls_row + top),
                left: Some(layout::SIDEBAR_INSET),
                ..Place::default()
            }
        };
    }
    let card_right = if a.sidebar_right && a.sidebar_open {
        a.sidebar_width + a.dock_gap
    } else {
        a.card_inset
    };
    Place {
        top: Some(a.toolbar_top + a.toolbar_height - tokens::BELOW_TOOLBAR),
        right: Some(card_right + tokens::RIGHT_INSET),
        ..Place::default()
    }
}

/// `DialogPanel` (`BookmarkDialog.tsx:26-97`). `active` is false under the New Folder prompt.
pub fn view<S: Host>(d: &DialogUi, form: &Form, active: bool) -> El {
    let theme = use_theme();
    let (anchor, page) = with_source(|s| {
        let page = match form {
            // The dialog of a bookmark that is gone draws nothing (`BookmarkDialog.tsx:41-43`).
            Form::Page { bookmark } => Some(title_of(&s.bookmarks(), bookmark).is_some()),
            _ => None,
        };
        (s.anchor(), page)
    });
    if page == Some(false) {
        return el();
    }
    let page = page.is_some();
    let heading = match form {
        Form::AllTabs { tabs } => format!("Bookmark {} Tabs", tabs.len()),
        _ => "Bookmark Added".to_owned(),
    };
    let (label, placeholder) = if page {
        ("Name", "Name")
    } else {
        ("Folder name", "Tabs")
    };
    let keys = FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| {
            act(s, DialogAction::Done)
        })),
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| act(s, DialogAction::Done))),
        ..FieldKeys::default()
    };
    let mut field = TextField::new(
        &d.name,
        |s: &mut S| &mut s.ui_mut().bookmark_dialogs.name,
        placeholder,
    )
    .keys(keys);
    if active {
        field = field.autofocus();
    }
    let second = if page {
        Push::new("Remove").build(&theme, |s: &mut S| act(s, DialogAction::Remove))
    } else {
        Push::new("Cancel").build(&theme, |s: &mut S| act(s, DialogAction::Cancel))
    };
    let confirm = Push::new(if page { "Done" } else { "Save" })
        .kind(PushKind::Primary)
        .build(&theme, |s: &mut S| act(s, DialogAction::Done));
    let new_folder =
        Push::new("New Folder").build(&theme, |s: &mut S| act(s, DialogAction::NewFolder));
    let content = col()
        .w_full()
        .child(Text::new(heading).weight(WeightName::Semibold).build())
        .child(form_field(label, false, field.build(&theme)))
        .child(form_field(
            "Folder",
            false,
            folder_picker(d, on_select::<S>(), on_toggle::<S>()),
        ))
        .child(dialog_actions(
            Some(new_folder),
            None,
            vec![second, confirm],
        ));
    let mut dialog = Dialog::new(SheetSize::Xs)
        .pad(space::XL)
        .place(place(&anchor));
    if active {
        dialog = dialog.on_dismiss(|s: &mut S, _| act(s, DialogAction::Done));
    }
    dialog.build("bookmark-dialog", || content)
}

/// `prompt({ title: "New Folder", placeholder: "Folder name", confirmTitle: "Create" })`
/// (`BookmarkDialog.tsx:63-68`).
pub fn new_folder_prompt<S: Host>(edit: &TextEdit) -> El {
    let theme = use_theme();
    let keys = FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| {
            act(s, DialogAction::CreateFolder)
        })),
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| {
            act(s, DialogAction::CancelPrompt)
        })),
        ..FieldKeys::default()
    };
    let field = TextField::new(
        edit,
        |s: &mut S| {
            s.ui_mut()
                .bookmark_dialogs
                .prompt
                .get_or_insert_with(|| TextEdit::new(""))
        },
        "Folder name",
    )
    .autofocus()
    .keys(keys)
    .build(&theme);
    let content = col()
        .w_full()
        .child(dialog_title("New Folder", None, None))
        .child(field.mt(space::L))
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Cancel").build(&theme, |s: &mut S| act(s, DialogAction::CancelPrompt)),
                Push::new("Create")
                    .kind(PushKind::Primary)
                    .build(&theme, |s: &mut S| act(s, DialogAction::CreateFolder)),
            ],
        ));
    Dialog::new(SheetSize::Xs)
        .pad(space::XL)
        .on_dismiss(|s: &mut S, _| act(s, DialogAction::CancelPrompt))
        .build("new-folder-prompt", || content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(address_bar: bool, sidebar_right: bool) -> DialogAnchor {
        DialogAnchor {
            address_bar,
            sidebar_right,
            sidebar_open: true,
            sidebar_width: 200.0,
            controls_row: 30.0,
            toolbar_top: 10.0,
            card_inset: 10.0,
            dock_gap: 6.0,
            toolbar_height: 40.0,
        }
    }

    #[test]
    fn the_dialog_hangs_under_the_toolbar_or_the_sidebar_field() {
        let under_toolbar = place(&anchor(false, false));
        assert_eq!(under_toolbar.top, Some(10.0 + 40.0 - tokens::BELOW_TOOLBAR));
        assert_eq!(under_toolbar.right, Some(10.0 + tokens::RIGHT_INSET));
        let right_sidebar = place(&anchor(false, true));
        assert_eq!(right_sidebar.right, Some(206.0 + tokens::RIGHT_INSET));
        let field = sidebar_header_with_field() + tokens::BELOW_FIELD;
        let left = place(&anchor(true, false));
        assert_eq!(
            (left.top, left.left),
            (Some(30.0 + field), Some(layout::SIDEBAR_INSET))
        );
        let right = place(&anchor(true, true));
        assert_eq!(
            (right.top, right.right),
            (Some(field), Some(layout::SIDEBAR_INSET))
        );
    }
}
