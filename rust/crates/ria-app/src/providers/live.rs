// Ria original, no Ardia source.

//! The Live items family (issue #471): what the user changes in the live folders and the calendar is saved in the
//! profile and read back after a restart, as Ardia's `state/live` store persists it.
//!
//! The items themselves come from GitHub, Notion and the calendar over the network in Ardia; Ria has no live
//! source yet, so the rows stay the sample rows of `ria-ui`. The user's choices on them are real: the folders
//! (collapsed, completed shown), the read marks, the completed list, the folded stacks, the calendar settings and
//! the dismissed alerts.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ria_host_mac::launch::app_data::AppData;
use ria_ui::live::fixture::{self, LiveFixture};
use ria_ui::provider::Providers;
use ria_ui::sidebar::live::provider::{self as folders, LiveUi};
use serde_json::{Value, json};

/// The file of the family in the profile folder.
const FILE: &str = "Ria Live.json";

pub fn register(data: &AppData, _: &mut Providers) {
    let path = Path::new(data.profile_dir()).join(FILE);
    let saved: Value = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let file = Rc::new(SavedFile {
        path,
        doc: RefCell::new(saved.clone()),
    });
    let mut live = LiveUi::default();
    load_folders(&mut live, &saved["folders"]);
    let save = file.clone();
    folders::set_source(live, move |live| save.put("folders", folders_doc(live)));
    let save = file.clone();
    fixture::set_source(
        |f| load_calendar(f, &saved["calendar"]),
        move |f| save.put("calendar", calendar_doc(f)),
    );
}

/// The saved document; a part is written to disk only when it changed.
struct SavedFile {
    path: PathBuf,
    doc: RefCell<Value>,
}

impl SavedFile {
    fn put(&self, key: &str, part: Value) {
        let mut doc = self.doc.borrow_mut();
        if doc[key] == part {
            return;
        }
        if !doc.is_object() {
            *doc = json!({});
        }
        doc[key] = part;
        if let Err(error) = std::fs::write(&self.path, doc.to_string()) {
            eprintln!("[ria] could not save live items: {error}");
        }
    }
}

fn folders_doc(live: &LiveUi) -> Value {
    let mut stacks: Vec<&String> = live.collapsed_stacks.iter().collect();
    stacks.sort();
    json!({
        "folders": live.folders,
        "unread": live.unread,
        "completed": live.completed,
        "collapsedStacks": stacks,
    })
}

fn load_folders(live: &mut LiveUi, doc: &Value) {
    if let Ok(v) = serde_json::from_value(doc["folders"].clone()) {
        live.folders = v;
    }
    if let Ok(v) = serde_json::from_value(doc["unread"].clone()) {
        live.unread = v;
    }
    if let Ok(v) = serde_json::from_value(doc["completed"].clone()) {
        live.completed = v;
    }
    if let Ok(v) = serde_json::from_value::<HashSet<String>>(doc["collapsedStacks"].clone()) {
        live.collapsed_stacks = v;
    }
}

fn calendar_doc(f: &LiveFixture) -> Value {
    json!({ "settings": f.settings, "dismissedNow": f.dismissed_now })
}

fn load_calendar(f: &mut LiveFixture, doc: &Value) {
    if let Ok(v) = serde_json::from_value(doc["settings"].clone()) {
        f.settings = v;
    }
    if let Ok(v) = serde_json::from_value::<BTreeMap<String, f64>>(doc["dismissedNow"].clone()) {
        f.dismissed_now = v;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_saved_choices_come_back() {
        // The `live` test target (harness = false) drops this fn, so a module-level import is unused there.
        use super::*;

        let mut live = LiveUi::default();
        live.folders[0].collapsed = !live.folders[0].collapsed;
        live.unread.clear();
        live.collapsed_stacks.insert("st-2".into());
        let mut back = LiveUi::default();
        load_folders(&mut back, &folders_doc(&live));
        assert_eq!(back.folders, live.folders);
        assert_eq!(back.unread, live.unread);
        assert_eq!(back.collapsed_stacks, live.collapsed_stacks);

        let mut f = fixture::live_fixture();
        f.settings.show_preview = !f.settings.show_preview;
        f.dismissed_now.insert("ev-1@1".into(), 42.0);
        let mut g = fixture::live_fixture();
        load_calendar(&mut g, &calendar_doc(&f));
        assert_eq!((g.settings, g.dismissed_now), (f.settings, f.dismissed_now));
    }
}
