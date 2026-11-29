// Ported from ardia apps/browser/src/components/settings/panes/ProfileExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The data of the Extensions section and page until the stores land: [`ExtensionSource`] is what
//! `state/extensions/store` and `state/extensions/actions` give the screens in Ardia, and [`PlaceholderExtensions`]
//! keeps the list in memory, so a toggle, a pop-up, a reload or a remove shows at once.
//!
//! Changes from Ardia:
//! - The engine installs, reloads and removes extensions in Ardia. Here each write changes only the in-memory list:
//!   a reload clears the errors, and a chosen unpacked folder adds a row at once.
//! - `icon` is a symbol name, not the URI of the extension's icon image.

use std::path::Path;

use ria_core::url::web_store::web_store_extension_id;

/// `WEB_STORE_HOME` (`state/extensions/actions.ts:41`).
pub const WEB_STORE_HOME: &str = "https://chromewebstore.google.com/category/extensions";

/// `SiteAccess` (`ProfileExtensions.tsx:29`), from the engine's `ON_CLICK`, `ON_SPECIFIC_SITES` and `ON_ALL_SITES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteAccess {
    AllSites,
    SpecificSites,
    OnClick,
}

/// `SITE_ACCESS` (`ProfileExtensions.tsx:30-34`): the value and the title of each choice.
pub const SITE_ACCESS: [(SiteAccess, &str, &str); 3] = [
    (SiteAccess::AllSites, "allSites", "On all sites"),
    (
        SiteAccess::SpecificSites,
        "specificSites",
        "On specific sites",
    ),
    (SiteAccess::OnClick, "onClick", "On click"),
];

impl SiteAccess {
    /// The pop-up value of the choice.
    pub fn value(self) -> &'static str {
        SITE_ACCESS
            .iter()
            .find(|(access, _, _)| *access == self)
            .map_or("allSites", |(_, value, _)| value)
    }

    /// The choice of a pop-up value.
    pub fn of(value: &str) -> Option<SiteAccess> {
        SITE_ACCESS
            .iter()
            .find(|(_, v, _)| *v == value)
            .map(|(access, _, _)| *access)
    }
}

/// `InstalledExtension` (`state/extensions/store.ts`): the fields the screens read.
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub icon: &'static str,
    pub description: String,
    pub enabled: bool,
    pub pinned: bool,
    pub incognito: bool,
    pub user_scripts: bool,
    pub user_scripts_available: bool,
    /// `None` when the extension reports no site access.
    pub site_access: Option<SiteAccess>,
    pub permissions: Vec<String>,
    pub options_url: Option<String>,
    pub web_store_url: Option<String>,
    pub from_web_store: bool,
    pub path: Option<String>,
    pub errors: Vec<String>,
    pub may_modify: bool,
}

/// The options of `configure` (`configureExtension`'s third argument).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Configure {
    SiteAccess(SiteAccess),
    Incognito(bool),
    UserScripts(bool),
}

/// What the screens read and change. A store replaces [`PlaceholderExtensions`] behind it.
pub trait ExtensionSource {
    /// `useExtensionList(profile)`.
    fn list(&self, profile: &str) -> Vec<InstalledExtension>;
    fn set_enabled(&mut self, profile: &str, id: &str, enabled: bool);
    fn set_pinned(&mut self, profile: &str, id: &str, pinned: bool);
    fn configure(&mut self, profile: &str, id: &str, options: Configure);
    fn reload(&mut self, profile: &str, id: &str);
    fn remove(&mut self, profile: &str, id: &str);
    /// `addFromWebStore`: the Web Store page to open, or `None` when the text names no extension.
    fn add_from_link(&mut self, profile: &str, link: &str) -> Option<String>;
    /// `loadUnpacked` after the folder chooser picked `path`.
    fn load_unpacked(&mut self, profile: &str, path: &Path);
    /// `openWebStoreFor`: the page to open.
    fn open_web_store(&self, profile: &str) -> String;
}

/// The in-memory list.
// shortcut: one list for every profile; key it by profile when the extension store lands.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderExtensions {
    pub list: Vec<InstalledExtension>,
}

impl Default for PlaceholderExtensions {
    fn default() -> Self {
        PlaceholderExtensions {
            list: placeholder_extensions(),
        }
    }
}

impl PlaceholderExtensions {
    fn find(&mut self, id: &str) -> Option<&mut InstalledExtension> {
        self.list.iter_mut().find(|x| x.id == id)
    }
}

impl ExtensionSource for PlaceholderExtensions {
    fn list(&self, _profile: &str) -> Vec<InstalledExtension> {
        self.list.clone()
    }
    fn set_enabled(&mut self, _profile: &str, id: &str, enabled: bool) {
        if let Some(x) = self.find(id) {
            x.enabled = enabled;
        }
    }
    fn set_pinned(&mut self, _profile: &str, id: &str, pinned: bool) {
        if let Some(x) = self.find(id) {
            x.pinned = pinned;
        }
    }
    fn configure(&mut self, _profile: &str, id: &str, options: Configure) {
        if let Some(x) = self.find(id) {
            match options {
                Configure::SiteAccess(access) => x.site_access = Some(access),
                Configure::Incognito(on) => x.incognito = on,
                Configure::UserScripts(on) => x.user_scripts = on,
            }
        }
    }
    fn reload(&mut self, _profile: &str, id: &str) {
        if let Some(x) = self.find(id) {
            x.errors.clear();
        }
    }
    fn remove(&mut self, _profile: &str, id: &str) {
        self.list.retain(|x| x.id != id);
    }
    fn add_from_link(&mut self, _profile: &str, link: &str) -> Option<String> {
        web_store_extension_id(link)
            .map(|id| format!("https://chromewebstore.google.com/detail/{id}"))
    }
    fn load_unpacked(&mut self, _profile: &str, path: &Path) {
        let name = path.file_name().map_or_else(
            || "Unpacked extension".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let path = path.to_string_lossy().into_owned();
        if self
            .list
            .iter()
            .any(|x| x.path.as_deref() == Some(path.as_str()))
        {
            return;
        }
        self.list.push(InstalledExtension {
            id: format!("unpacked-{}", self.list.len() + 1),
            name,
            version: "1.0".into(),
            icon: "puzzlepiece.extension",
            description: String::new(),
            enabled: true,
            pinned: false,
            incognito: false,
            user_scripts: false,
            user_scripts_available: false,
            site_access: None,
            permissions: Vec::new(),
            options_url: None,
            web_store_url: None,
            from_web_store: false,
            path: Some(path),
            errors: Vec::new(),
            may_modify: true,
        });
    }
    fn open_web_store(&self, _profile: &str) -> String {
        WEB_STORE_HOME.to_owned()
    }
}

/// One Web Store extension with options, and one unpacked extension with errors that is turned off. The ids are the
/// rows of `provider::EXTENSIONS`, so `RIA_OPEN=settings-extension` opens the first.
pub fn placeholder_extensions() -> Vec<InstalledExtension> {
    vec![
        InstalledExtension {
            id: "abc".into(),
            name: "Block ads".into(),
            version: "2.0.0".into(),
            icon: "puzzlepiece.extension",
            description: "Blocks ad requests on every site.".into(),
            enabled: true,
            pinned: true,
            incognito: false,
            user_scripts: false,
            user_scripts_available: true,
            site_access: Some(SiteAccess::AllSites),
            permissions: vec![
                "Read and change all your data on all websites".into(),
                "Block content on any page".into(),
            ],
            options_url: Some("chrome-extension://abc/options.html".into()),
            web_store_url: Some("https://chromewebstore.google.com/detail/abc".into()),
            from_web_store: true,
            path: None,
            errors: Vec::new(),
            may_modify: true,
        },
        InstalledExtension {
            id: "def".into(),
            name: "Dark mode".into(),
            version: "1.0.3".into(),
            icon: "puzzlepiece.extension",
            description: "A dark theme for every page.".into(),
            enabled: false,
            pinned: false,
            incognito: false,
            user_scripts: false,
            user_scripts_available: false,
            site_access: None,
            permissions: Vec::new(),
            options_url: None,
            web_store_url: None,
            from_web_store: false,
            path: Some("~/Developer/dark-mode".into()),
            errors: vec![
                "Manifest file is missing or unreadable.".into(),
                "Could not load the background script 'background.js'.".into(),
            ],
            may_modify: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_opens_its_web_store_page_and_other_text_opens_nothing() {
        let mut store = PlaceholderExtensions::default();
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
        let page = format!("https://chromewebstore.google.com/detail/{id}");
        let link = format!("https://chromewebstore.google.com/detail/ublock-origin/{id}");
        assert_eq!(store.add_from_link("p", &link), Some(page.clone()));
        assert_eq!(store.add_from_link("p", id), Some(page));
        assert_eq!(store.add_from_link("p", "not an extension"), None);
    }

    #[test]
    fn a_folder_adds_one_unpacked_row() {
        let mut store = PlaceholderExtensions::default();
        store.load_unpacked("p", Path::new("/tmp/my-ext"));
        store.load_unpacked("p", Path::new("/tmp/my-ext"));
        let added: Vec<_> = store
            .list("p")
            .into_iter()
            .filter(|x| x.name == "my-ext")
            .collect();
        assert_eq!(added.len(), 1);
        assert!(!added[0].from_web_store && added[0].enabled);
    }
}
