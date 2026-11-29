// Ported from ardia apps/browser/src/components/extensions/InstallDialog.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `InstallDialog` and `PinDialog`: the install request of a window and its pin choices, in the shared dialog (A-022)
//! with pill buttons (A-008) and form checks (A-013).
//!
//! Changes from Ardia:
//! - An icon is a key that the toolbar fixture draws as a coloured disc ([`icon_pixels`]), not an image URL.
//! - `restoreFocus` has no port: the dialog is Rune's modal, which gives focus back to where it was, the page.

use rune::{El, ScrollSpec, col, el, row};

use super::fixture::{InstallRequest, Status, update};
use super::{EXTENSION_ICON, PERMISSIONS_MAX_HEIGHT, PIN_LIST_MAX_HEIGHT};
use crate::extensions::toolbar::fixture::{Extension, icon_pixels};
use crate::ui::controls::{CheckSize, Checkbox, ClickModifiers, Pill};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// The icon of an install request, [`EXTENSION_ICON`] points.
fn icon(key: &str, size: f32) -> El {
    el().size(size, size).pixels(&icon_pixels(key))
}

fn secondary(content: impl Into<String>) -> Text {
    Text::new(content).tone(|r| r.text_secondary)
}

/// The body of a request that has not failed: title, permissions, and the folder of an unpacked package.
fn request_body(request: &InstallRequest) -> El {
    let words = request.words();
    let mut body = col().w_full().child(dialog_title(
        &words.title,
        words.icon.as_deref().map(|k| icon(k, EXTENSION_ICON)),
        None,
    ));
    if words.warnings.is_empty() {
        body = body.child(
            secondary("This extension requires no special permissions.")
                .build()
                .mt(space::XL),
        );
    } else {
        let lines = words.warnings.iter().map(|w| {
            row()
                .gap(space::M)
                .mb(space::XS)
                .child(secondary("\u{2022}").build())
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .child(secondary(w.clone()).build()),
                )
        });
        body = body
            .child(Text::new("It can:").build().mt(space::XL).mb(space::S))
            .child(
                col()
                    .key("extension-install-permissions")
                    .w_full()
                    .max_h(PERMISSIONS_MAX_HEIGHT)
                    .min_h(0.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .children(lines),
            );
    }
    if let Some(path) = words.path {
        body = body.child(
            Text::new(format!("Loaded from {path}"))
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .lines(2)
                .build()
                .mt(space::ML),
        );
    }
    body
}

/// `InstallDialog` (`InstallDialog.tsx:17-90`) of `request`.
pub fn install_dialog<S: 'static>(request: &InstallRequest) -> El {
    let theme = use_theme();
    let key = request.key;
    let busy = request.busy();
    let failed = matches!(request.status, Status::Error(_));
    let cancel = move |_: &mut S| update(|f| f.cancel_install(Some(key)));
    let confirm = move |_: &mut S| update(|f| f.confirm_install(Some(key)));
    let mut dialog = Dialog::<S>::new(SheetSize::S).animated(true);
    if !busy {
        dialog = dialog.on_dismiss(move |s: &mut S, _| cancel(s));
    }
    dialog = if failed {
        dialog.on_submit(move |s: &mut S, _| cancel(s))
    } else {
        dialog.on_submit(move |s: &mut S, _| confirm(s))
    };
    let body = match &request.status {
        Status::Error(error) => col()
            .w_full()
            .child(dialog_title("Couldn't add the extension", None, None))
            .child(secondary(error.clone()).build().mt(space::S)),
        _ => request_body(request),
    };
    let actions = if failed {
        vec![Pill::prompt("OK").primary(true).build(&theme, cancel)]
    } else {
        let action = if busy {
            "Adding\u{2026}"
        } else {
            request.words().action
        };
        vec![
            Pill::prompt("Cancel").disabled(busy).build(&theme, cancel),
            Pill::prompt(action)
                .primary(true)
                .disabled(busy)
                .build(&theme, confirm),
        ]
    };
    dialog.build(&format!("extension-install-{key}"), move || {
        col()
            .w_full()
            .child(body)
            .child(dialog_actions(None, None, actions))
    })
}

/// `PinRow` (`InstallDialog.tsx:113-123`): a press on the row or its check flips the pin.
fn pin_row<S: 'static>(ext: &Extension) -> El {
    let theme = use_theme();
    let (id, pinned) = (ext.id.clone(), ext.pinned);
    let flip = {
        let id = id.clone();
        move |_: &mut S| update(|f| f.set_pinned(&id, !pinned))
    };
    let check = Checkbox::new(pinned).size(CheckSize::M).build(
        &theme,
        Some(move |_: &mut S, on: bool, _: ClickModifiers| update(|f| f.set_pinned(&id, on))),
    );
    let key = ext
        .action_icon
        .clone()
        .or(ext.icon.clone())
        .unwrap_or_default();
    row()
        .key(format!("extension-pin-{}", ext.id))
        .w_full()
        .items_center()
        .gap(space::ML)
        .py(space::S)
        .role("checkbox")
        .label(ext.name.clone())
        .on_press(flip)
        .child(check)
        .child(icon(&key, 16.0))
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .child(Text::new(ext.name.clone()).lines(1).build()),
        )
}

/// `PinDialog` (`InstallDialog.tsx:92-111`) over the extensions of the window, `list`.
pub fn pin_dialog<S: 'static>(list: &[Extension]) -> El {
    let theme = use_theme();
    let close = |_: &mut S| update(|f| f.close_pin_dialog());
    let body = if list.is_empty() {
        Text::new("No extensions are turned on.")
            .tone(|r| r.text_tertiary)
            .build()
            .mt(space::L)
    } else {
        col()
            .key("extension-pin-list")
            .w_full()
            .mt(space::L)
            .max_h(PIN_LIST_MAX_HEIGHT)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .children(list.iter().map(pin_row::<S>))
    };
    let done = Pill::prompt("Done").primary(true).build(&theme, close);
    Dialog::<S>::new(SheetSize::S)
        .animated(true)
        .on_dismiss(move |s: &mut S, _| close(s))
        .on_submit(move |s: &mut S, _| close(s))
        .build("extension-pin-dialog", move || {
            col()
                .w_full()
                .child(dialog_title(
                    "Pin Extensions",
                    None,
                    Some(Subtitle::Text(
                        "Pinned extensions appear in the toolbar, next to the address.".into(),
                    )),
                ))
                .child(body)
                .child(dialog_actions(None, None, vec![done]))
        })
}
