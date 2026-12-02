// Ria original, no Ardia source.

//! The Site Controls family (issue #578): the header and toggles of Site Controls read the open tab's stored site
//! settings (`ac_site_settings_get`) and the content blocker state (`ContentBlocker::state`), and each toggle writes
//! through (`ac_site_settings_set`, `ContentBlocker::set_allowed`).
//!
//! The store keeps the last read and reads again on a change, because the panel draws without waiting.
//! The blocked count of a page stays 0: no page reports blocked requests to the app yet.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::{Rc, Weak};

use ria_host_mac::core::content_blocker;
use ria_host_mac::launch::app_data::AppData;
use ria_ui::provider::Providers;
use ria_ui::site::controls::fixture::{Setting, SettingType, SettingValue, SiteStore, set_store};
use serde_json::{Value, json};

/// The engine key of each setting Site Controls offers (`SiteSettingType`).
const KINDS: [(SettingType, &str); 7] = [
    (SettingType::Camera, "camera"),
    (SettingType::Microphone, "microphone"),
    (SettingType::Location, "location"),
    (SettingType::Notifications, "notifications"),
    (SettingType::Popups, "popups"),
    (SettingType::Sound, "sound"),
    (SettingType::Autoplay, "autoplay"),
];

fn key(kind: SettingType) -> &'static str {
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or("", |(_, id)| id)
}

/// Put the engine's site settings and blocker state behind Site Controls.
pub fn register(data: &AppData, _: &mut Providers) {
    let store = Rc::new_cyclic(|me| EngineSites {
        data: data.clone(),
        me: me.clone(),
        settings: RefCell::default(),
        reading: RefCell::default(),
        blocker: RefCell::default(),
    });
    store.read_blocker();
    let weak = Rc::downgrade(&store);
    content_blocker::on_change(move |_, _| {
        if let Some(store) = weak.upgrade() {
            store.read_blocker();
        }
    });
    set_store(store);
}

// shortcut: the loaded profile only, as the other families; upgrade when Ria opens a second profile.
struct EngineSites {
    data: AppData,
    me: Weak<EngineSites>,
    settings: RefCell<BTreeMap<String, BTreeMap<SettingType, Setting>>>,
    reading: RefCell<HashSet<String>>,
    blocker: RefCell<Option<(bool, BTreeSet<String>)>>,
}

/// The offered settings of a `sites.settings` reply; a missing one reads as the default ask.
fn parse_settings(reply: &Value) -> BTreeMap<SettingType, Setting> {
    KINDS
        .iter()
        .map(|(kind, id)| {
            let s = &reply[*id];
            let value = s["value"]
                .as_str()
                .and_then(SettingValue::from_id)
                .unwrap_or(SettingValue::Ask);
            let is_default = s["isDefault"].as_bool().unwrap_or(true);
            (*kind, Setting { value, is_default })
        })
        .collect()
}

impl EngineSites {
    fn read_settings(&self, origin: &str) {
        if !self.reading.borrow_mut().insert(origin.to_owned()) {
            return;
        }
        let (me, origin) = (self.me.clone(), origin.to_owned());
        let args = json!({"origin": origin});
        self.send("ac_site_settings_get", args, move |result| {
            let Some(store) = me.upgrade() else { return };
            store.reading.borrow_mut().remove(&origin);
            match result {
                Ok(reply) => {
                    store
                        .settings
                        .borrow_mut()
                        .insert(origin, parse_settings(&reply["settings"]));
                    store.data.redraw();
                }
                Err(error) => eprintln!("[ria] ac_site_settings_get: {error}"),
            }
        });
    }

    fn read_blocker(&self) {
        let Some(blocker) = content_blocker::blocker() else {
            return;
        };
        let me = self.me.clone();
        blocker.state(Box::new(move |state| {
            let Some(store) = me.upgrade() else { return };
            let enabled = state["enabled"].as_bool().unwrap_or(false);
            let allowed = state["allowedHosts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|h| h.as_str().map(str::to_owned))
                .collect();
            *store.blocker.borrow_mut() = Some((enabled, allowed));
            store.data.redraw();
        }));
    }

    fn send(
        &self,
        name: &str,
        mut args: Value,
        done: impl FnOnce(Result<Value, String>) + 'static,
    ) {
        args["profile"] = json!(self.data.profile());
        let data = self.data.clone();
        data.engine()
            .call(name, data.profile_dir(), false, args, move |result| {
                done(result.map_err(|error| format!("{error:?}")))
            });
    }
}

impl SiteStore for EngineSites {
    fn settings(&self, origin: &str) -> Option<BTreeMap<SettingType, Setting>> {
        let kept = self.settings.borrow().get(origin).cloned();
        if kept.is_none() {
            self.read_settings(origin);
        }
        kept
    }

    fn blocker(&self) -> Option<(bool, BTreeSet<String>)> {
        self.blocker.borrow().clone()
    }

    fn set_setting(&self, origin: &str, kind: SettingType, value: SettingValue) {
        if let Some(kept) = self.settings.borrow_mut().get_mut(origin) {
            kept.insert(
                kind,
                Setting {
                    value,
                    is_default: value == SettingValue::Default,
                },
            );
        }
        let args = json!({"origin": origin, "type": key(kind), "value": value.id()});
        let (me, origin) = (self.me.clone(), origin.to_owned());
        self.send("ac_site_settings_set", args, move |result| {
            if let Err(error) = result {
                eprintln!("[ria] ac_site_settings_set: {error}");
            }
            if let Some(store) = me.upgrade() {
                store.read_settings(&origin);
            }
        });
    }

    fn set_allowed(&self, host: &str, allowed: bool) {
        if let Some((_, hosts)) = self.blocker.borrow_mut().as_mut() {
            if allowed {
                hosts.insert(host.to_owned());
            } else {
                hosts.remove(host);
            }
        }
        let Some(blocker) = content_blocker::blocker() else {
            return;
        };
        blocker.set_allowed(
            allowed,
            host,
            Box::new(|error| {
                if let Some(error) = error {
                    eprintln!("[ria] could not change the blocker for the site: {error}");
                }
            }),
        );
    }
}
