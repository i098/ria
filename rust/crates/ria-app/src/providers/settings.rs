// Ria original, no Ardia source.

//! The Settings and Profiles families (issue #468). Ardia keeps the settings and the profiles in the `settings`,
//! `profiles` and `profileOrder` fields of `session.json` (state/session/persist.ts:65-68); this store reads them when
//! a window opens and writes each change back, keeping the other fields of the file. The Settings panes and the
//! Profiles pane read the `set_source` of their `ria-ui` sources; the `Providers` rows read the same copies.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use ria_host_mac::core::bindings::Engine;
use ria_host_mac::launch::app_data::AppData;
use ria_host_mac::launch::saved_session::VERSION;
use ria_ui::provider::{self, Providers, Row};
use ria_ui::settings::form::placeholder as settings_source;
use ria_ui::settings::general::placeholder::set_engine_version;
use ria_ui::settings::profiles::placeholder::{self as profiles_source, Profile, ProfilesSource};
use ria_ui::ui::theme::tokens::{PROFILE_COLORS, ProfileColor, profile_color_spec};
use serde_json::{Map, Value, json};

/// Load the settings and profiles of the window's data folder into the screens, and save each change there.
pub fn register(data: &AppData, providers: &mut Providers) {
    if let Some(engine) = Engine::shared() {
        set_engine_version(engine.chromium_version().to_string());
    }
    // The engine profile folder is `<data folder>/Chromium/<profile>` (startup.rs `--user-data-dir`).
    let Some(root) = Path::new(data.profile_dir())
        .parent()
        .filter(|chromium| chromium.ends_with("Chromium"))
        .and_then(Path::parent)
    else {
        eprintln!(
            "[ria] settings store: no data folder for {}",
            data.profile_dir()
        );
        return;
    };
    let file = Rc::new(root.join("session.json"));
    let saved = match read(&file) {
        Ok(saved) => saved,
        Err(error) => {
            eprintln!("[ria] settings store: {error}");
            return;
        }
    };
    let profiles = saved_profiles(&saved);
    let defaults = default_like(&settings_source::placeholder_settings());
    let mut fields = serde_json::to_value(&defaults).unwrap_or_default();
    if let Value::Object(fields) = &mut fields {
        if let Some(Value::Object(stored)) = saved.get("settings") {
            fields.extend(stored.clone());
        }
        // `hydrate` (state/browser/store.ts): a default profile that is gone falls back to the first profile.
        if !profiles
            .iter()
            .any(|p| fields.get("defaultProfileId") == Some(&json!(p.id)))
        {
            fields.insert("defaultProfileId".into(), json!(profiles[0].id));
        }
    }
    let settings = serde_json::from_value(fields).unwrap_or(defaults);
    let target = file.clone();
    settings_source::set_source(settings, move |settings| {
        let settings = serde_json::to_value(settings).unwrap_or_default();
        write(&target, |fields| {
            fields.insert("settings".into(), settings);
        });
    });
    profiles_source::set_source(profiles, move |profiles| {
        write(&file, |fields| save_profiles(fields, profiles))
    });
    providers.set_settings(Rc::new(Store));
    providers.set_profiles(Rc::new(Store));
}

/// `T::default()` for the type of `like`, a type that `ria-app` does not name.
fn default_like<T: Default>(_like: &T) -> T {
    T::default()
}

/// The fields of the file; an empty map when there is no file yet. An unreadable file is an error, so no write
/// replaces it.
fn read(file: &Path) -> io::Result<Map<String, Value>> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::from),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(error),
    }
}

/// Change the fields of the file and replace it whole, so a crash leaves the old file or the new one.
// shortcut: plain paths, not the identity checks of LaunchConfig::replace_data_file (pub(super) in ria-host-mac); use it when ria-host-mac exposes it.
fn write(file: &Path, change: impl FnOnce(&mut Map<String, Value>)) {
    let result = read(file).and_then(|mut fields| {
        fields.entry("version").or_insert(json!(VERSION));
        change(&mut fields);
        let temporary = PathBuf::from(format!("{}.ria-settings.tmp", file.display()));
        let mut out = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        out.write_all(&serde_json::to_vec(&fields)?)?;
        out.sync_all()?;
        fs::rename(&temporary, file)
    });
    if let Err(error) = result {
        eprintln!("[ria] could not save settings: {error}");
    }
}

/// The saved profiles in `profileOrder`, or Ardia's `DEFAULT_PROFILE` (state/profiles/profiles.ts:25) when none.
fn saved_profiles(saved: &Map<String, Value>) -> Vec<Profile> {
    let record = saved.get("profiles").and_then(Value::as_object);
    let mut ids: Vec<&str> = saved
        .get("profileOrder")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|id| record.is_some_and(|record| record.contains_key(*id)))
        .collect();
    for id in record.into_iter().flat_map(|record| record.keys()) {
        if !ids.contains(&id.as_str()) {
            ids.push(id);
        }
    }
    let profiles: Vec<Profile> = ids
        .into_iter()
        .filter_map(|id| record?.get(id))
        .filter_map(profile_of)
        .collect();
    if profiles.is_empty() {
        return vec![Profile {
            id: "default".into(),
            name: "Personal".into(),
            icon: None,
            color: ProfileColor::Plum,
            data_id: None,
            share_top_apps: false,
            sync_tabs: false,
        }];
    }
    profiles
}

fn profile_of(saved: &Value) -> Option<Profile> {
    let text = |key: &str| saved.get(key).and_then(Value::as_str).map(str::to_owned);
    let flag = |key: &str| saved.get(key).and_then(Value::as_bool).unwrap_or(false);
    Some(Profile {
        id: text("id")?,
        name: text("name").unwrap_or_default(),
        icon: text("icon"),
        color: text("color")
            .and_then(|name| {
                PROFILE_COLORS
                    .into_iter()
                    .find(|color| profile_color_spec(*color).name.eq_ignore_ascii_case(&name))
            })
            .unwrap_or(ProfileColor::Plum),
        data_id: text("dataId"),
        share_top_apps: flag("shareTopApps"),
        sync_tabs: flag("syncTabs"),
    })
}

/// Put the profiles in the `profiles` record and `profileOrder`, keeping the fields that the pane does not edit
/// (`createdAt`, `theme`, ...). A profile that is gone leaves the record.
fn save_profiles(fields: &mut Map<String, Value>, profiles: &[Profile]) {
    let mut old = match fields.remove("profiles") {
        Some(Value::Object(record)) => record,
        _ => Map::new(),
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64);
    let mut record = Map::new();
    for profile in profiles {
        let mut saved = match old.remove(&profile.id) {
            Some(Value::Object(saved)) => saved,
            _ => Map::from_iter([
                ("createdAt".to_owned(), json!(now)),
                ("presetThemes".to_owned(), json!({})),
                ("seenTheme".to_owned(), Value::Null),
            ]),
        };
        let color = profile_color_spec(profile.color).name.to_lowercase();
        saved.insert("id".into(), json!(profile.id));
        saved.insert("name".into(), json!(profile.name));
        saved.insert("color".into(), json!(color));
        saved.insert("icon".into(), json!(profile.icon));
        let optional = [
            ("dataId", profile.data_id.as_ref().map(|id| json!(id))),
            (
                "shareTopApps",
                profile.share_top_apps.then_some(json!(true)),
            ),
            ("syncTabs", profile.sync_tabs.then_some(json!(true))),
        ];
        for (key, value) in optional {
            match value {
                Some(value) => saved.insert(key.into(), value),
                None => saved.remove(key),
            };
        }
        record.insert(profile.id.clone(), Value::Object(saved));
    }
    fields.insert("profiles".into(), Value::Object(record));
    let order: Vec<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
    fields.insert("profileOrder".into(), json!(order));
}

/// The `Providers` rows of both families, read from the copies that `set_source` loaded.
struct Store;

impl provider::Settings for Store {
    fn settings(&self) -> Vec<provider::Setting> {
        let Ok(Value::Object(fields)) =
            serde_json::to_value(settings_source::placeholder_settings())
        else {
            return Vec::new();
        };
        fields
            .into_iter()
            .map(|(key, value)| provider::Setting {
                row: Row {
                    title: key.clone(),
                    detail: value
                        .as_str()
                        .map_or_else(|| value.to_string(), str::to_owned),
                    id: key,
                },
                section: String::new(),
            })
            .collect()
    }
}

impl provider::Profiles for Store {
    fn profiles(&self) -> Vec<provider::Profile> {
        profiles_source::placeholder()
            .profiles()
            .into_iter()
            .map(|p| provider::Profile {
                color: PROFILE_COLORS
                    .iter()
                    .position(|c| *c == p.color)
                    .unwrap_or(0),
                row: Row {
                    id: p.id,
                    title: p.name,
                    detail: String::new(),
                },
                incognito: false,
            })
            .collect()
    }
}
