// Ria original, no Ardia source.

//! The plugins family (issues #470 and #495): the rows of the user's plugins come from the plugins folder, and what
//! the user changes in the Plugins pane and on a plugin page is saved in `plugins.json` of the profile (Ardia keeps
//! the same records in `plugins.json`, state/plugins/store.ts:123).
//!
//! The folder read is Ardia's `PluginFolders.list` (packages/shell/ios/PluginFolders.swift:143) with `listingsOf`
//! (state/plugins/lifecycle.ts:47) and `listingOf` (state/plugins/appChecks.ts:66). Ria does not fetch the official
//! catalogue (Ardia `platform/plugins.ts`), so the official rows stay those of `ria_ui::settings::plugins::placeholder`.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use ria_host_mac::launch::app_data::AppData;
use ria_state::plugins::PluginListing;
use ria_state::shared::plugin_manifest::read_manifest;
use ria_state::shared::sha256::sha256;
use ria_ui::provider::Providers;
use ria_ui::settings::plugins::placeholder::{PluginRecords, RowValue, persist, set_listings};
use serde_json::{Value, json};

/// `PluginFolders.maxPlugins` (PluginFolders.swift:6).
const MAX_PLUGINS: usize = 64;
/// `PluginFiles.manifestLimit` (PluginFiles.swift:36).
const MANIFEST_LIMIT: u64 = 1 << 20;

/// List the plugins folder, then load the saved records into the plugin store and save each change.
pub fn register(data: &AppData, _: &mut Providers) {
    if let Some(folder) = plugins_folder(Path::new(data.profile_dir())) {
        set_listings(list(&folder), folder.display().to_string());
    }
    let path = PathBuf::from(data.profile_dir()).join("plugins.json");
    let saved = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|value| read(&value));
    persist(saved, move |records| save(&path, records));
}

/// `<config folder>/plugins` (PluginFolders.swift:23). The engine profile is `<data folder>/Chromium/<profile>`; the
/// config folder is `<data folder>/config` for a scratch `RIA_DATA_DIR`, else `~/.config/ria` (launch_config.rs:424).
// shortcut: reads RIA_DATA_DIR again because `AppData` has no config folder; take it from `LaunchConfig` when AppData exposes it.
fn plugins_folder(profile_dir: &Path) -> Option<PathBuf> {
    let config = if std::env::var_os("RIA_DATA_DIR").is_some_and(|v| !v.is_empty()) {
        profile_dir.parent()?.parent()?.join("config")
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config/ria")
    };
    Some(config.join("plugins"))
}

/// `PluginFolders.isName` (PluginFolders.swift:9): `^[a-z0-9][a-z0-9-]{0,39}$`.
fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    (1..=40).contains(&bytes.len())
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// The listing of each plugin folder, by name, at most [`MAX_PLUGINS`].
fn list(folder: &Path) -> Vec<PluginListing> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_name(name))
        .collect();
    names.sort();
    names.truncate(MAX_PLUGINS);
    names
        .into_iter()
        .map(|name| {
            let (text, folder_id) = manifest_text(&folder.join(&name));
            listing_of(name, text, folder_id)
        })
        .collect()
}

/// `manifestText` (PluginFolders.swift:107) with `readManifest` (PluginFiles.swift:55): the text of `plugin.json`, or
/// the problem of `READ_PROBLEMS` (lifecycle.ts:32), and the folder's `dev:ino` id.
fn manifest_text(path: &Path) -> (Result<String, &'static str>, String) {
    const MISSING: &str = "The folder has no plugin.json";
    const UNREADABLE: &str = "plugin.json couldn't be read";
    const TOO_BIG: &str = "plugin.json is over 1 MB";
    let Some(info) = fs::metadata(path).ok().filter(|info| info.is_dir()) else {
        return (Err(MISSING), String::new());
    };
    let folder_id = format!("{}:{}", info.dev(), info.ino());
    let file = path.join("plugin.json");
    let text = match fs::symlink_metadata(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Err(MISSING),
        Err(_) => Err(UNREADABLE),
        Ok(info) if info.file_type().is_symlink() => {
            Err("plugin.json is a link; it must be a file in the plugin's folder")
        }
        Ok(info) if !info.is_file() => Err("plugin.json isn't a file"),
        Ok(info) if info.len() > MANIFEST_LIMIT => Err(TOO_BIG),
        Ok(_) => {
            let mut bytes = Vec::new();
            match File::open(&file).and_then(|f| f.take(MANIFEST_LIMIT + 1).read_to_end(&mut bytes))
            {
                Err(_) => Err(UNREADABLE),
                Ok(n) if n as u64 > MANIFEST_LIMIT => Err(TOO_BIG),
                Ok(_) => String::from_utf8(bytes).map_err(|_| UNREADABLE),
            }
        }
    };
    (text, folder_id)
}

/// `listingOf` (appChecks.ts:66).
// shortcut: `appProblems` (appChecks.ts) is not ported, so only the manifest and name checks run; add it when slice 2.17 ports it.
fn listing_of(name: String, text: Result<String, &str>, folder_id: String) -> PluginListing {
    let text = match text {
        Ok(text) => text,
        Err(problem) => {
            return PluginListing {
                name,
                problems: vec![problem.to_owned()],
                folder_id,
                ..PluginListing::default()
            };
        }
    };
    // `manifestHash` (appChecks.ts:29).
    let hash = sha256(&format!("{text}\u{0}{folder_id}"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let read = read_manifest(&text);
    let mut problems = read.problems;
    // The checked manifest of `ria_state::shared` and the screen's `ria_state::plugins` one share the JSON shape.
    let manifest = read.manifest.and_then(|m| {
        if m.name != name {
            problems.push(format!(
                "plugin.json: name is {}, but its folder is {name}",
                m.name
            ));
        }
        serde_json::to_value(m)
            .and_then(serde_json::from_value)
            .ok()
    });
    PluginListing {
        name,
        manifest: manifest.filter(|_| problems.is_empty()),
        problems,
        hash: Some(hash),
        folder_id,
        ..PluginListing::default()
    }
}

fn read(value: &Value) -> Option<PluginRecords> {
    let values: Vec<(String, String, Value)> =
        serde_json::from_value(value["values"].clone()).ok()?;
    Some(PluginRecords {
        listed: serde_json::from_value(value["listed"].clone()).ok()?,
        installed: serde_json::from_value(value["installed"].clone()).ok()?,
        enabled: serde_json::from_value(value["enabled"].clone()).ok()?,
        approved: serde_json::from_value(value["approved"].clone()).ok()?,
        review: serde_json::from_value(value["review"].clone()).ok()?,
        values: values
            .into_iter()
            .filter_map(|(name, key, value)| {
                let value = match value {
                    Value::Bool(on) => RowValue::Bool(on),
                    Value::String(text) => RowValue::Text(text),
                    Value::Number(n) => RowValue::Number(n.as_f64()?),
                    _ => return None,
                };
                Some(((name, key), value))
            })
            .collect(),
        secrets: serde_json::from_value(value["secrets"].clone()).ok()?,
    })
}

fn save(path: &Path, records: &PluginRecords) {
    let values: Vec<Value> = records
        .values
        .iter()
        .map(|((name, key), value)| {
            let value = match value {
                RowValue::Bool(on) => json!(on),
                RowValue::Text(text) => json!(text),
                RowValue::Number(n) => json!(n),
            };
            json!([name, key, value])
        })
        .collect();
    let text = json!({
        "listed": records.listed,
        "installed": records.installed,
        "enabled": records.enabled,
        "approved": records.approved,
        "review": records.review,
        "values": values,
        "secrets": records.secrets,
    })
    .to_string();
    // Write a new file and rename it, so a crash never leaves half a file.
    let next = path.with_extension("json.new");
    if let Err(error) = std::fs::write(&next, text).and_then(|()| std::fs::rename(&next, path)) {
        eprintln!("[ria] could not save plugins.json: {error}");
    }
}
