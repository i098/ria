// Ported from ardia apps/browser/src/components/import/steps/SafariStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Safari page and the access page of a protected browser: their bodies and their footers.
//!
//! Changes from Ardia:
//! - The bodies read the placeholder flow of [`super::model`]; its actions simulate the native module.
//! - A Safari icon file is not drawn (see `parts`).

use rune::{El, col, el, row};

use super::model::{self, APP, ImportFixture};
use super::parts::{
    error_text, file_drop, full_disk_access_steps, section_header, spacer, target_picker, title,
};
use crate::ui::controls::{Checkbox, Push, PushKind};
use crate::ui::primitives::Text;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::import::ImportStep;

/// `EXPORT_STEPS` (SafariStep.tsx:10).
fn export_steps() -> [String; 3] {
    [
        "Open Safari".to_owned(),
        "File menu › Export Browsing Data to File".to_owned(),
        format!("Upload the .zip file to {APP}"),
    ]
}

/// `SafariBody` (SafariStep.tsx:12-50): direct import when Full Disk Access is granted, else the access steps and the
/// export instructions. Both end with the drop target and the error.
pub fn safari_body<S: 'static>(flow: &ImportFixture) -> El {
    let error = match &flow.step {
        ImportStep::Safari { error } => error.clone(),
        _ => None,
    };
    let drop = file_drop::<S>(flow.drop_over);
    let page = if flow.full_disk_access {
        granted::<S>(flow)
    } else {
        col()
            .w_full()
            .child(title(
                &format!("Give {APP} access to Safari"),
                Some(&format!(
                    "To import Safari's bookmarks, history and tabs directly, {APP} needs Full Disk Access."
                )),
                false,
            ))
            .child(full_disk_access_steps::<S>())
            .child(section_header(
                "Or import everything (including passwords) from an export file:",
            ))
            .child(
                col()
                    .gap(space::S)
                    .mb(space::L)
                    .children(export_steps().iter().enumerate().map(|(i, step)| {
                        Text::new(format!("{}. {step}", i + 1))
                            .size(TypeSize::Small)
                            .tone(|r| r.text_secondary)
                            .build()
                    })),
            )
    };
    page.child(drop)
        .children(error.as_deref().map(error_text))
}

/// The granted half of `SafariBody` (SafariStep.tsx:16-36).
fn granted<S: 'static>(flow: &ImportFixture) -> El {
    let theme = use_theme();
    let cookies = Checkbox::new(flow.safari_cookies)
        .label("Cookies (stay signed in)")
        .build(
            &theme,
            Some(|_: &mut S, on: bool, _| model::set_safari_cookies(on)),
        );
    let details = col()
        .grow(1.0)
        .shrink()
        .child(
            Text::new("Bookmarks, history, Reading List and tabs")
                .weight(WeightName::Semibold)
                .build(),
        )
        .child(
            Text::new("Full Disk Access is granted.")
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        )
        .child(el().mt(space::M).child(cookies));
    let direct = row()
        .w_full()
        .items_center()
        .gap(space::L)
        .child(details)
        .child(
            Push::new("Import from Safari")
                .kind(PushKind::Primary)
                .build(&theme, |_: &mut S| model::import_safari_direct()),
        );
    col()
        .w_full()
        .child(title(
            "Import from Safari",
            Some(&format!(
                "{APP} can read Safari directly. Bring your bookmarks, history, Reading List, open tabs and sign-ins into {APP}."
            )),
            false,
        ))
        .child(direct)
        .child(section_header(
            "Passwords and payment cards can't be read directly — import them from an export file:",
        ))
}

/// `SafariFooter` (SafariStep.tsx:52-61): Back, the destination picker and Cancel.
pub fn safari_footer<S: 'static>(flow: &ImportFixture) -> El {
    let theme = use_theme();
    row()
        .w_full()
        .items_center()
        .gap(space::M)
        .child(Push::new("Back").build(&theme, |_: &mut S| model::back_to_choose()))
        .child(spacer())
        .child(target_picker::<S>(flow.target, &flow.profiles))
        .child(Push::new("Cancel").build(&theme, |_: &mut S| model::close_import()))
}

/// `AccessBody` (SafariStep.tsx:63-77): the access steps for another protected browser, by its name.
pub fn access_body<S: 'static>(flow: &ImportFixture) -> El {
    let Some(source) = &flow.source else {
        return el();
    };
    col()
        .w_full()
        .child(title(
            &format!("Give {APP} access to {}", source.name),
            Some(&format!(
                "macOS protects {name}'s data from other apps. To import your bookmarks, history, tabs, passwords and cookies, {APP} needs Full Disk Access.",
                name = source.name
            )),
            false,
        ))
        .child(full_disk_access_steps::<S>())
}

/// `AccessFooter` (SafariStep.tsx:79-88): Back and Cancel.
pub fn access_footer<S: 'static>(flow: &ImportFixture) -> El {
    if flow.source.is_none() {
        return el();
    }
    let theme = use_theme();
    row()
        .w_full()
        .items_center()
        .gap(space::M)
        .child(Push::new("Back").build(&theme, |_: &mut S| model::back_to_choose()))
        .child(spacer())
        .child(Push::new("Cancel").build(&theme, |_: &mut S| model::close_import()))
}
