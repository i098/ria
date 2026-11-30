// Ported from ardia apps/browser/src/components/settings/panes/Profiles.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the Profiles pane reads from stores that Ria does not have yet. Each item names the Ardia code that
//! replaces it. The writes change the in-memory copy, so the pane responds.
//!
//! - [`ProfilesSource`]: state/profiles (hooks, actions, `sharingProfiles`) and state/browser (`deleteProfile`,
//!   `requestCreateProfile`). The default profile is the `defaultProfileId` setting of the Settings form.
//! - [`SyncSource`]: state/sync/engine. "Sync on" is also the `sync_on` of the form's env, which the
//!   "Sync this profile" row's `shown` rule reads.
//! - [`ProfileDataSource`]: `downloadSettings`, `preloadPages` and their setters of state/settings/paneData, and
//!   `pickFolder` of state/app/system. The separate-folders flag is the `separateDownloadFolders` setting.
//! - [`export_bookmarks`]: `exportBookmarks` of state/bookmarks/exportHtml.
//!
//! `RIA_PROFILES_STATE` seeds the placeholders once, for a proof render: a comma list of `dark`, `light`, `sync`
//! (sync on), `one` (one profile), `folders` (separate download folders). The scenes `shared` and `drag` are read
//! in `mod.rs`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use ria_state::browser::plural;
use ria_state::settings::SettingsAppearance;

use crate::settings::form::placeholder::{
    placeholder_settings, update_placeholder_env, update_placeholder_settings,
};
use crate::ui::theme::ProfileColor;

/// One profile (`Profile` of state/browser/types.ts).
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// A `symbol:` name or an emoji.
    pub icon: Option<String>,
    pub color: ProfileColor,
    /// The profile whose data this one shares (`dataId`); `None` keeps its own.
    pub data_id: Option<String>,
    pub share_top_apps: bool,
    pub sync_tabs: bool,
}

impl Profile {
    /// `dataIdOf` (state/profiles/profiles.ts:32).
    pub fn data_of(&self) -> &str {
        self.data_id.as_deref().unwrap_or(&self.id)
    }
}

/// The profiles, their order and the writes the pane makes.
pub trait ProfilesSource {
    /// Every profile, in `profileOrder`.
    fn profiles(&self) -> Vec<Profile>;
    fn order(&self) -> Vec<String> {
        self.profiles().into_iter().map(|p| p.id).collect()
    }
    fn profile(&self, id: &str) -> Option<Profile> {
        self.profiles().into_iter().find(|p| p.id == id)
    }
    fn default_profile_id(&self) -> String;
    /// `sharingProfiles`: the other profiles that share the data of `id`, in order.
    fn sharing_with(&self, id: &str) -> Vec<String> {
        let profiles = self.profiles();
        let Some(data) = profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.data_of().to_owned())
        else {
            return Vec::new();
        };
        profiles
            .iter()
            .filter(|p| p.id != id && p.data_of() == data)
            .map(|p| p.id.clone())
            .collect()
    }
    /// `useProfileDataStats`: "N pages in history · N bookmarks".
    fn data_stats(&self, id: &str) -> String;
    fn set_default(&self, id: &str);
    fn rename(&self, id: &str, name: &str);
    fn set_icon(&self, id: &str, icon: Option<String>);
    fn reorder(&self, order: &[String]);
    fn delete(&self, id: &str);
    /// Make a profile and return its id.
    fn create(&self) -> String;
    fn set_share_top_apps(&self, id: &str, share: bool);
}

/// The sync engine as the pane reads it.
pub trait SyncSource {
    fn sync_on(&self) -> bool;
    /// The sync link of `id`: `None` without one, else whether it syncs.
    fn link(&self, id: &str) -> Option<bool>;
    /// The tabs sync type is on.
    fn tabs_on(&self) -> bool;
    fn set_profile_synced(&self, id: &str, on: bool);
    fn set_open_tabs_synced(&self, id: &str, on: bool);
}

/// `downloadSettings` of one profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Downloads {
    pub folder: String,
    /// The organization set the folder.
    pub managed: bool,
}

/// The per-profile data of the panes.
pub trait ProfileDataSource {
    /// `None` until it loads.
    fn downloads(&self, id: &str) -> Option<Downloads>;
    fn preload_pages(&self, id: &str) -> bool;
    fn separate_folders(&self) -> bool;
    fn set_downloads_folder(&self, id: &str, folder: &str);
    fn set_preload_pages(&self, id: &str, on: bool);
    /// `pickFolder(current, prompt)`: the folder the user picked, `None` when cancelled.
    fn pick_folder(&self, current: &str, prompt: &str) -> Option<String>;
}

fn profile(id: &str, name: &str, icon: Option<&str>, color: ProfileColor) -> Profile {
    Profile {
        id: id.to_owned(),
        name: name.to_owned(),
        icon: icon.map(str::to_owned),
        color,
        data_id: None,
        share_top_apps: false,
        sync_tabs: false,
    }
}

/// Three profiles: "Personal", "Work" with an icon, and "School", which shares the data of "Work". The ids and
/// colours are those of the theme placeholder (settings/theme/placeholder.rs).
pub fn placeholder_profiles() -> Vec<Profile> {
    vec![
        profile("p-2", "Personal", None, ProfileColor::Green),
        profile(
            "p-1",
            "Work",
            Some("symbol:briefcase.fill"),
            ProfileColor::Plum,
        ),
        Profile {
            data_id: Some("p-1".to_owned()),
            share_top_apps: true,
            ..profile("p-3", "School", None, ProfileColor::Blue)
        },
    ]
}

const HOME: &str = "/Users/you";

/// The store that keeps each change of the profiles.
type Save = Box<dyn Fn(&[Profile])>;

struct Store {
    profiles: Vec<Profile>,
    created: usize,
    sync_on: bool,
    links: HashMap<String, bool>,
    tabs_on: bool,
    folders: HashMap<String, String>,
    preload: HashMap<String, bool>,
    /// The store that keeps each change of `profiles`, set by [`set_source`]; `None` keeps them in memory only.
    save: Option<Save>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store {
        profiles: placeholder_profiles(),
        created: 0,
        sync_on: false,
        links: HashMap::from([("p-1".to_owned(), true), ("p-2".to_owned(), false)]),
        tabs_on: true,
        folders: HashMap::new(),
        preload: HashMap::new(),
        save: None,
    });
    static SEEDED: Cell<bool> = const { Cell::new(false) };
}

/// The scene tokens of `RIA_PROFILES_STATE`.
pub fn scene() -> Vec<String> {
    std::env::var("RIA_PROFILES_STATE")
        .unwrap_or_default()
        .split(',')
        .map(|t| t.trim().to_owned())
        .collect()
}

pub fn scene_has(token: &str) -> bool {
    scene().iter().any(|t| t == token)
}

/// Apply `RIA_PROFILES_STATE` once.
pub fn seed() {
    if SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let scene = scene();
    let has = |token: &str| scene.iter().any(|t| t == token);
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        if has("one") {
            s.profiles.retain(|p| p.id == "p-1");
        }
        s.sync_on = has("sync");
    });
    if has("sync") {
        update_placeholder_env(|e| e.sync_on = true);
    }
    update_placeholder_settings(|s| {
        if has("dark") {
            s.appearance = SettingsAppearance::Dark;
        }
        if has("light") {
            s.appearance = SettingsAppearance::Light;
        }
        if has("folders") {
            s.separate_download_folders = true;
        }
    });
}

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    seed();
    STORE.with(|s| f(&mut s.borrow_mut()))
}

/// Change the profiles and hand them to the store of [`set_source`].
fn write_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    with_store(|s| {
        let result = f(s);
        if let Some(save) = &s.save {
            save(&s.profiles);
        }
        result
    })
}

/// Replace the in-memory profiles with those of a store, in `profileOrder`: the pane reads `profiles`, and each
/// change goes to `save`. The app calls it when a window opens (`ria-app` providers); the tests keep the placeholder.
pub fn set_source(profiles: Vec<Profile>, save: impl Fn(&[Profile]) + 'static) {
    with_store(|s| {
        s.profiles = profiles;
        s.save = Some(Box::new(save));
    });
}

fn edit(id: &str, change: impl FnOnce(&mut Profile)) {
    write_store(|s| {
        if let Some(p) = s.profiles.iter_mut().find(|p| p.id == id) {
            change(p);
        }
    });
}

/// The in-memory stores of the pane.
pub struct Placeholder;

/// The source of the pane.
pub fn placeholder() -> Placeholder {
    Placeholder
}

impl ProfilesSource for Placeholder {
    fn profiles(&self) -> Vec<Profile> {
        with_store(|s| s.profiles.clone())
    }
    fn default_profile_id(&self) -> String {
        seed();
        placeholder_settings().default_profile_id
    }
    fn data_stats(&self, id: &str) -> String {
        let Some(data) = self.profile(id).map(|p| p.data_of().to_owned()) else {
            return String::new();
        };
        let (pages, bookmarks) = match data.as_str() {
            "p-1" => (214, 38),
            "p-2" => (1290, 112),
            _ => (0, 0),
        };
        format!(
            "{} in history · {}",
            plural(pages, "page"),
            plural(bookmarks, "bookmark")
        )
    }
    fn set_default(&self, id: &str) {
        update_placeholder_settings(|s| s.default_profile_id = id.to_owned());
    }
    fn rename(&self, id: &str, name: &str) {
        edit(id, |p| p.name = name.to_owned());
    }
    fn set_icon(&self, id: &str, icon: Option<String>) {
        edit(id, |p| p.icon = icon);
    }
    fn reorder(&self, order: &[String]) {
        write_store(|s| {
            s.profiles.sort_by_key(|p| {
                order
                    .iter()
                    .position(|id| *id == p.id)
                    .unwrap_or(usize::MAX)
            });
        });
    }
    fn delete(&self, id: &str) {
        let first = write_store(|s| {
            if s.profiles.len() > 1 {
                s.profiles.retain(|p| p.id != id);
            }
            s.profiles[0].id.clone()
        });
        if self.default_profile_id() == id {
            self.set_default(&first);
        }
    }
    fn create(&self) -> String {
        write_store(|s| {
            // A saved store keeps the ids of an earlier run, so skip an id that is taken.
            let id = loop {
                s.created += 1;
                let id = format!("p-new-{}", s.created);
                if s.profiles.iter().all(|p| p.id != id) {
                    break id;
                }
            };
            let name = format!("Profile {}", s.profiles.len() + 1);
            s.profiles
                .push(profile(&id, &name, None, ProfileColor::Orange));
            id
        })
    }
    fn set_share_top_apps(&self, id: &str, share: bool) {
        edit(id, |p| p.share_top_apps = share);
    }
}

impl SyncSource for Placeholder {
    fn sync_on(&self) -> bool {
        with_store(|s| s.sync_on)
    }
    fn link(&self, id: &str) -> Option<bool> {
        with_store(|s| s.links.get(id).copied())
    }
    fn tabs_on(&self) -> bool {
        with_store(|s| s.tabs_on)
    }
    fn set_profile_synced(&self, id: &str, on: bool) {
        with_store(|s| {
            if let Some(link) = s.links.get_mut(id) {
                *link = on;
            }
        });
    }
    fn set_open_tabs_synced(&self, id: &str, on: bool) {
        edit(id, |p| p.sync_tabs = on);
    }
}

impl ProfileDataSource for Placeholder {
    fn downloads(&self, id: &str) -> Option<Downloads> {
        let managed = id == "p-3";
        with_store(|s| {
            let folder = s.folders.get(id).cloned().unwrap_or_else(|| {
                if managed {
                    format!("{HOME}/Documents/School Downloads")
                } else {
                    format!("{HOME}/Downloads")
                }
            });
            Some(Downloads { folder, managed })
        })
    }
    fn preload_pages(&self, id: &str) -> bool {
        with_store(|s| s.preload.get(id).copied().unwrap_or(false))
    }
    fn separate_folders(&self) -> bool {
        seed();
        placeholder_settings().separate_download_folders
    }
    fn set_downloads_folder(&self, id: &str, folder: &str) {
        with_store(|s| s.folders.insert(id.to_owned(), folder.to_owned()));
    }
    fn set_preload_pages(&self, id: &str, on: bool) {
        with_store(|s| s.preload.insert(id.to_owned(), on));
    }
    // shortcut: no folder panel is wired to ria-ui yet, so the pick swaps Downloads and Desktop; call the host's panel when it lands.
    fn pick_folder(&self, current: &str, _prompt: &str) -> Option<String> {
        let desktop = format!("{HOME}/Desktop");
        Some(if current == desktop {
            format!("{HOME}/Downloads")
        } else {
            desktop
        })
    }
}

/// `exportBookmarks(profileId)`: the path of the saved file, `None` when the save was cancelled.
pub fn export_bookmarks(profile_id: &str) -> Result<Option<String>, String> {
    let name = placeholder()
        .profile(profile_id)
        .map(|p| p.name)
        .ok_or_else(|| "The profile is gone.".to_owned())?;
    Ok(Some(format!("{HOME}/Downloads/{name} Bookmarks.html")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn school_shares_the_data_of_work() {
        let src = placeholder();
        assert_eq!(src.sharing_with("p-3"), ["p-1"]);
        assert_eq!(src.sharing_with("p-1"), ["p-3"]);
        assert!(src.sharing_with("p-2").is_empty());
        assert_eq!(src.data_stats("p-3"), src.data_stats("p-1"));
    }

    #[test]
    fn deleting_the_default_moves_the_default() {
        let src = placeholder();
        src.set_default("p-2");
        src.delete("p-2");
        assert!(src.profile("p-2").is_none());
        assert_eq!(src.default_profile_id(), "p-1");
        src.delete("p-1");
        src.delete("p-3");
        assert_eq!(src.order().len(), 1, "the last profile stays");
    }
}
