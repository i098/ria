// Ported from ardia apps/browser/src/state/plugins/consentWords.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the plugin consent sheet: one consent request, its listing, the saved approval, the
//! Program Control setting and the never-chosen profile count.
//!
//! A store replaces [`PluginConsentFixture`] later: `state/plugins/consentSurface` (owner, dismiss, confirm),
//! `state/plugins/store` (request, listing, records), `state/app/programControlSetting` and
//! `state/site/passwordManager`. Every state change and action result stays inside the fixture.
//!
//! Changes from Ardia:
//! - The manifest keeps its permission lines ready to show; only the lines that depend on the context
//!   (`consent.ts:65-78`) are made here.

/// `ConsentVerb` (consentWords.ts:3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsentVerb {
    Install,
    Update,
    TurnOn,
}

impl ConsentVerb {
    /// `CONSENT_WORDS` (consentWords.ts:5-9): the verb of the title and the title of the button.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            ConsentVerb::Install => ("Install", "Install"),
            ConsentVerb::Update => ("Update", "Update"),
            ConsentVerb::TurnOn => ("Turn on", "Turn On"),
        }
    }
}

/// `consentVerb` (consentWords.ts:11-14): a plugin that is not official turns on; an approval of another hash updates.
pub fn consent_verb(official: bool, approved: Option<&str>, hash: &str) -> ConsentVerb {
    if !official {
        return ConsentVerb::TurnOn;
    }
    match approved {
        Some(approved) if approved != hash => ConsentVerb::Update,
        _ => ConsentVerb::Install,
    }
}

/// `ConsentLine` (consent.ts:7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsentLine {
    pub icon: &'static str,
    pub text: String,
}

fn line(icon: &'static str, text: impl Into<String>) -> ConsentLine {
    ConsentLine {
        icon,
        text: text.into(),
    }
}

/// The parts of a plugin manifest that the sheet shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub title: String,
    pub description: String,
    pub icon: Option<&'static str>,
    /// The runtime and permission lines (`consent.ts:67`).
    pub lines: Vec<ConsentLine>,
    /// The settings, page, command and tool lines (`consent.ts:69-74`).
    pub more: Vec<ConsentLine>,
    /// `permissions.control`.
    pub control: bool,
    /// `passwordManager`: the plugin fills login and verification code fields.
    pub password_manager: bool,
}

/// A listing of the store: the manifest of one hash, or none when the manifest did not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub hash: String,
    pub official: bool,
    pub manifest: Option<Manifest>,
}

/// `PluginsStore["consent"]`: the request that the sheet answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsentRequest {
    pub id: u64,
    pub name: String,
    pub hash: String,
}

/// `ConsentOwner` (consentSurface.ts): the surface that shows a request. Settings and onboarding never share one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsentOwner {
    Settings,
    Onboarding,
}

/// `ConsentContext` (consent.ts:61).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsentContext {
    pub control_off: bool,
    pub official: bool,
    pub moves_profiles: u32,
}

/// `CONTROL_OFF_LINE` (consent.ts:63).
pub const CONTROL_OFF_LINE: &str = "Control is off, as you set it, and installing this leaves it off. To let programs drive Ardia, turn on \u{201c}Let programs control Ardia\u{201d} in Settings \u{203a} Advanced";

/// `consentLines` (consent.ts:65-78) over the ready lines of the manifest.
pub fn consent_lines(m: &Manifest, context: ConsentContext) -> Vec<ConsentLine> {
    let mut lines = m.lines.clone();
    if m.control && context.control_off {
        // shortcut: Ardia draws "hand.raised.slash"; the glyph kit has no such glyph yet, add it to the kit then.
        lines.push(line("hand.raised", CONTROL_OFF_LINE));
    }
    lines.extend(m.more.iter().cloned());
    if m.password_manager {
        lines.extend(password_manager_lines(m, context));
    }
    lines
}

/// `passwordManagerLines` (consent.ts:11-23).
fn password_manager_lines(m: &Manifest, context: ConsentContext) -> Vec<ConsentLine> {
    let mut lines = vec![line(
        "key.fill",
        "Becomes a password manager you can pick for each profile. Profiles that use it stop offering to save passwords in Ardia",
    )];
    let moves = if context.official {
        context.moves_profiles
    } else {
        0
    };
    if moves > 0 {
        let profiles = if moves == 1 {
            "1 profile".to_owned()
        } else {
            format!("{moves} profiles")
        };
        lines.push(line(
            "person.2",
            format!(
                "Moves {profiles} that never picked a password manager to {}",
                m.title
            ),
        ));
    }
    lines.push(line(
        "key",
        "Shows a key in login and verification code fields on every site. It opens macOS's Passwords panel there, which fills the field; the plugin never sees what's filled",
    ));
    lines
}

/// The placeholder of the plugin store and the consent surface for one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginConsentFixture {
    pub consent: Option<ConsentRequest>,
    /// The surface that asked for the request (`consentOwner`).
    pub owner: ConsentOwner,
    pub listing: Listing,
    /// The hash the user approved before (`records[name].approved`).
    pub approved: Option<String>,
    /// `useControlTurnedOff`.
    pub control_off: bool,
    /// `useNeverChosenCount`.
    pub never_chosen: u32,
    next_id: u64,
}

impl PluginConsentFixture {
    /// `consentListing` (store.ts): the listing of the request's plugin.
    pub fn listing(&self, name: &str) -> Option<&Listing> {
        (name == FIXTURE_NAME).then_some(&self.listing)
    }

    /// `consentVerbOf` (consentWords.ts:16-17).
    pub fn verb(&self, request: &ConsentRequest) -> ConsentVerb {
        let official = self
            .listing(&request.name)
            .and_then(|l| l.manifest.as_ref().map(|_| l.official))
            .unwrap_or(false);
        consent_verb(official, self.approved.as_deref(), &request.hash)
    }

    /// `consentOwner` (consentSurface.ts:39-42).
    pub fn owner_of(&self, request: &ConsentRequest) -> Option<ConsentOwner> {
        (self.consent.as_ref() == Some(request)).then_some(self.owner)
    }

    /// `owns` (consentSurface.ts:44-47).
    fn owns(&self, owner: ConsentOwner, id: u64) -> bool {
        self.consent.as_ref().is_some_and(|c| c.id == id) && self.owner == owner
    }

    /// `dismissConsentAs` (consentSurface.ts:62): the owner of request `id` drops it.
    pub fn dismiss_as(&mut self, owner: ConsentOwner, id: u64) -> bool {
        self.owns(owner, id) && self.consent.take().is_some()
    }

    /// `confirmConsentAs` (consentSurface.ts:51-60): the owner of request `id` approves its hash.
    pub fn confirm_as(&mut self, owner: ConsentOwner, id: u64) -> bool {
        if !self.owns(owner, id) {
            return false;
        }
        self.approved = self.consent.take().map(|c| c.hash);
        true
    }

    /// `requestPluginConsent` (lifecycle.ts:215-220): `owner` asks for the fixture plugin with a new request ID.
    /// A request that is open stays, so a second ask fails.
    pub fn request(&mut self, owner: ConsentOwner) -> bool {
        if self.consent.is_some() {
            return false;
        }
        self.next_id += 1;
        self.owner = owner;
        self.consent = Some(ConsentRequest {
            id: self.next_id,
            name: FIXTURE_NAME.to_owned(),
            hash: REQUEST_HASH.to_owned(),
        });
        true
    }
}

const FIXTURE_NAME: &str = "vault";
const REQUEST_HASH: &str = "sha256-4f1c9e";
const OTHER_HASH: &str = "sha256-a07d22";

/// `plugin_consent_fixture`: an official password manager that asks Settings for approval. With `changed`, the
/// listing's hash differs from the request's, as when the plugin changes while the sheet is open.
pub fn plugin_consent_fixture(changed: bool) -> PluginConsentFixture {
    let manifest = Manifest {
        title: "Vault".to_owned(),
        description: "Fills your logins and verification codes from your Vault account.".to_owned(),
        icon: Some("key.fill"),
        lines: vec![
            line(
                "gearshape",
                "Runs a program in the background: vault-agent --serve",
            ),
            line(
                "hand.raised",
                "Lets any program you run drive your tabs and pages, with your logins, while control is on in Settings \u{203a} Advanced",
            ),
            line(
                "network",
                "That program may connect to the internet and to servers on this Mac, and a server it starts may listen on your network address",
            ),
            line(
                "text.magnifyingglass",
                "Reads the text of the tab you're on, for 30 seconds after you use it. Never in private windows",
            ),
            line("bell", "Hears these events: tabs.activated, page.loaded"),
            line(
                "key",
                "Keeps secrets, like sign-in tokens, in your Keychain",
            ),
        ],
        more: vec![
            line(
                "slider.horizontal.3",
                "Changes these settings while it's on: savePasswords",
            ),
            line("list.bullet", "Adds 2 settings to its page here"),
            line("command", "Adds to the command bar: Lock Vault, Open Vault"),
        ],
        control: true,
        password_manager: true,
    };
    PluginConsentFixture {
        consent: Some(ConsentRequest {
            id: 1,
            name: FIXTURE_NAME.to_owned(),
            hash: REQUEST_HASH.to_owned(),
        }),
        owner: ConsentOwner::Settings,
        listing: Listing {
            hash: if changed { OTHER_HASH } else { REQUEST_HASH }.to_owned(),
            official: true,
            manifest: Some(manifest),
        },
        approved: None,
        control_off: true,
        never_chosen: 2,
        next_id: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_owner_of_the_current_request_closes_it() {
        let mut fixture = plugin_consent_fixture(false);
        assert!(
            !fixture.request(ConsentOwner::Onboarding),
            "a request is open"
        );
        assert!(!fixture.dismiss_as(ConsentOwner::Onboarding, 1));
        assert!(!fixture.confirm_as(ConsentOwner::Settings, 2));
        assert!(fixture.confirm_as(ConsentOwner::Settings, 1));
        assert_eq!(fixture.approved.as_deref(), Some(REQUEST_HASH));
        assert!(!fixture.dismiss_as(ConsentOwner::Settings, 1));
        assert!(fixture.request(ConsentOwner::Onboarding));
        assert!(fixture.dismiss_as(ConsentOwner::Onboarding, 2));
    }

    #[test]
    fn the_context_adds_the_control_and_profile_lines() {
        let fixture = plugin_consent_fixture(false);
        let m = fixture.listing.manifest.as_ref().unwrap();
        let context = ConsentContext {
            control_off: true,
            official: true,
            moves_profiles: 2,
        };
        let lines = consent_lines(m, context);
        assert!(lines.iter().any(|l| l.text == CONTROL_OFF_LINE));
        assert!(lines.iter().any(|l| l.text.starts_with("Moves 2 profiles")));
        let plain = consent_lines(m, ConsentContext::default());
        assert_eq!(plain.len(), lines.len() - 2);
    }

    #[test]
    fn the_verb_follows_the_listing_and_the_saved_approval() {
        assert_eq!(consent_verb(false, None, "a"), ConsentVerb::TurnOn);
        assert_eq!(consent_verb(true, Some("a"), "a"), ConsentVerb::Install);
        assert_eq!(consent_verb(true, Some("b"), "a"), ConsentVerb::Update);
    }
}
