// Ria original, no Ardia source.

//! What the Passwords section and page read from stores that Ria does not have yet. Each item names the Ardia store
//! that replaces it. Every write changes the in-memory copy, so the screen answers at once.
//!
//! - [`PasswordsSource`] and [`placeholder_passwords`]: state/site/passwords and state/site/savedPasswords.
//! - [`AutofillPrefs`] and [`placeholder_autofill_prefs`]: `passwordAutofill`, `autofillEnabled`,
//!   `autofillToggleAsked`, `setPasswordAutofillFor` and `setAutofillFor` of state/settings/paneData.
//! - [`PasswordManagerSource`] and [`placeholder_password_manager`]: state/site/passwordManager and the listings of
//!   the plugins store.
//!
//! `RIA_PASSWORDS_SCENE` seeds the placeholders once, for a proof render: a comma list of `light`, `dark`, `section`
//! (the Passwords and autofill section), `locked`, `sheet` (the sheet of the first login), `edit` (that sheet in edit
//! mode), `no-match` (a search that finds nothing), `manager-plugin` (1Password handles logins), `manager-off` (the
//! chosen plugin is off), `manager-missing` (the chosen plugin is not installed), `shared` (another profile shares the
//! choice), `extension` (an extension keeps password saving off), `save-fails` (a save is not confirmed) and
//! `outside-applications` (Ria does not run from the Applications folder).

use std::cell::{Cell, RefCell};

use ria_state::settings::SettingsAppearance;

use crate::settings::form::placeholder::update_placeholder_settings;

/// One saved login (`SavedPassword` of state/site/passwords).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedPassword {
    pub origin: String,
    pub username: String,
}

/// What `importPasswordsCsv` gives: the user cancelled the file panel, or the counts of the import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportResult {
    Cancelled,
    Imported { saved: usize, skipped: usize },
}

/// `PasswordExportStatus`, with the path of a written file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportStatus {
    Cancelled,
    Succeeded { path: Option<String> },
    WriteFailed,
    ReauthFailed,
    InProgress,
}

/// The saved logins of the profile and their lock.
pub trait PasswordsSource {
    /// `usePasswordsUnlocked`.
    fn unlocked(&self) -> bool;
    /// `unlockPasswordsFor`.
    fn unlock(&self);
    /// `listPasswords`.
    fn list(&self) -> Vec<SavedPassword>;
    /// `getNeverSavePasswordOrigins`.
    fn never_save(&self) -> Vec<String>;
    /// `revealPassword`.
    fn reveal(&self, origin: &str, username: &str) -> Option<String>;
    /// `updatePassword`: true when the change is saved.
    fn update(
        &self,
        origin: &str,
        username: &str,
        new_username: Option<String>,
        password: Option<String>,
    ) -> bool;
    /// `deletePassword`.
    fn delete(&self, origin: &str, username: &str) -> bool;
    /// `setNeverSavePasswords(profile, origin, false)`.
    fn remove_never_save(&self, origin: &str);
    /// `importPasswordsCsv`: the file panel, then the import. `Err` carries the reason.
    fn import_csv(&self) -> Result<ImportResult, String>;
    /// `exportPasswords`.
    fn export_csv(&self) -> ExportStatus;
}

/// The kinds of autofill the profile can turn on and off (`autofillToggleAsked`'s kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutofillKind {
    Passwords,
    Addresses,
    Cards,
}

/// `autofillEnabled`: whether addresses and cards fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutofillEnabled {
    pub addresses: bool,
    pub cards: bool,
}

/// The autofill switches of the profile. `None` is a value that has not loaded.
pub trait AutofillPrefs {
    /// `passwordAutofill`: the value in force.
    fn password_autofill(&self) -> Option<bool>;
    /// `autofillEnabled`.
    fn enabled(&self) -> Option<AutofillEnabled>;
    /// `autofillToggleAsked`: the value the user asked for, which an extension can override.
    fn asked(&self, kind: AutofillKind) -> Option<bool>;
    /// `setPasswordAutofillFor`.
    fn set_password_autofill(&self, on: bool);
    /// `setAutofillFor`.
    fn set_autofill(&self, kind: AutofillKind, on: bool);
}

/// A plugin that is an active password manager (`ManagerPlugin`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagerPlugin {
    pub name: &'static str,
    pub title: &'static str,
}

/// The plugin of the stored choice: its title, and whether it is installed (`StoredPlugin`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPlugin {
    pub title: String,
    pub installed: bool,
}

/// The password manager of the profile. A choice is `"ardia"`, `"none"` or `"plugin:<name>"`.
pub trait PasswordManagerSource {
    /// `useManagerPlugins`: the password manager plugins that are on.
    fn manager_plugins(&self) -> Vec<ManagerPlugin>;
    /// `useStoredPasswordManager`: the stored choice, if any.
    fn stored(&self) -> Option<String>;
    /// `useProfilePasswordManager`: the choice in force.
    fn effective(&self) -> String;
    /// `useStoredPlugin`: the plugin of the stored choice.
    fn stored_plugin(&self) -> Option<StoredPlugin>;
    /// `useProfilesSharingChoice`: the names of the other profiles that share the choice.
    fn sharing(&self) -> Vec<String>;
    /// `choosePasswordManager`.
    fn choose(&self, choice: &str);
}

/// `choicePlugin`: the plugin name of a `plugin:` choice.
pub fn choice_plugin(choice: &str) -> Option<&str> {
    choice.strip_prefix("plugin:")
}

struct Login {
    saved: SavedPassword,
    password: String,
}

struct Store {
    unlocked: bool,
    logins: Vec<Login>,
    never: Vec<String>,
    save_fails: bool,
    password_autofill: bool,
    passwords_asked: bool,
    enabled: AutofillEnabled,
    /// An extension keeps the password switch where it is.
    extension_keeps: bool,
    stored_manager: Option<String>,
    sharing: Vec<String>,
}

/// The plugin listings: name, title and whether the plugin is on.
const LISTINGS: &[(&str, &str, bool)] = &[
    ("1password", "1Password", true),
    ("bitwarden", "Bitwarden", true),
    ("proton-pass", "Proton Pass", false),
];

/// About eight logins, one with no username, and two never-saved origins.
const LOGINS: &[(&str, &str, &str)] = &[
    (
        "https://accounts.google.com",
        "ria.tester@gmail.com",
        "correct-horse-battery",
    ),
    ("https://github.com", "ria-dev", "gh-s3cret-2026"),
    ("https://news.ycombinator.com", "pg_reader", "hn hn hn"),
    (
        "https://www.amazon.com",
        "shopper@example.com",
        "Prime!Prime!",
    ),
    (
        "https://www.netflix.com",
        "family@example.com",
        "couch-potato-42",
    ),
    ("https://www.reddit.com", "", "no-name-login"),
    ("https://twitter.com", "@ria_browser", "bird-is-the-word"),
    (
        "https://www.wikipedia.org",
        "editor",
        "a-very-long-password-indeed",
    ),
];
const NEVER: &[&str] = &["https://bank.example.com", "https://intranet.example.org"];

/// The login that the placeholder import adds, and the one it skips.
const IMPORTED: &[(&str, &str, &str)] = &[
    (
        "https://www.dropbox.com",
        "files@example.com",
        "box-of-drops",
    ),
    (
        "https://www.figma.com",
        "designer@example.com",
        "frames-and-vectors",
    ),
];
const IMPORT_SKIPPED: usize = 1;
const EXPORT_PATH: &str = "/Users/you/Downloads/Ria Passwords.csv";

thread_local! {
    static SEEDED: Cell<bool> = const { Cell::new(false) };
    static SCENE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static STORE: RefCell<Store> = RefCell::new(Store {
        unlocked: true,
        logins: LOGINS
            .iter()
            .map(|&(origin, username, password)| Login {
                saved: SavedPassword {
                    origin: origin.to_owned(),
                    username: username.to_owned(),
                },
                password: password.to_owned(),
            })
            .collect(),
        never: NEVER.iter().map(|&o| o.to_owned()).collect(),
        save_fails: false,
        password_autofill: true,
        passwords_asked: true,
        enabled: AutofillEnabled {
            addresses: true,
            cards: true,
        },
        extension_keeps: false,
        stored_manager: None,
        sharing: Vec::new(),
    });
}

/// The tokens of `RIA_PASSWORDS_SCENE`, read once.
pub fn scene() -> Vec<String> {
    seed_once();
    SCENE.with(|s| s.borrow().clone())
}

/// Whether `RIA_PASSWORDS_SCENE` has `token`.
pub fn scene_has(token: &str) -> bool {
    scene().iter().any(|t| t == token)
}

/// `systemInfo().inApplicationsFolder`: the scene token `outside-applications` says Ria runs from another folder.
pub fn in_applications_folder() -> Option<bool> {
    Some(!scene_has("outside-applications"))
}

/// Apply `RIA_PASSWORDS_SCENE` once.
fn seed_once() {
    if SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let tokens: Vec<String> = std::env::var("RIA_PASSWORDS_SCENE")
        .unwrap_or_default()
        .split(',')
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    with_store(|s| {
        for token in &tokens {
            match token.as_str() {
                "locked" => s.unlocked = false,
                "save-fails" => s.save_fails = true,
                "manager-plugin" => s.stored_manager = Some("plugin:1password".to_owned()),
                "manager-off" => s.stored_manager = Some("plugin:proton-pass".to_owned()),
                "manager-missing" => s.stored_manager = Some("plugin:keeper".to_owned()),
                "shared" => s.sharing = vec!["Work".to_owned()],
                "extension" => {
                    s.extension_keeps = true;
                    s.password_autofill = false;
                }
                _ => {}
            }
        }
    });
    for token in &tokens {
        match token.as_str() {
            "dark" => update_placeholder_settings(|s| s.appearance = SettingsAppearance::Dark),
            "light" => update_placeholder_settings(|s| s.appearance = SettingsAppearance::Light),
            _ => {}
        }
    }
    SCENE.with(|s| *s.borrow_mut() = tokens);
}

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    STORE.with(|s| f(&mut s.borrow_mut()))
}

fn seeded<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    seed_once();
    with_store(f)
}

/// The in-memory store behind every placeholder trait of this module.
#[derive(Clone, Copy, Debug, Default)]
pub struct Placeholder;

/// The saved logins of the profile.
pub fn placeholder_passwords() -> Placeholder {
    Placeholder
}

/// The autofill switches of the profile.
pub fn placeholder_autofill_prefs() -> Placeholder {
    Placeholder
}

/// The password manager of the profile.
pub fn placeholder_password_manager() -> Placeholder {
    Placeholder
}

impl PasswordsSource for Placeholder {
    fn unlocked(&self) -> bool {
        seeded(|s| s.unlocked)
    }
    fn unlock(&self) {
        seeded(|s| s.unlocked = true);
    }
    fn list(&self) -> Vec<SavedPassword> {
        seeded(|s| s.logins.iter().map(|l| l.saved.clone()).collect())
    }
    fn never_save(&self) -> Vec<String> {
        seeded(|s| s.never.clone())
    }
    fn reveal(&self, origin: &str, username: &str) -> Option<String> {
        seeded(|s| {
            s.logins
                .iter()
                .find(|l| l.saved.origin == origin && l.saved.username == username)
                .map(|l| l.password.clone())
        })
    }
    fn update(
        &self,
        origin: &str,
        username: &str,
        new_username: Option<String>,
        password: Option<String>,
    ) -> bool {
        seeded(|s| {
            if s.save_fails {
                return false;
            }
            let Some(login) = s
                .logins
                .iter_mut()
                .find(|l| l.saved.origin == origin && l.saved.username == username)
            else {
                return false;
            };
            if let Some(name) = new_username {
                login.saved.username = name;
            }
            if let Some(password) = password {
                login.password = password;
            }
            true
        })
    }
    fn delete(&self, origin: &str, username: &str) -> bool {
        seeded(|s| {
            let before = s.logins.len();
            s.logins
                .retain(|l| !(l.saved.origin == origin && l.saved.username == username));
            s.logins.len() < before
        })
    }
    fn remove_never_save(&self, origin: &str) {
        seeded(|s| s.never.retain(|o| o != origin));
    }
    fn import_csv(&self) -> Result<ImportResult, String> {
        // shortcut: no file panel; the import adds fixed logins, until state/site/savedPasswords lands.
        seeded(|s| {
            let mut saved = 0;
            for &(origin, username, password) in IMPORTED {
                if !s
                    .logins
                    .iter()
                    .any(|l| l.saved.origin == origin && l.saved.username == username)
                {
                    s.logins.push(Login {
                        saved: SavedPassword {
                            origin: origin.to_owned(),
                            username: username.to_owned(),
                        },
                        password: password.to_owned(),
                    });
                    saved += 1;
                }
            }
            Ok(ImportResult::Imported {
                saved,
                skipped: IMPORT_SKIPPED,
            })
        })
    }
    fn export_csv(&self) -> ExportStatus {
        // shortcut: no file is written, until state/site/passwords lands.
        ExportStatus::Succeeded {
            path: Some(EXPORT_PATH.to_owned()),
        }
    }
}

impl AutofillPrefs for Placeholder {
    fn password_autofill(&self) -> Option<bool> {
        seeded(|s| Some(s.password_autofill))
    }
    fn enabled(&self) -> Option<AutofillEnabled> {
        seeded(|s| Some(s.enabled))
    }
    fn asked(&self, kind: AutofillKind) -> Option<bool> {
        seeded(|s| {
            Some(match kind {
                AutofillKind::Passwords => s.passwords_asked,
                AutofillKind::Addresses => s.enabled.addresses,
                AutofillKind::Cards => s.enabled.cards,
            })
        })
    }
    fn set_password_autofill(&self, on: bool) {
        seeded(|s| {
            s.passwords_asked = on;
            if !s.extension_keeps {
                s.password_autofill = on;
            }
        });
    }
    fn set_autofill(&self, kind: AutofillKind, on: bool) {
        match kind {
            AutofillKind::Passwords => self.set_password_autofill(on),
            AutofillKind::Addresses => seeded(|s| s.enabled.addresses = on),
            AutofillKind::Cards => seeded(|s| s.enabled.cards = on),
        }
    }
}

impl PasswordManagerSource for Placeholder {
    fn manager_plugins(&self) -> Vec<ManagerPlugin> {
        LISTINGS
            .iter()
            .filter(|(_, _, on)| *on)
            .map(|&(name, title, _)| ManagerPlugin { name, title })
            .collect()
    }
    fn stored(&self) -> Option<String> {
        seeded(|s| s.stored_manager.clone())
    }
    fn effective(&self) -> String {
        match self.stored() {
            None => "ardia".to_owned(),
            Some(choice) => match choice_plugin(&choice) {
                Some(name) if !self.manager_plugins().iter().any(|p| p.name == name) => {
                    "ardia".to_owned()
                }
                _ => choice,
            },
        }
    }
    fn stored_plugin(&self) -> Option<StoredPlugin> {
        let stored = self.stored()?;
        let name = choice_plugin(&stored)?;
        let listing = LISTINGS.iter().find(|(n, _, _)| *n == name);
        Some(StoredPlugin {
            title: listing.map_or(name, |l| l.1).to_owned(),
            installed: listing.is_some(),
        })
    }
    fn sharing(&self) -> Vec<String> {
        seeded(|s| s.sharing.clone())
    }
    fn choose(&self, choice: &str) {
        seeded(|s| s.stored_manager = Some(choice.to_owned()));
    }
}
