// Ria original, no Ardia source.

//! What the Settings form reads from stores that Ria does not have yet. Each function names the Ardia store that
//! replaces it.
//!
//! - [`placeholder_profiles`]: `useProfiles` of state/browser/profiles, read from the profiles store that
//!   `Providers::profiles` reads (settings/profiles/placeholder.rs, loaded by `ria-app` when a window opens).
//! - [`placeholder_settings`] and [`update_placeholder_settings`]: `useSettings` and `updateSettings` of
//!   state/settings. The copy lives in memory, so a `SettingToggle` responds.
//! - [`placeholder_unshown`]: the layout, `liquidGlass`, state/sync/engine, state/live/calendar and
//!   state/plugins/officialView that `useUnshownSettings` reads.
//! - [`placeholder_flash`] and [`flash_setting`]: the flash of state/settings/searchState.
//! - The avatar of [`placeholder_avatar`] replaces state/telemetry/identity.

use std::cell::RefCell;
use std::collections::BTreeSet;

use ria_core::identity::anonymous_identity::{AnonymousAvatar, anonymous_identity};
use ria_state::settings::Settings;

use crate::settings::index::placeholder::placeholder_env as index_env;
use crate::settings::index::types::SettingsEnv;
use crate::settings::index::{SettingId, unshown_settings};

/// A profile as the form lists it: its id and name.
// shortcut: `&'static str` (interned) because the kit `PopUp` takes static option text; use `String` when `PopUp` takes owned text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileSummary {
    pub id: &'static str,
    pub name: &'static str,
}

/// The profiles of the profiles store, in `profileOrder`: the same copy that `Providers::profiles` reads.
pub fn placeholder_profiles() -> Vec<ProfileSummary> {
    use crate::settings::profiles::placeholder::{ProfilesSource, placeholder};
    use crate::settings::tabs::placeholder::intern;
    placeholder()
        .profiles()
        .iter()
        .map(|p| ProfileSummary {
            id: intern(&p.id),
            name: intern(&p.name),
        })
        .collect()
}

/// The store that keeps each change of the settings.
type Save = Box<dyn Fn(&Settings)>;

struct Store {
    settings: Settings,
    /// The env the `shown` rules read: the index's placeholder env.
    env: SettingsEnv,
    /// The setting that search flashed last, and a stamp that changes on each flash (`flash.at`).
    flash: Option<(SettingId, u64)>,
    /// The store that keeps each change, set by [`set_source`]; `None` keeps the settings in memory only.
    save: Option<Save>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store {
        settings: Settings {
            default_profile_id: "p-1".to_owned(),
            ..Settings::default()
        },
        env: index_env(),
        flash: None,
        save: None,
    });
}

/// The settings, as `useSettings` gives them.
pub fn placeholder_settings() -> Settings {
    STORE.with(|s| s.borrow().settings.clone())
}

/// `updateSettings`: change the settings, and hand them to the store of [`set_source`].
pub fn update_placeholder_settings(change: impl FnOnce(&mut Settings)) {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        change(&mut s.settings);
        if let Some(save) = &s.save {
            save(&s.settings);
        }
    });
}

/// Replace the in-memory settings with those of a store: the screens read `settings`, and each change goes to
/// `save`. The app calls it when a window opens (`ria-app` providers); the tests keep the placeholder.
pub fn set_source(settings: Settings, save: impl Fn(&Settings) + 'static) {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        s.settings = settings;
        s.save = Some(Box::new(save));
    });
}

/// Change the env in memory, as the stores it stands for would.
pub fn update_placeholder_env(change: impl FnOnce(&mut SettingsEnv)) {
    STORE.with(|s| change(&mut s.borrow_mut().env));
}

/// `unshownSettings` over the placeholder settings and env.
pub fn placeholder_unshown() -> BTreeSet<SettingId> {
    STORE.with(|s| {
        let s = s.borrow();
        unshown_settings(&s.settings, &s.env)
    })
}

/// The last search flash: the setting and its stamp.
pub fn placeholder_flash() -> Option<(SettingId, u64)> {
    STORE.with(|s| s.borrow().flash)
}

/// Flash the anchor of `id`, as a pick in Settings search does.
pub fn flash_setting(id: SettingId) {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let stamp = s.flash.map_or(1, |(_, stamp)| stamp + 1);
        s.flash = Some((id, stamp));
    });
}

/// The anonymous avatar of this install.
pub fn placeholder_avatar() -> AnonymousAvatar {
    anonymous_identity("ria-placeholder-install").avatar
}
