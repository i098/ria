// Ported from ardia apps/browser/src/components/settings/panes/ProfilePasswords.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PasswordSheet` (ProfilePasswords.tsx:202-309): one saved login, to view, copy, edit or delete.
//!
//! Changes from Ardia:
//! - The `useState` values live in [`PasswordSheet`], the `sheet` of the window's `PasswordsUi`, because a text field
//!   edits a `TextEdit` of the host state.
//! - The sheet draws over the Passwords page itself, not in the Settings window's sheet slot: the slot keeps a
//!   builder that cannot read the host state.
//! - `confirm` is an in-window dialog over the sheet; Ria has no system alert yet.
//! - The placeholder store answers at once, so `busy` holds only while the delete asks.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::{El, TextEdit, Tx, col, el, row, text};

use super::placeholder::{PasswordsSource, SavedPassword, placeholder_passwords};
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::pages::layout::host_label;
use crate::settings::form::{Row, group};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit, Push, PushKind, TextField};
use crate::ui::floating::{
    Dialog, SheetSize, Subtitle, dialog_actions, dialog_title, sheet as sheet_dialog,
};
use crate::ui::primitives::Text;
use crate::ui::theme::look::{font, with_mono};
use crate::ui::theme::{Theme, TypeSize, space, use_theme};

/// The width of the edit fields (ProfilePasswords.tsx:259, :269).
const FIELD_WIDTH: f32 = 220.0;
/// The most dots a hidden password shows (ProfilePasswords.tsx:273).
const MAX_DOTS: usize = 12;
/// `setError` text (ProfilePasswords.tsx:234).
const SAVE_ERROR: &str =
    "Couldn't confirm that the change was saved. It may still appear in the list in a moment.";

/// The state of `PasswordSheet` (ProfilePasswords.tsx:203-208).
#[derive(Clone, Default)]
pub struct PasswordSheet {
    pub saved: SavedPassword,
    pub username: TextEdit,
    /// `None` until the password is revealed.
    pub password: Option<TextEdit>,
    pub revealed: bool,
    pub editing: bool,
    pub error: Option<String>,
    pub busy: bool,
    /// The delete waits for the user to confirm it.
    pub confirm_delete: bool,
}

impl PasswordSheet {
    /// The sheet of `saved`, with its password revealed (ProfilePasswords.tsx:217).
    pub fn new(saved: SavedPassword) -> PasswordSheet {
        PasswordSheet {
            username: TextEdit::new(&saved.username),
            password: placeholder_passwords()
                .reveal(&saved.origin, &saved.username)
                .map(|p| TextEdit::new(&p)),
            saved,
            ..PasswordSheet::default()
        }
    }

    /// The password as the view mode shows it (ProfilePasswords.tsx:273).
    pub fn shown_password(&self) -> String {
        match &self.password {
            None => "…".to_owned(),
            Some(p) if self.revealed => p.text.clone(),
            Some(p) => "•".repeat(p.text.chars().count().min(MAX_DOTS)),
        }
    }
}

fn sheet_mut<S: Host>(s: &mut S) -> &mut PasswordSheet {
    s.ui_mut()
        .passwords
        .sheet
        .get_or_insert_with(PasswordSheet::default)
}

/// `closeSettingsSheet`.
pub fn close<S: Host>(s: &mut S) {
    s.ui_mut().passwords.sheet = None;
}

/// `save` (ProfilePasswords.tsx:224-236).
fn save<S: Host>(s: &mut S) {
    let sheet = sheet_mut(s);
    sheet.error = None;
    let saved = &sheet.saved;
    let username = (sheet.username.text != saved.username).then(|| sheet.username.text.clone());
    let password = sheet.password.as_ref().map(|p| p.text.clone());
    if !placeholder_passwords().update(&saved.origin, &saved.username, username, password) {
        sheet.error = Some(SAVE_ERROR.to_owned());
        return;
    }
    close(s);
}

/// The answer to the delete confirm (ProfilePasswords.tsx:245-248).
fn answer_delete<S: Host>(yes: bool) -> impl Fn(&mut S) + 'static {
    move |s: &mut S| {
        let sheet = sheet_mut(s);
        sheet.confirm_delete = false;
        sheet.busy = false;
        if yes {
            placeholder_passwords().delete(&sheet.saved.origin, &sheet.saved.username);
            close(s);
        }
    }
}

thread_local! {
    /// The hover flag of each icon button of the sheet, kept across frames.
    static LITS: RefCell<HashMap<&'static str, Lit>> = RefCell::new(HashMap::new());
}

/// An icon button of the sheet (kit A-005), `size="m"`, with `on_press`.
fn icon_button<S: Host>(
    theme: &Theme,
    icon: &'static str,
    tip: &'static str,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let lit = LITS.with(|l| l.borrow_mut().entry(tip).or_default().clone());
    // The kit button's handler has no `Tx`; the press below replaces it to reach the clipboard.
    IconButton::new(icon)
        .size(IconSize::M)
        .tooltip(tip)
        .build(theme, &lit, |_: &mut S, _| {}, None)
        .on_press_tx(on_press)
}

/// A copy button that writes `copied` to the clipboard.
fn copy_button<S: Host>(theme: &Theme, tip: &'static str, copied: Option<String>) -> El {
    icon_button::<S>(theme, "doc.on.doc", tip, move |_: &mut S, tx: &mut Tx| {
        if let Some(copied) = &copied {
            tx.copy(copied.clone());
        }
    })
}

/// The Username row's control (ProfilePasswords.tsx:258-265).
fn username_control<S: Host>(theme: &Theme, sheet: &PasswordSheet) -> El {
    if sheet.editing {
        return TextField::new(&sheet.username, |s: &mut S| &mut sheet_mut(s).username, "")
            .width(FIELD_WIDTH)
            .build(theme);
    }
    row()
        .items_center()
        .gap(space::XS)
        .child(Text::new(sheet.saved.username.clone()).build())
        .child(copy_button::<S>(
            theme,
            "Copy Username",
            Some(sheet.saved.username.clone()),
        ))
}

/// The Password row's control (ProfilePasswords.tsx:268-278).
fn password_control<S: Host>(theme: &Theme, sheet: &PasswordSheet) -> El {
    if sheet.editing {
        let empty = TextEdit::default();
        let mut field = TextField::new(
            sheet.password.as_ref().unwrap_or(&empty),
            |s: &mut S| sheet_mut(s).password.get_or_insert_with(TextEdit::default),
            "",
        )
        .width(FIELD_WIDTH);
        if !sheet.revealed {
            field = field.secure();
        }
        return field.build(theme);
    }
    let shown = sheet.shown_password();
    let value = if sheet.revealed {
        text(shown)
            .font(with_mono(font(TypeSize::Body)))
            .color(theme.roles.text_primary)
    } else {
        Text::new(shown).build()
    };
    let (eye, tip) = if sheet.revealed {
        ("eye.slash", "Hide")
    } else {
        ("eye", "Show")
    };
    row()
        .items_center()
        .gap(space::XS)
        .child(value)
        .child(icon_button::<S>(theme, eye, tip, |s: &mut S, _| {
            let sheet = sheet_mut(s);
            sheet.revealed = !sheet.revealed;
        }))
        .child(copy_button::<S>(
            theme,
            "Copy Password",
            sheet.password.as_ref().map(|p| p.text.clone()),
        ))
}

/// The buttons under the rows (ProfilePasswords.tsx:287-306).
fn actions<S: Host>(theme: &Theme, sheet: &PasswordSheet) -> El {
    let delete = Push::new("Delete")
        .kind(PushKind::Destructive)
        .disabled(sheet.busy)
        .build(theme, |s: &mut S| {
            let sheet = sheet_mut(s);
            sheet.busy = true;
            sheet.confirm_delete = true;
        });
    let buttons = if sheet.editing {
        let no_password = sheet.password.as_ref().is_none_or(|p| p.text.is_empty());
        vec![
            Push::new("Cancel")
                .disabled(sheet.busy)
                .build(theme, |s: &mut S| {
                    let sheet = sheet_mut(s);
                    sheet.error = None;
                    sheet.editing = false;
                }),
            Push::new("Save")
                .kind(PushKind::Primary)
                .disabled(no_password || sheet.busy)
                .build(theme, save::<S>),
        ]
    } else {
        vec![
            Push::new("Edit").build(theme, |s: &mut S| sheet_mut(s).editing = true),
            Push::new("Done")
                .kind(PushKind::Primary)
                .build(theme, close::<S>),
        ]
    };
    dialog_actions(Some(delete), None, buttons)
}

/// The confirm of a delete (ProfilePasswords.tsx:239-244).
fn confirm<S: Host>(theme: &Theme, host: &str) -> El {
    let title = format!("Delete the password for {host}?");
    Dialog::<S>::new(SheetSize::Xs)
        .on_dismiss(|s: &mut S, _| answer_delete::<S>(false)(s))
        .build("password-delete-confirm", || {
            col()
                .w_full()
                .child(dialog_title(
                    &title,
                    None,
                    Some(Subtitle::Text(
                        "You won't be able to sign in with it automatically any more.".to_owned(),
                    )),
                ))
                .child(dialog_actions(
                    None,
                    None,
                    vec![
                        Push::new("Cancel").build(theme, answer_delete::<S>(false)),
                        Push::new("Delete")
                            .kind(PushKind::Destructive)
                            .build(theme, answer_delete::<S>(true)),
                    ],
                ))
        })
}

/// `PasswordSheet` (ProfilePasswords.tsx:251-308). The sheet has no open motion (rust/ANIMATIONS.md:645).
pub fn view<S: Host>(sheet: &PasswordSheet) -> El {
    let theme = use_theme();
    let host = host_label(&sheet.saved.origin);
    let favicons = PlaceholderFavicons::themed(theme.dark);
    let mut icon = FaviconProps::new(sheet.saved.origin.clone());
    icon.size = 20.0;
    let rows = group(
        None,
        [
            Row::<S>::new()
                .title("Website")
                .description(sheet.saved.origin.clone())
                .build(),
            Row::<S>::new()
                .title("Username")
                .child(username_control::<S>(&theme, sheet))
                .build(),
            Row::<S>::new()
                .title("Password")
                .child(password_control::<S>(&theme, sheet))
                .build(),
        ],
    );
    let mut body = col()
        .w_full()
        .child(dialog_title(&host, Some(favicon(&*favicons, &icon)), None))
        .child(col().w_full().mt(space::XL).children(rows));
    if let Some(error) = &sheet.error {
        body = body.child(
            Text::new(error.clone())
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::ML),
        );
    }
    body = body.child(actions::<S>(&theme, sheet));
    let mut layer = el().key("password-sheet").w_full().h_full().child(
        sheet_dialog::<S>(SheetSize::M, true, |s: &mut S, _| close(s))
            .animated(false)
            .build("password-sheet-dialog", || body),
    );
    if sheet.confirm_delete {
        layer = layer.child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .child(confirm::<S>(&theme, &host)),
        );
    }
    layer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_password_shows_at_most_twelve_dots() {
        let mut sheet = PasswordSheet {
            password: Some(TextEdit::new("a-very-long-password-indeed")),
            ..PasswordSheet::default()
        };
        assert_eq!(sheet.shown_password(), "•".repeat(12));
        sheet.revealed = true;
        assert_eq!(sheet.shown_password(), "a-very-long-password-indeed");
        sheet.password = Some(TextEdit::new("abc"));
        sheet.revealed = false;
        assert_eq!(sheet.shown_password(), "•••");
        sheet.password = None;
        assert_eq!(sheet.shown_password(), "…");
    }
}
