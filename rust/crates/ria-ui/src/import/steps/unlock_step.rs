// Ported from ardia apps/browser/src/components/import/steps/UnlockStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The unlock step: why macOS will ask for the computer password, the keychain item it names, and its footer.
//!
//! Changes from Ardia:
//! - The step reads the placeholder flow of `window::model`; "Continue" and "Skip Encrypted Data" are the fixture
//!   transitions of [`super`], which read no keychain item.

use rune::{El, col, row};

use super::{BackTo, back_to, imports_by_spaces, skip_encrypted_data, unlock_and_import};
use crate::import::window::model::{APP, ImportFixture};
use crate::import::window::parts::{error_text, handoff, spacer, title};
use crate::ui::controls::{Push, PushKind};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::import::ImportStep;

/// The lead of the handoff (UnlockStep.tsx:19-22): one password, or one per selected profile.
pub fn lead(many: bool) -> String {
    if many {
        "Some data is encrypted, so macOS will ask for your computer password once for each selected profile."
            .to_owned()
    } else {
        format!(
            "Some data is encrypted, so macOS will ask for your computer password to bring it securely into {APP}."
        )
    }
}

/// `UnlockBody` (UnlockStep.tsx:7-31).
pub fn body(flow: &ImportFixture) -> El {
    let (Some(source), ImportStep::Unlock { error, .. }) = (&flow.source, &flow.step) else {
        return col();
    };
    let service = source
        .keychain_service
        .clone()
        .unwrap_or_else(|| format!("{} Safe Storage", source.name));
    let detail = format!(
        "macOS may ask whether {APP} can use “{service}” from your keychain: it's the key {name} encrypts passwords, cookies, cards and open tabs with. Click Allow. Your data stays on this Mac.",
        name = source.name
    );
    col()
        .w_full()
        .child(title(
            "Unlock your data for import",
            Some(&format!(
                "{APP} can securely import logins, cookies and cards from your previous browser, so you stay signed in and don't have to enter your passwords again."
            )),
            false,
        ))
        .child(handoff(
            source.icon_path.as_deref(),
            "lock.fill",
            &lead(flow.source_profiles.len() > 1),
            &detail,
        ))
        .children(error.as_deref().map(error_text))
}

/// Where Back goes (UnlockStep.tsx:38): the profiles step when the source has one, else choose.
pub fn back_target(flow: &ImportFixture) -> BackTo {
    match &flow.source {
        Some(s) if s.profiles.len() > 1 || imports_by_spaces(Some(s)) => BackTo::Profiles,
        _ => BackTo::Choose,
    }
}

/// `UnlockFooter` (UnlockStep.tsx:33-45).
pub fn footer<S: 'static>(flow: &ImportFixture) -> El {
    let (Some(_), ImportStep::Unlock { unlocking, .. }) = (&flow.source, &flow.step) else {
        return col();
    };
    let theme = use_theme();
    let back = back_target(flow);
    row()
        .w_full()
        .items_center()
        .gap(space::M)
        .child(Push::new("Back").build(&theme, move |_: &mut S| back_to(back)))
        .child(spacer())
        .child(Push::new("Skip Encrypted Data").build(&theme, |_: &mut S| skip_encrypted_data()))
        .child(
            Push::new(if *unlocking {
                "Waiting for password..."
            } else {
                "Continue"
            })
            .kind(PushKind::Primary)
            .disabled(*unlocking)
            .build(&theme, |_: &mut S| unlock_and_import()),
        )
}
