// Ria original, no Ardia source.

//! The extensions family (issue #470): the Extensions section and page read the engine's extension list, and each
//! change is an engine call (`extensions.list`, `setEnabled`, `configure`, `reload`, `uninstall`, `install` of
//! `ria_engine::domains::browser::extensions`). The engine keeps the extensions in the profile, so they come back
//! after a relaunch. `ria_state::extensions::apply` is still `todo!()` (slice 2.22); this file does what
//! `state/extensions/actions.ts` does for these screens: call, then read the list again.

use std::cell::RefCell;
use std::path::Path;
use std::rc::{Rc, Weak};

use ria_core::url::web_store::web_store_extension_id;
use ria_engine::api::extensions::ListReply;
use ria_engine::domains::browser::{self, CallContext, Route};
use ria_engine::types::{InstalledExtension as EngineExtension, InstalledExtensionSiteAccess};
use ria_host_mac::launch::app_data::AppData;
use ria_ui::provider::Providers;
use ria_ui::settings::profile_extensions::placeholder::{
    Configure, ExtensionSource, InstalledExtension, SiteAccess, WEB_STORE_HOME,
};
use ria_ui::settings::profile_extensions::set_source;
use serde_json::{Value, json};

/// Put the engine's list in place of the placeholder list.
pub fn register(data: &AppData, _: &mut Providers) {
    let store = Rc::new_cyclic(|me| {
        RefCell::new(EngineExtensions {
            data: data.clone(),
            me: me.clone(),
            list: Vec::new(),
        })
    });
    store.borrow().refresh();
    // An install from the Web Store or a change in the engine also reads the list again.
    let weak = Rc::downgrade(&store);
    data.engine().on_event("extensions.changed", move |_| {
        if let Some(store) = weak.upgrade() {
            store.borrow().refresh();
        }
    });
    set_source(store);
}

// shortcut: one list for the loaded profile; the `profile` argument of each call is not read until Ria opens a window
// for a second profile.
struct EngineExtensions {
    data: AppData,
    me: Weak<RefCell<EngineExtensions>>,
    list: Vec<InstalledExtension>,
}

impl EngineExtensions {
    /// Run engine call `name`, then read the list again.
    fn call(&self, name: &'static str, args: Value) {
        let me = self.me.clone();
        self.send(name, args, move |result| {
            if let Err(error) = result {
                eprintln!("[ria] {name}: {error}");
            }
            // A call that fails before it reaches the engine answers at once, while the screen holds the store.
            if let Some(store) = me.upgrade()
                && let Ok(store) = store.try_borrow()
            {
                store.refresh();
            }
        });
    }

    /// `extensions.list`: keep the list and draw the windows again.
    fn refresh(&self) {
        let me = self.me.clone();
        self.send("extensions.list", json!({}), move |result| {
            let list = result.and_then(|reply| {
                serde_json::from_value::<ListReply>(reply).map_err(|error| error.to_string())
            });
            let Some(store) = me.upgrade() else {
                return;
            };
            match list {
                Ok(reply) => {
                    store.borrow_mut().list = reply.extensions.into_iter().map(row).collect();
                    store.borrow().data.redraw();
                }
                Err(error) => eprintln!("[ria] extensions.list: {error}"),
            }
        });
    }

    fn send(&self, name: &str, args: Value, done: impl FnOnce(Result<Value, String>) + 'static) {
        let Some(Route::Engine(route)) = browser::route(name, false) else {
            return done(Err("no engine route".into()));
        };
        let context = CallContext {
            profile_name: self.data.profile().to_owned(),
            profile_dir: self.data.profile_dir().to_owned(),
            private: false,
            ui_locale: "en".to_owned(),
        };
        // `call_engine` emits `extensions.changed` for the app; this store reads the list in `done` instead.
        browser::call_engine(
            self.data.engine(),
            &route,
            &context,
            args,
            Rc::new(|_, _| {}),
            move |result| done(result.map_err(|error| format!("{error:?}"))),
        );
    }

    fn find(&mut self, id: &str) -> Option<&mut InstalledExtension> {
        self.list.iter_mut().find(|x| x.id == id)
    }
}

impl ExtensionSource for EngineExtensions {
    fn list(&self, _profile: &str) -> Vec<InstalledExtension> {
        self.list.clone()
    }
    fn set_enabled(&mut self, _profile: &str, id: &str, enabled: bool) {
        if let Some(x) = self.find(id) {
            x.enabled = enabled;
        }
        self.call(
            "extensions.setEnabled",
            json!({"id": id, "enabled": enabled}),
        );
    }
    fn set_pinned(&mut self, _profile: &str, id: &str, pinned: bool) {
        if let Some(x) = self.find(id) {
            x.pinned = pinned;
        }
        self.call(
            "extensions.configure",
            json!({"id": id, "options": {"pinned": pinned}}),
        );
    }
    fn configure(&mut self, _profile: &str, id: &str, options: Configure) {
        let options = match options {
            Configure::SiteAccess(access) => json!({"siteAccess": access.value()}),
            Configure::Incognito(on) => json!({"incognito": on}),
            Configure::UserScripts(on) => json!({"userScripts": on}),
        };
        self.call(
            "extensions.configure",
            json!({"id": id, "options": options}),
        );
    }
    fn reload(&mut self, _profile: &str, id: &str) {
        self.call("extensions.reload", json!({"id": id}));
    }
    fn remove(&mut self, _profile: &str, id: &str) {
        self.list.retain(|x| x.id != id);
        self.call("extensions.uninstall", json!({"id": id}));
    }
    fn add_from_link(&mut self, _profile: &str, link: &str) -> Option<String> {
        web_store_extension_id(link)
            .map(|id| format!("https://chromewebstore.google.com/detail/{id}"))
    }
    fn load_unpacked(&mut self, _profile: &str, path: &Path) {
        self.call(
            "extensions.install",
            json!({"path": path.to_string_lossy()}),
        );
    }
    fn open_web_store(&self, _profile: &str) -> String {
        WEB_STORE_HOME.to_owned()
    }
}

/// The row of the screens from the engine's extension.
fn row(x: EngineExtension) -> InstalledExtension {
    InstalledExtension {
        id: x.id,
        name: x.name,
        version: x.version,
        icon: "puzzlepiece.extension",
        description: x.description,
        enabled: x.enabled,
        pinned: x.pinned,
        incognito: x.incognito,
        user_scripts: x.user_scripts.unwrap_or(false),
        user_scripts_available: x.user_scripts_available.unwrap_or(false),
        site_access: x.site_access.map(|access| match access {
            InstalledExtensionSiteAccess::ONALLSITES => SiteAccess::AllSites,
            InstalledExtensionSiteAccess::ONSPECIFICSITES => SiteAccess::SpecificSites,
            InstalledExtensionSiteAccess::ONCLICK => SiteAccess::OnClick,
        }),
        permissions: x.permissions,
        options_url: x.options_url,
        web_store_url: x.web_store_url,
        from_web_store: x.from_web_store,
        path: x.path,
        errors: x.errors,
        may_modify: x.may_modify,
    }
}
