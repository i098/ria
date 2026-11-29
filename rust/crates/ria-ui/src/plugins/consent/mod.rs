// Ported from ardia apps/browser/src/components/plugins/PluginConsentSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Route::PluginConsent` (issue #247): the plugin consent sheet over the placeholder of [`fixture`].
//!
//! Changes from Ardia:
//! - The sheet is an overlay route. Settings and onboarding both open it with [`ask`]; the request keeps its owner,
//!   so each answers only its own request.
//! - `RIA_CONSENT_LISTING=changed` launches the fixture with a changed listing, the state Ardia reaches when the
//!   plugin changes while the sheet is open.
//! - The fixture starts with its request open only for `RIA_OPEN=plugin-consent`; any other launch, Settings too,
//!   starts with no request, so the sheet shows only when a plugin asks (issue #446).

pub mod fixture;
pub mod settings_sheet;
pub mod sheet;

use std::cell::RefCell;

use rune::{Cx, El, el};

use self::fixture::{ConsentOwner, PluginConsentFixture, plugin_consent_fixture};
use self::sheet::ConsentKeyState;
use crate::host::Host;
use crate::route::Route;

/// The state of the consent surface: the placeholder store and the key state of the mounted sheet.
pub struct Consent {
    pub fixture: PluginConsentFixture,
    keys: (String, ConsentKeyState),
}

impl Consent {
    /// The key state of the sheet keyed `key`; a new key starts fresh, as a remount does.
    fn keys_for(&mut self, key: &str) -> &mut ConsentKeyState {
        if self.keys.0 != key {
            self.keys = (key.to_owned(), ConsentKeyState::default());
        }
        &mut self.keys.1
    }
}

thread_local! {
    // shortcut: the consent state lives here because `Ui` has no field for it; move it into the host state when the
    // plugin store gives the screens their state.
    static CONSENT: RefCell<Consent> = RefCell::new(Consent {
        fixture: launch_fixture(
            std::env::var("RIA_OPEN").as_deref().unwrap_or(""),
            std::env::var("RIA_CONSENT_LISTING").as_deref() == Ok("changed"),
        ),
        keys: (String::new(), ConsentKeyState::default()),
    });
}

/// The fixture of a launch with `RIA_OPEN=open`: the request stays open only when the launch opens the sheet.
fn launch_fixture(open: &str, changed: bool) -> PluginConsentFixture {
    let mut fixture = plugin_consent_fixture(changed);
    if Route::parse(open) != Route::PluginConsent {
        fixture.consent = None;
    }
    fixture
}

/// Runs `f` on the consent state of this thread.
pub fn with_consent<R>(f: impl FnOnce(&mut Consent) -> R) -> R {
    CONSENT.with(|c| f(&mut c.borrow_mut()))
}

/// The plugin approval trigger of Settings and onboarding (SettingsConsentSheet.tsx:6-24, PluginsStep.tsx:8):
/// `owner` asks for approval and the sheet opens. A request that is open stays.
pub fn ask<S: Host>(state: &mut S, owner: ConsentOwner) {
    if with_consent(|c| c.fixture.request(owner)) {
        state.ui_mut().open(Route::PluginConsent);
    }
}

/// The sheet of the current request, drawn by the presenter of its owner.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let asked = with_consent(|c| c.fixture.consent.clone().map(|r| (c.fixture.owner, r)));
    match asked {
        Some((ConsentOwner::Settings, _)) => settings_sheet::view::<S>(),
        Some((ConsentOwner::Onboarding, request)) => {
            sheet::view::<S>(&request, ConsentOwner::Onboarding)
        }
        None => el(),
    }
}

#[cfg(test)]
mod tests {
    use super::launch_fixture;

    #[test]
    fn only_the_consent_launch_opens_a_request() {
        assert!(launch_fixture("plugin-consent", false).consent.is_some());
        assert!(launch_fixture("settings", false).consent.is_none());
        assert!(launch_fixture("", true).consent.is_none());
    }
}
