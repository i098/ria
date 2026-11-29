// Ported from ardia apps/browser/src/components/plugins/SettingsConsentSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SettingsConsentSheet`: the Settings presenter of the consent sheet.
//!
//! Changes from Ardia:
//! - `presentSettingsConsent` has no port: the placeholder keeps a request until its owner answers it, so there is
//!   no orphaned request to release on unmount (consentSurface.ts:25-32), and Rune draws the sheet on the same draw.

use rune::{El, el};

use super::fixture::ConsentOwner;
use super::{sheet, with_consent};
use crate::host::Host;

/// `SettingsConsentSheet` (SettingsConsentSheet.tsx:6-24): the sheet only for a request that Settings owns, keyed
/// on its ID and hash by [`sheet::view`].
pub fn view<S: Host>() -> El {
    let asked = with_consent(|c| {
        let f = &c.fixture;
        f.consent
            .clone()
            .filter(|r| f.owner_of(r) == Some(ConsentOwner::Settings))
    });
    match asked {
        Some(request) => sheet::view::<S>(&request, ConsentOwner::Settings),
        None => el(),
    }
}
