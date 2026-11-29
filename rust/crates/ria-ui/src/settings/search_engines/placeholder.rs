// Ria original, no Ardia source.

//! What the Search section and the Other search engines page read from stores that Ria does not have yet.
//!
//! - [`SearchEngineSource`] and [`placeholder_search_engines`]: `searchEngines`, `defaultSearchEngine` and
//!   `controllingSearchExtension` of state/settings/settings, `setSearchEngine`, `addCustomEngine`,
//!   `updateCustomEngine`, `removeCustomEngine` and `updateSettings` of state/settings/actions, and `setEnabled` of
//!   state/extensions/actions. The engine list, the check and the new engine are the real `ria_core::search::engines`
//!   code; only the lists live here. The flags and the default id are the in-memory settings of the Settings form,
//!   so `SettingToggle` and this page share one copy.
//! - [`placeholder_engines`]: one custom engine and one engine from an extension, beside the built-in engines.
//!
//! `RIA_SEARCH_STATE` seeds the placeholders once, for a proof render: a comma list of `light`, `dark`, `empty` (no
//! custom engine), `extension` (an extension controls the search engine), `section` (the route shows the Search
//! section) and `add-error` (the Add sheet shows a check error).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use ria_core::search::engines::{
    CustomSearchEngine, EngineInput, ExtensionSearchEngine, SearchEngine, all_engines,
    controlling_extension_engine, engine_by_id, extension_engine_id, make_custom_engine,
    validate_engine,
};
use ria_state::settings::SettingsAppearance;

use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};

/// Every value the Search section and the Other search engines page read, and each write they make.
pub trait SearchEngineSource {
    /// `searchEngines`: the built-in engines, the custom engines, then one engine per extension.
    fn engines(&self) -> Vec<SearchEngine>;
    /// `defaultSearchEngine(s).id`.
    fn default_id(&self) -> String;
    /// `controllingSearchExtension`: the extension engine that sets the default, if any.
    fn controlling_extension(&self) -> Option<ExtensionSearchEngine>;
    /// `searchSuggestions` and `commandBarHistory`.
    fn suggestions(&self) -> bool;
    fn history(&self) -> bool;
    /// `setSearchEngine`.
    fn set_default(&self, id: &str);
    /// `addCustomEngine`: the check's message, or the new engine is stored.
    fn add_custom(&self, input: &EngineInput) -> Result<(), String>;
    /// `updateCustomEngine`: the check's message, or the engine is changed.
    fn update_custom(&self, id: &str, input: &EngineInput) -> Result<(), String>;
    /// `removeCustomEngine`: a removed default falls back to Google.
    fn remove_custom(&self, id: &str);
    fn set_suggestions(&self, on: bool);
    fn set_history(&self, on: bool);
    /// `setEnabled(profile, extensionId, false)`: the extension and its engines go.
    fn disable_extension(&self, profile: &str, extension_id: &str);
}

/// The engine lists of the placeholder store.
pub struct Lists {
    pub custom: Vec<CustomSearchEngine>,
    pub extension: Vec<ExtensionSearchEngine>,
}

thread_local! {
    static SEEDED: Cell<bool> = const { Cell::new(false) };
    static SECTION: Cell<bool> = const { Cell::new(false) };
    static NEXT_ID: Cell<u32> = const { Cell::new(1) };
    static LISTS: RefCell<Lists> = RefCell::new(placeholder_engines());
    static INTERNED: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// One custom "Wikipedia" engine and one engine that an extension adds.
pub fn placeholder_engines() -> Lists {
    Lists {
        custom: vec![CustomSearchEngine {
            id: "engine-wikipedia".into(),
            name: "Wikipedia".into(),
            keyword: "w".into(),
            url: "https://en.wikipedia.org/w/index.php?search=%s".into(),
        }],
        extension: vec![ExtensionSearchEngine {
            profile: ria_state::profiles::DEFAULT_PROFILE_ID.into(),
            extension_id: "ecosia-search".into(),
            extension_name: "Ecosia".into(),
            name: "Ecosia".into(),
            keyword: "eco".into(),
            url: "https://www.ecosia.org/search?q=%s".into(),
            suggest_url: None,
            is_default: false,
        }],
    }
}

/// Apply `RIA_SEARCH_STATE` once.
fn seed_once() {
    if SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let state = std::env::var("RIA_SEARCH_STATE").unwrap_or_default();
    for token in state.split(',').map(str::trim) {
        match token {
            "dark" => update_placeholder_settings(|s| s.appearance = SettingsAppearance::Dark),
            "light" => update_placeholder_settings(|s| s.appearance = SettingsAppearance::Light),
            "empty" => LISTS.with(|l| l.borrow_mut().custom.clear()),
            "extension" => LISTS.with(|l| {
                for e in &mut l.borrow_mut().extension {
                    e.is_default = true;
                }
            }),
            "section" => SECTION.set(true),
            _ => {}
        }
    }
}

/// Whether `RIA_SEARCH_STATE` asks the route for the Search section.
pub fn seeded_section() -> bool {
    seed_once();
    SECTION.get()
}

/// Whether `RIA_SEARCH_STATE` asks for the Add sheet with a check error.
pub fn seeded_add_error() -> bool {
    std::env::var("RIA_SEARCH_STATE").is_ok_and(|s| s.split(',').any(|t| t.trim() == "add-error"))
}

/// The in-memory engine store.
pub struct PlaceholderSearchEngines;

impl PlaceholderSearchEngines {
    fn lists<R>(&self, read: impl FnOnce(&Lists) -> R) -> R {
        seed_once();
        LISTS.with(|l| read(&l.borrow()))
    }
    fn lists_mut<R>(&self, change: impl FnOnce(&mut Lists) -> R) -> R {
        seed_once();
        LISTS.with(|l| change(&mut l.borrow_mut()))
    }
}

impl SearchEngineSource for PlaceholderSearchEngines {
    fn engines(&self) -> Vec<SearchEngine> {
        self.lists(|l| all_engines(&l.custom, &l.extension))
    }
    fn default_id(&self) -> String {
        let chosen = match self.controlling_extension() {
            Some(c) => extension_engine_id(&c.extension_id),
            None => placeholder_settings().search_engine,
        };
        engine_by_id(&self.engines(), Some(&chosen)).id.clone()
    }
    fn controlling_extension(&self) -> Option<ExtensionSearchEngine> {
        self.lists(|l| controlling_extension_engine(&l.extension).cloned())
    }
    fn suggestions(&self) -> bool {
        placeholder_settings().search_suggestions
    }
    fn history(&self) -> bool {
        placeholder_settings().command_bar_history
    }
    fn set_default(&self, id: &str) {
        let id = id.to_owned();
        update_placeholder_settings(|s| s.search_engine = id);
    }
    fn add_custom(&self, input: &EngineInput) -> Result<(), String> {
        if let Some(message) = validate_engine(input, &self.engines(), None) {
            return Err(message);
        }
        let id = format!("engine-{}", NEXT_ID.replace(NEXT_ID.get() + 1));
        self.lists_mut(|l| l.custom.push(make_custom_engine(input, &id)));
        Ok(())
    }
    fn update_custom(&self, id: &str, input: &EngineInput) -> Result<(), String> {
        if let Some(message) = validate_engine(input, &self.engines(), Some(id)) {
            return Err(message);
        }
        self.lists_mut(|l| {
            if let Some(e) = l.custom.iter_mut().find(|e| e.id == id) {
                *e = make_custom_engine(input, id);
            }
        });
        Ok(())
    }
    fn remove_custom(&self, id: &str) {
        self.lists_mut(|l| l.custom.retain(|e| e.id != id));
        update_placeholder_settings(|s| {
            if s.search_engine == id {
                s.search_engine = "google".into();
            }
        });
    }
    fn set_suggestions(&self, on: bool) {
        update_placeholder_settings(|s| s.search_suggestions = on);
    }
    fn set_history(&self, on: bool) {
        update_placeholder_settings(|s| s.command_bar_history = on);
    }
    fn disable_extension(&self, profile: &str, extension_id: &str) {
        self.lists_mut(|l| {
            l.extension
                .retain(|e| !(e.profile == profile && e.extension_id == extension_id))
        });
    }
}

/// The engine store of the page.
pub fn placeholder_search_engines() -> PlaceholderSearchEngines {
    PlaceholderSearchEngines
}

/// `text` as a `&'static str`, leaked once for each distinct text.
// shortcut: leaks each distinct engine id and name once because the kit `PopUp` takes static option text; drop it when `PopUp` takes owned text.
pub fn intern(text: &str) -> &'static str {
    INTERNED.with(|set| {
        let mut set = set.borrow_mut();
        if let Some(known) = set.get(text) {
            return *known;
        }
        let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
        set.insert(leaked);
        leaked
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str, keyword: &str, url: &str) -> EngineInput {
        EngineInput {
            name: name.into(),
            keyword: keyword.into(),
            url: url.into(),
        }
    }

    #[test]
    fn add_checks_then_stores_and_remove_resets_the_default() {
        let src = placeholder_search_engines();
        assert_eq!(
            src.add_custom(&input("Docs", "d", "https://docs.rs/")),
            Err("The URL must contain %s where the search terms go.".into())
        );
        assert!(
            src.add_custom(&input("Docs", "W", "https://docs.rs/?q=%s"))
                .is_err()
        );
        assert_eq!(
            src.add_custom(&input(" Docs ", "D", "https://docs.rs/?q=%s")),
            Ok(())
        );
        let added = src
            .engines()
            .into_iter()
            .find(|e| e.name == "Docs")
            .unwrap();
        assert!(added.custom && added.keyword == "d");
        src.set_default(&added.id);
        assert_eq!(src.default_id(), added.id);
        src.remove_custom(&added.id);
        assert_eq!(src.default_id(), "google");
    }

    #[test]
    fn a_controlling_extension_sets_the_default_until_disabled() {
        let src = placeholder_search_engines();
        src.lists_mut(|l| l.extension[0].is_default = true);
        assert_eq!(src.default_id(), "extension:ecosia-search");
        src.disable_extension(ria_state::profiles::DEFAULT_PROFILE_ID, "ecosia-search");
        assert!(src.controlling_extension().is_none());
        assert!(src.engines().iter().all(|e| e.extension.is_none()));
    }
}
