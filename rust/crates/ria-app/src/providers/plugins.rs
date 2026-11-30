// Ria original, no Ardia source.

//! The plugins family (issue #470): what the user changes in the Plugins pane and on a plugin page, saved in
//! `plugins.json` of the profile (Ardia keeps the same records in `plugins.json`, state/plugins/store.ts:123).
//!
//! `ria_state::plugins::apply` is still `todo!()` (slice 2.17), and Ria has no host that lists plugin folders or
//! fetches the official catalogue (Ardia `platform/plugins.ts`). So the rows of the pane stay the rows of
//! `ria_ui::settings::plugins::placeholder`, and this file saves and loads the user's records over them: which plugins
//! are on, approved, waiting for review, installed or removed, the row values and which secrets are set.

use std::path::{Path, PathBuf};

use ria_host_mac::launch::app_data::AppData;
use ria_ui::provider::Providers;
use ria_ui::settings::plugins::placeholder::{PluginRecords, RowValue, persist};
use serde_json::{Value, json};

/// Load the saved records into the plugin store and save each change.
pub fn register(data: &AppData, _: &mut Providers) {
    let path = PathBuf::from(data.profile_dir()).join("plugins.json");
    let saved = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .and_then(|value| read(&value));
    persist(saved, move |records| save(&path, records));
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
