// Ria original, no Ardia source.

//! What the Plugins pane reads from stores that Ria does not have yet. Each item names the Ardia source that
//! replaces it.
//!
//! - [`PluginSource`] and [`placeholder_plugins`]: state/plugins/store, state/plugins/hooks, state/plugins/actions,
//!   state/plugins/programs and the attempts of `useInstall` (OfficialPlugins.tsx:42-67). The writes change an
//!   in-memory store, so toggles, fields and buttons respond.
//! - [`plugins_available`]: `PLATFORM_FEATURES.plugins` of lib/platformFeatures.
//! - [`profiles_using`]: `useProfilesUsing` of state/site/passwordManager.
//!
//! A consent request goes to the consent sheet's placeholder (`crate::plugins::consent`); when the sheet closes, the
//! store applies the answer: an approval installs the official plugin or turns the plugin on, a cancel drops the
//! attempt.
//!
//! `RIA_PLUGINS_STATE` seeds the store once, for a proof render: a comma list of `unavailable` (plugins are off on
//! this OS), `empty` (no plugin of yours), `how` (the how-to text shows), `number-error` (the number row holds a bad
//! value) and `unsaved` (plugins.json could not be saved).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ria_state::kernel::Number;
use ria_state::plugins::{
    MainSpec, OfficialPlugin, OfficialPluginState, PageSpec, PasswordManagerSpec, PluginListing,
    PluginManifest, ProcessSpec, ProcessState, ProgramSpec, ProgramsState, RowSpec,
    RowSpecChoiceChoicesItem, SettingsSpec,
};
use ria_state::shared::platform_features::PLATFORM_FEATURES;

use crate::plugins::consent::fixture::ConsentLine;
use crate::plugins::consent::with_consent;

/// `UNSAVED` (state/plugins/store.ts:123).
pub const UNSAVED: &str = "plugins.json couldn't be saved. Try again.";

/// A value of a manifest row (`RowValue` of lib/pluginManifest).
#[derive(Clone, Debug, PartialEq)]
pub enum RowValue {
    Bool(bool),
    Text(String),
    Number(f64),
}

/// `OfficialAttempt` (state/plugins/officialView.ts:7): the install that `useInstall` runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfficialAttempt {
    Asking,
    Installing,
    Failed(String),
}

/// Every read and write of the pane.
pub trait PluginSource {
    /// `usePluginOrder`: the names of the installed plugins.
    fn order(&self) -> Vec<String>;
    /// `useOfficialPlugins`: the official catalogue with its states.
    fn official(&self) -> Vec<OfficialPlugin>;
    /// The attempt of `useInstall` for an official plugin.
    fn attempt(&self, name: &str) -> Option<OfficialAttempt>;
    /// `usePluginListing`.
    fn listing(&self, name: &str) -> Option<PluginListing>;
    /// `usePluginRecord(name).enabled`.
    fn enabled(&self, name: &str) -> bool;
    /// `usePluginActive`.
    fn active(&self, name: &str) -> bool;
    /// `usePluginNeedsReview`.
    fn needs_review(&self, name: &str) -> bool;
    /// `usePluginProcess`.
    fn process(&self, name: &str) -> Option<ProcessState>;
    /// `usePluginPrograms`.
    fn programs(&self, name: &str) -> Option<ProgramsState>;
    /// `usePluginUnsaved`.
    fn unsaved(&self, name: &str) -> bool;
    /// `usePluginValues`.
    fn values(&self, name: &str) -> HashMap<String, RowValue>;
    /// `consentLines` (state/plugins/consent.ts) of the plugin's manifest.
    fn consent_lines(&self, name: &str) -> Vec<ConsentLine>;
    /// `setPluginValue`.
    fn set_value(&self, name: &str, key: &str, value: RowValue);
    /// `setPluginSecretRow`: `None` clears the secret.
    fn set_secret(&self, name: &str, key: &str, value: Option<&str>) -> Result<(), String>;
    /// `pluginSecretRowIsSet`.
    fn secret_is_set(&self, name: &str, key: &str) -> bool;
    /// `turnOnApprovedPlugin`: true when an approval was saved, so the plugin is on now.
    fn enable(&self, name: &str) -> bool;
    /// `requestPluginConsent`: the plugin asks for approval; the caller opens the sheet.
    fn request_consent(&self, name: &str);
    /// `disablePlugin`.
    fn disable(&self, name: &str);
    /// `restartPlugin`.
    fn restart(&self, name: &str);
    /// `showPluginLog`: the plugins owner shows the log.
    fn show_log(&self, name: &str);
    /// `relinkPrograms`.
    fn relink(&self, name: &str);
    /// `removePluginAfterConfirm`: true when the plugin went.
    fn remove(&self, name: &str) -> bool;
    /// `installOfficialPlugin`: the install asks for approval; the caller opens the sheet.
    fn install_official(&self, name: &str);
    /// `showPluginsFolder`.
    fn show_folder(&self);
    /// `pluginsFolderPath`.
    fn folder_path(&self) -> String;
}

/// What a consent request asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Install,
    TurnOn,
}

#[derive(Default)]
struct Store {
    official: Vec<OfficialPlugin>,
    installing: BTreeSet<String>,
    failed: BTreeMap<String, String>,
    listings: Vec<PluginListing>,
    enabled: BTreeSet<String>,
    approved: BTreeSet<String>,
    review: BTreeSet<String>,
    process: BTreeMap<String, ProcessState>,
    programs: BTreeMap<String, ProgramsState>,
    unsaved: Option<String>,
    values: BTreeMap<(String, String), RowValue>,
    secrets: BTreeSet<(String, String)>,
    asked: Option<(String, Ask)>,
    tokens: BTreeSet<String>,
    /// The lines of the plugin log and the folder opens, for a test to read.
    notes: Vec<String>,
    /// The plugins folder of [`set_listings`]; `None` while the listings are the seed's.
    folder: Option<String>,
}

thread_local! {
    static SEEDED: Cell<bool> = const { Cell::new(false) };
    static STORE: RefCell<Store> = RefCell::new(Store::default());
    static SAVE: RefCell<Option<(PluginRecords, Save)>> = const { RefCell::new(None) };
}

type Save = Box<dyn Fn(&PluginRecords)>;

/// Run `f` on the seeded store, after the answer of a closed consent sheet lands. A change goes to the `save` of
/// [`persist`].
fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    if !SEEDED.with(|s| s.replace(true)) {
        let tokens = std::env::var("RIA_PLUGINS_STATE").unwrap_or_default();
        STORE.with(|s| *s.borrow_mut() = seed(&tokens));
    }
    STORE.with(|s| {
        let mut store = s.borrow_mut();
        settle(&mut store);
        let result = f(&mut store);
        SAVE.with_borrow_mut(|save| {
            if let Some((last, write)) = save {
                let now = store.records();
                if now != *last {
                    write(&now);
                    *last = now;
                }
            }
        });
        result
    })
}

/// What `plugins.json` keeps of the store: the `PluginRecord` of each plugin (state/plugins/store.ts:41-50), the
/// installed official plugins and the plugins still listed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginRecords {
    pub listed: BTreeSet<String>,
    pub installed: BTreeSet<String>,
    pub enabled: BTreeSet<String>,
    pub approved: BTreeSet<String>,
    pub review: BTreeSet<String>,
    pub values: BTreeMap<(String, String), RowValue>,
    pub secrets: BTreeSet<(String, String)>,
}

impl Store {
    fn records(&self) -> PluginRecords {
        PluginRecords {
            listed: self.listings.iter().map(|l| l.name.clone()).collect(),
            installed: self
                .official
                .iter()
                .filter(|p| p.state == OfficialPluginState::Installed)
                .map(|p| p.name.clone())
                .collect(),
            enabled: self.enabled.clone(),
            approved: self.approved.clone(),
            review: self.review.clone(),
            values: self.values.clone(),
            secrets: self.secrets.clone(),
        }
    }

    fn restore(&mut self, records: PluginRecords) {
        // The folder scan decides which plugins exist; the records only say what the user set for them.
        if self.folder.is_none() {
            self.listings.retain(|l| records.listed.contains(&l.name));
        }
        for plugin in &mut self.official {
            let name = plugin.name.clone();
            if records.installed.contains(&name) {
                plugin.state = OfficialPluginState::Installed;
                self.programs
                    .entry(name.clone())
                    .or_insert_with(|| linked(&name));
            } else if plugin.state == OfficialPluginState::Installed {
                plugin.state = OfficialPluginState::Available;
            }
        }
        let kept =
            |name: &String| records.listed.contains(name) || records.installed.contains(name);
        self.programs.retain(|name, _| kept(name));
        self.process.retain(|name, _| kept(name));
        self.enabled = records.enabled;
        self.approved = records.approved;
        self.review = records.review;
        self.values = records.values;
        self.secrets = records.secrets;
    }
}

/// Load what `plugins.json` kept, then call `save` with the records after each change (`ria-app` providers, issue
/// #470).
pub fn persist(saved: Option<PluginRecords>, save: impl Fn(&PluginRecords) + 'static) {
    let records = with_store(|s| {
        if let Some(saved) = saved {
            s.restore(saved);
        }
        s.records()
    });
    SAVE.set(Some((records, Box::new(save))));
}

/// Apply the answer of the consent sheet once it closes: its fixture keeps the approved hash.
fn settle(store: &mut Store) {
    let Some((name, ask)) = store.asked.clone() else {
        return;
    };
    let (open, approved) =
        with_consent(|c| (c.fixture.consent.is_some(), c.fixture.approved.is_some()));
    if open {
        return;
    }
    store.asked = None;
    if !approved {
        return;
    }
    match ask {
        Ask::Install => {
            if let Some(plugin) = store.official.iter_mut().find(|p| p.name == name) {
                plugin.state = OfficialPluginState::Installed;
            }
            store.programs.insert(name.clone(), linked(&name));
        }
        Ask::TurnOn => {
            store.approved.insert(name.clone());
            store.review.remove(&name);
            store.enabled.insert(name);
        }
    }
}

/// Mark a request and open a fresh one on the consent fixture, so its answer is this request's.
fn ask(store: &mut Store, name: &str, kind: Ask) {
    store.asked = Some((name.to_owned(), kind));
    with_consent(|c| c.fixture.approved = None);
}

fn linked(name: &str) -> ProgramsState {
    ProgramsState::Linked {
        hash: format!("{name}-1"),
        linked: vec![if name == "cli" { "ardia" } else { name }.to_owned()],
        refused: HashMap::new(),
        bin_dir: "~/.local/bin".to_owned(),
        adoption: None,
    }
}

/// `scanPluginFolders` (state/plugins/lifecycle.ts:160): the listings of the plugins folder replace the seed plugins
/// of the user and their seed records; the official listings stay. Call it before [`persist`].
pub fn set_listings(listings: Vec<PluginListing>, folder: String) {
    with_store(|s| {
        s.listings.retain(|l| l.official == Some(true));
        let kept: BTreeSet<String> = s.listings.iter().map(|l| l.name.clone()).collect();
        for seed in ["notes", "reader", "clipper", "vault"] {
            s.enabled.remove(seed);
            s.approved.remove(seed);
            s.review.remove(seed);
        }
        s.programs.retain(|name, _| kept.contains(name));
        s.process.retain(|name, _| kept.contains(name));
        s.listings.extend(listings);
        s.folder = Some(folder);
    });
}

/// `RIA_PLUGINS_STATE` tokens that the pane reads.
pub fn seeded(token: &str) -> bool {
    with_store(|s| s.tokens.contains(token))
}

/// The draft that `number-error` puts in the number row of `name`.
pub fn seeded_draft(name: &str, key: &str) -> Option<String> {
    (name == "notes" && key == "limit" && seeded("number-error")).then(|| "250".to_owned())
}

/// The notes of the actions that only the plugins owner shows (the log and the folder), oldest first.
pub fn take_notes() -> Vec<String> {
    with_store(|s| std::mem::take(&mut s.notes))
}

fn official(
    name: &str,
    title: &str,
    blurb: &str,
    icon: &str,
    state: OfficialPluginState,
) -> OfficialPlugin {
    OfficialPlugin {
        name: name.to_owned(),
        title: title.to_owned(),
        blurb: blurb.to_owned(),
        icon: icon.to_owned(),
        state,
        ..OfficialPlugin::default()
    }
}

fn manifest(name: &str, title: &str, description: &str, icon: Option<&str>) -> PluginManifest {
    PluginManifest {
        name: name.to_owned(),
        title: title.to_owned(),
        description: description.to_owned(),
        icon: icon.map(str::to_owned),
        ..PluginManifest::default()
    }
}

fn listing(name: &str, manifest: Option<PluginManifest>, official: bool) -> PluginListing {
    PluginListing {
        name: name.to_owned(),
        manifest,
        hash: Some(format!("{name}-1")),
        folder_id: name.to_owned(),
        official: official.then_some(true),
        ..PluginListing::default()
    }
}

/// The Notes plugin: one row of each manifest type, a program on demand and a command on PATH.
fn notes_manifest() -> PluginManifest {
    let mut m = manifest(
        "notes",
        "Notes",
        "Take a note in the side panel",
        Some("doc.text"),
    );
    m.version = Some("1.2.0".to_owned());
    m.main = Some(MainSpec {
        entry: "main.js".to_owned(),
        memory_mb: Number(64.0),
    });
    m.page = Some(PageSpec {
        title: "Notes".to_owned(),
        icon: "doc.text".to_owned(),
        ..PageSpec::default()
    });
    m.programs = vec![ProgramSpec {
        name: "notes".to_owned(),
        path: "bin/notes".to_owned(),
        ..ProgramSpec::default()
    }];
    m.settings = SettingsSpec {
        rows: vec![
            RowSpec::Toggle {
                key: "sync".to_owned(),
                title: "Sync notes".to_owned(),
                description: Some("Keep notes the same on each Mac.".to_owned()),
                default: true,
            },
            RowSpec::Choice {
                key: "sort".to_owned(),
                title: "Sort by".to_owned(),
                description: None,
                default: "edited".to_owned(),
                choices: vec![
                    RowSpecChoiceChoicesItem {
                        value: "edited".to_owned(),
                        title: "Last edited".to_owned(),
                    },
                    RowSpecChoiceChoicesItem {
                        value: "title".to_owned(),
                        title: "Title".to_owned(),
                    },
                ],
            },
            RowSpec::Text {
                key: "folder".to_owned(),
                title: "Folder".to_owned(),
                description: Some("Where new notes go.".to_owned()),
                default: "Inbox".to_owned(),
            },
            RowSpec::Number {
                key: "limit".to_owned(),
                title: "Notes in the panel".to_owned(),
                description: None,
                default: Number(20.0),
                min: Some(Number(5.0)),
                max: Some(Number(100.0)),
                step: Some(Number(5.0)),
            },
            RowSpec::Secret {
                key: "token".to_owned(),
                title: "Sync token".to_owned(),
                description: Some("From your notes account.".to_owned()),
                default: String::new(),
                placeholder: Some("Paste the token".to_owned()),
            },
        ],
        ..SettingsSpec::default()
    };
    m
}

fn seed(tokens: &str) -> Store {
    let tokens: BTreeSet<String> = tokens
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    let mut cli = official(
        "cli",
        "Command Line",
        "Drive Ardia from your terminal or an agent.",
        "terminal.fill",
        OfficialPluginState::Installed,
    );
    cli.version = Some("1.4.0".to_owned());
    cli.example = Some("ardia tabs list".to_owned());
    let mut store = Store {
        official: vec![
            cli,
            official(
                "translate",
                "Translate",
                "Translate a page into your language, on this Mac.",
                "globe",
                OfficialPluginState::Available,
            ),
            official(
                "reader-view",
                "Reader View",
                "Read a page without its clutter.",
                "doc.plaintext",
                OfficialPluginState::Available,
            ),
            official(
                "mail",
                "Mail",
                "Write and send email from the side panel.",
                "link",
                OfficialPluginState::Available,
            ),
            official(
                "ai",
                "AI",
                "Chat that can use your tabs, on your Claude plan.",
                "sparkles",
                OfficialPluginState::ComingSoon,
            ),
        ],
        installing: BTreeSet::from(["reader-view".to_owned()]),
        failed: BTreeMap::from([(
            "mail".to_owned(),
            "The download stopped before it finished. Check your connection and try again."
                .to_owned(),
        )]),
        ..Store::default()
    };
    store.programs.insert("cli".to_owned(), linked("cli"));
    store.listings.push(listing(
        "cli",
        Some(manifest(
            "cli",
            "Command Line",
            "Drive Ardia from your terminal or an agent.",
            Some("terminal.fill"),
        )),
        true,
    ));
    if !tokens.contains("empty") {
        seed_yours(&mut store);
    }
    if tokens.contains("unsaved") {
        store.unsaved = Some("reader".to_owned());
    }
    store.tokens = tokens;
    store
}

/// The plugins of the user: one per state the list shows.
fn seed_yours(store: &mut Store) {
    let mut reader = manifest("reader", "Reader", "Read a page without its clutter", None);
    reader.version = Some("0.4.1".to_owned());
    reader.page = Some(PageSpec {
        title: "Reader".to_owned(),
        icon: "doc.plaintext".to_owned(),
        ..PageSpec::default()
    });
    let mut clipper = manifest(
        "clipper",
        "Clipper",
        "Save a part of a page as a note",
        Some("link"),
    );
    clipper.version = Some("2.0.0".to_owned());
    let mut vault = manifest(
        "vault",
        "Vault",
        "Fills your logins and verification codes from your Vault account.",
        Some("key.fill"),
    );
    vault.process = Some(ProcessSpec {
        run: vec!["vault-agent".to_owned(), "--serve".to_owned()],
        memory_mb: Number(128.0),
    });
    vault.password_manager = Some(PasswordManagerSpec::default());
    let mut broken = listing("broken-tool", None, false);
    broken.problems = vec![
        "plugin.json: \"name\" is missing".to_owned(),
        "plugin.json: \"main\" names a file that isn't there".to_owned(),
    ];
    store.listings.extend([
        listing("notes", Some(notes_manifest()), false),
        listing("reader", Some(reader), false),
        listing("clipper", Some(clipper), false),
        listing("vault", Some(vault), false),
        broken,
    ]);
    store
        .enabled
        .extend(["notes", "clipper", "vault"].map(str::to_owned));
    store
        .approved
        .extend(["notes", "reader", "vault"].map(str::to_owned));
    store.review.insert("clipper".to_owned());
    store.programs.insert("notes".to_owned(), linked("notes"));
    store.process.insert(
        "vault".to_owned(),
        ProcessState::Waiting {
            until: Number(0.0),
            failures: Number(2.0),
        },
    );
}

fn line(icon: &'static str, text: &str) -> ConsentLine {
    ConsentLine {
        icon,
        text: text.to_owned(),
    }
}

/// The in-memory plugin store.
pub struct PlaceholderPlugins;

impl PluginSource for PlaceholderPlugins {
    fn order(&self) -> Vec<String> {
        with_store(|s| s.listings.iter().map(|l| l.name.clone()).collect())
    }
    fn official(&self) -> Vec<OfficialPlugin> {
        with_store(|s| s.official.clone())
    }
    fn attempt(&self, name: &str) -> Option<OfficialAttempt> {
        with_store(|s| {
            if s.asked
                .as_ref()
                .is_some_and(|(n, a)| n == name && *a == Ask::Install)
            {
                return Some(OfficialAttempt::Asking);
            }
            if s.installing.contains(name) {
                return Some(OfficialAttempt::Installing);
            }
            if let Some(reason) = s.failed.get(name) {
                return Some(OfficialAttempt::Failed(reason.clone()));
            }
            (s.unsaved.as_deref() == Some(name))
                .then(|| OfficialAttempt::Failed(UNSAVED.to_owned()))
        })
    }
    fn listing(&self, name: &str) -> Option<PluginListing> {
        with_store(|s| s.listings.iter().find(|l| l.name == name).cloned())
    }
    fn enabled(&self, name: &str) -> bool {
        with_store(|s| s.enabled.contains(name))
    }
    fn active(&self, name: &str) -> bool {
        with_store(|s| {
            let installed_official = s
                .official
                .iter()
                .any(|p| p.name == name && p.state == OfficialPluginState::Installed);
            installed_official || (s.enabled.contains(name) && !s.review.contains(name))
        })
    }
    fn needs_review(&self, name: &str) -> bool {
        with_store(|s| s.review.contains(name))
    }
    fn process(&self, name: &str) -> Option<ProcessState> {
        with_store(|s| s.process.get(name).cloned())
    }
    fn programs(&self, name: &str) -> Option<ProgramsState> {
        with_store(|s| s.programs.get(name).cloned())
    }
    fn unsaved(&self, name: &str) -> bool {
        with_store(|s| s.unsaved.as_deref() == Some(name))
    }
    fn values(&self, name: &str) -> HashMap<String, RowValue> {
        with_store(|s| {
            s.values
                .iter()
                .filter(|((n, _), _)| n == name)
                .map(|((_, k), v)| (k.clone(), v.clone()))
                .collect()
        })
    }
    fn consent_lines(&self, name: &str) -> Vec<ConsentLine> {
        let Some(m) = self.listing(name).and_then(|l| l.manifest) else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        if let Some(process) = &m.process {
            lines.push(line(
                "gearshape",
                &format!(
                    "Runs a program in the background: {}",
                    process.run.join(" ")
                ),
            ));
        }
        if m.main.is_some() {
            lines.push(line("doc.text", "Runs its code in Ardia when you use it"));
        }
        if !m.programs.is_empty() {
            let names: Vec<&str> = m.programs.iter().map(|p| p.name.as_str()).collect();
            lines.push(line(
                "command",
                &format!("Puts commands on your PATH: {}", names.join(", ")),
            ));
        }
        if !m.settings.rows.is_empty() {
            lines.push(line(
                "slider.horizontal.3",
                &format!("Adds {} settings to its page here", m.settings.rows.len()),
            ));
        }
        if m.password_manager.is_some() {
            lines.push(line(
                "key.fill",
                "Becomes a password manager you can pick for each profile",
            ));
        }
        if lines.is_empty() {
            lines.push(line("lock", "Gets nothing beyond its own page"));
        }
        lines
    }
    fn set_value(&self, name: &str, key: &str, value: RowValue) {
        with_store(|s| s.values.insert((name.to_owned(), key.to_owned()), value));
    }
    fn set_secret(&self, name: &str, key: &str, value: Option<&str>) -> Result<(), String> {
        with_store(|s| {
            let id = (name.to_owned(), key.to_owned());
            match value {
                Some(v) if !v.is_empty() => s.secrets.insert(id),
                _ => s.secrets.remove(&id),
            };
        });
        Ok(())
    }
    fn secret_is_set(&self, name: &str, key: &str) -> bool {
        with_store(|s| s.secrets.contains(&(name.to_owned(), key.to_owned())))
    }
    fn enable(&self, name: &str) -> bool {
        with_store(|s| {
            let approved = s.approved.contains(name) && !s.review.contains(name);
            if approved {
                s.enabled.insert(name.to_owned());
            }
            approved
        })
    }
    fn request_consent(&self, name: &str) {
        with_store(|s| ask(s, name, Ask::TurnOn));
    }
    fn disable(&self, name: &str) {
        with_store(|s| {
            s.enabled.remove(name);
            s.process.remove(name);
        });
    }
    fn restart(&self, name: &str) {
        with_store(|s| {
            s.process.insert(
                name.to_owned(),
                ProcessState::Starting {
                    run: Number(1.0),
                    since: Number(0.0),
                },
            )
        });
    }
    fn show_log(&self, name: &str) {
        with_store(|s| s.notes.push(format!("log {name}")));
    }
    fn relink(&self, name: &str) {
        with_store(|s| s.programs.insert(name.to_owned(), linked(name)));
    }
    fn remove(&self, name: &str) -> bool {
        with_store(|s| {
            let before = s.listings.len();
            s.listings.retain(|l| l.name != name);
            if let Some(plugin) = s.official.iter_mut().find(|p| p.name == name) {
                plugin.state = OfficialPluginState::Available;
            }
            s.enabled.remove(name);
            s.programs.remove(name);
            s.process.remove(name);
            s.listings.len() < before
        })
    }
    fn install_official(&self, name: &str) {
        with_store(|s| {
            s.failed.remove(name);
            ask(s, name, Ask::Install);
        });
    }
    fn show_folder(&self) {
        let path = self.folder_path();
        with_store(|s| s.notes.push(format!("show {path}")));
    }
    fn folder_path(&self) -> String {
        if !PLATFORM_FEATURES.plugins {
            return String::new();
        }
        with_store(|s| s.folder.clone())
            .unwrap_or_else(|| "~/Library/Application Support/Ardia/Plugins".to_owned())
    }
}

/// The plugin store of the pane.
pub fn placeholder_plugins() -> PlaceholderPlugins {
    PlaceholderPlugins
}

/// `PLATFORM_FEATURES.plugins`, off with the `unavailable` seed.
pub fn plugins_available() -> bool {
    PLATFORM_FEATURES.plugins && !seeded("unavailable")
}

/// `useProfilesUsing(name)`: the names of the profiles whose password manager is `name`.
pub fn profiles_using(name: &str) -> Vec<String> {
    if name == "vault" && !seeded("empty") {
        vec!["Personal".to_owned()]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_on_asks_until_the_consent_sheet_approves() {
        let plugins = placeholder_plugins();
        assert!(plugins.active("notes"));
        plugins.disable("notes");
        assert!(!plugins.active("notes"));
        assert!(
            plugins.enable("notes"),
            "an approved plugin turns on at once"
        );
        assert!(!plugins.enable("clipper"), "a changed plugin asks first");
        plugins.request_consent("clipper");
        // Settings asks the fixture for a request, as `set_on` does, and the sheet approves it.
        with_consent(|c| {
            let owner = crate::plugins::consent::fixture::ConsentOwner::Settings;
            assert!(c.fixture.request(owner));
            let id = c.fixture.consent.as_ref().map(|r| r.id).unwrap();
            assert!(c.fixture.confirm_as(owner, id));
        });
        assert!(plugins.active("clipper"));
    }

    #[test]
    fn saved_records_come_back_in_a_new_store() {
        let saved = std::rc::Rc::new(RefCell::new(None));
        let sink = saved.clone();
        persist(None, move |r: &PluginRecords| {
            *sink.borrow_mut() = Some(r.clone())
        });
        let plugins = placeholder_plugins();
        plugins.disable("notes");
        plugins.set_value("notes", "folder", RowValue::Text("Work".into()));
        assert!(plugins.remove("reader"));
        assert!(plugins.remove("cli"));
        let records = saved.borrow().clone().expect("a change saves");
        // A relaunch: a new seeded store loads the records.
        let mut store = seed("");
        store.restore(records.clone());
        assert_eq!(store.records(), records);
        assert!(!store.enabled.contains("notes"));
        assert!(
            !store
                .listings
                .iter()
                .any(|l| l.name == "reader" || l.name == "cli")
        );
        assert!(!store.programs.contains_key("cli"));
        assert!(
            store
                .official
                .iter()
                .any(|p| p.name == "cli" && p.state == OfficialPluginState::Available)
        );
    }
}
