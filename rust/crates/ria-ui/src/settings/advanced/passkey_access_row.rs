// Ported from ardia apps/browser/src/components/settings/panes/PasskeyAccessRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PasskeyAccessRow`: the Passkeys row of the How engines differ sheet.
//!
//! Changes from Ardia:
//! - Ardia keeps the access in `useState` and reads it again when the app becomes active. The row reads
//!   [`placeholder_passkey_access`] each time it draws, so a change shows on the next frame.
//! - The placeholder answers `requestPasskeyAccess` at once, so "Allow Passkeys…" is never disabled while asking.

use rune::El;

use super::placeholder::{
    PasskeyAccessStatus, open_system_settings, placeholder_passkey_access, request_passkey_access,
};
use crate::host::Host;
use crate::settings::form::Row;
use crate::ui::controls::Push;
use crate::ui::theme::use_theme;

/// `PASSKEY_STATUS` (PasskeyAccessRow.tsx:7-12).
fn status_text(status: PasskeyAccessStatus) -> Option<&'static str> {
    match status {
        PasskeyAccessStatus::EntitlementRequired => None,
        PasskeyAccessStatus::DeviceNotConfigured => Some(
            "Passkeys aren't set up on this Mac. Set up iCloud Keychain or another passkey app in System \
             Settings, then reopen Ria.",
        ),
        PasskeyAccessStatus::NotDetermined => Some(
            "Allow Ria to use the passkeys saved on this Mac, from the Passwords app and other passkey apps, in \
             WebKit and Chromium pages.",
        ),
        PasskeyAccessStatus::Authorized => {
            Some("Websites can use the passkeys saved on this Mac, in WebKit and Chromium pages.")
        }
        PasskeyAccessStatus::Denied => Some(
            "Off. Turn Ria on in System Settings › Privacy & Security › Passkeys Access for Web Browsers.",
        ),
    }
}

/// `PasskeyAccessRow` (PasskeyAccessRow.tsx:14-39).
pub fn passkey_access_row<S: Host>(waiting: &str, title: &str) -> Option<El> {
    let access = placeholder_passkey_access();
    let row = Row::<S>::new().title(title.to_owned());
    if !access.entitled {
        return row.description(waiting.to_owned()).build();
    }
    let mut row = match status_text(access.status) {
        Some(text) => row.description(text),
        None => row,
    };
    let theme = use_theme();
    match access.status {
        PasskeyAccessStatus::NotDetermined => {
            row = row.child(
                Push::new("Allow Passkeys…").build(&theme, |_: &mut S| request_passkey_access()),
            );
        }
        PasskeyAccessStatus::Denied => {
            row = row.child(
                Push::new("Open System Settings").build(&theme, |_: &mut S| {
                    open_system_settings("x-apple.systempreferences:com.apple.preference.security")
                }),
            );
        }
        _ => {}
    }
    row.build()
}
