// Ria original, no Ardia source.

//! What the Settings window reads from stores that Ria does not have yet. Each function names the Ardia source
//! that replaces it.
//!
//! - [`consent_token`], [`note_settings_search`], [`note_settings_search_reveal`], [`track_settings_section`] and
//!   [`warn_window_empty`]: state/telemetry (`choice.ts`, `usage.ts`, `track.ts`, `logs.ts`). They append a line to
//!   a log that a test reads with [`take_notes`].
//! - [`prepare_pane`] and [`pane_loaded`]: state/settings/paneData. A pane loads when it is prepared.
//! - [`placeholder_pane_body`]: the rows of each pane until the pane issues land, so the window draws its panes,
//!   and search reveals land on real anchors.
//! - [`plugin_title`]: state/plugins/hooks `usePluginTitle`, over the placeholder official catalogue.
//! - [`placeholder_menu_commands`]: state/commands/commandShortcuts `shortcutItems`, over the fixture menus.
//! - [`stamp`]: `Date.now()` of the stores, a new number per call.
//!
//! The window opener is the scaffold's `Ui::open` (`crate::host`), so this module has no opener of its own.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::LazyLock;

use ria_state::telemetry::ConsentToken;
use rune::{El, col};

use crate::commands::key_notation::Shortcut;
use crate::commands::main_menu::{Kind, MenuItem, main_menu};
use crate::commands::menu_state::menu_state;
use crate::commands::source::{CommandSource, Fixture};
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::placeholder::placeholder_official_catalogue;
use crate::settings::index::{PANES, SETTINGS, SettingsPane};
use crate::ui::theme::tokens::space;

thread_local! {
    static NOTES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static STAMP: Cell<u64> = const { Cell::new(0) };
    static PREPARED: RefCell<BTreeSet<(SettingsPane, Option<String>)>> = const { RefCell::new(BTreeSet::new()) };
}

/// `consentToken()` (state/telemetry/choice.ts): the consent of this install.
pub fn consent_token() -> Option<ConsentToken> {
    Some(ConsentToken::default())
}

/// A new stamp, larger than every one before it (`Date.now()`).
pub fn stamp() -> u64 {
    STAMP.with(|s| {
        s.set(s.get() + 1);
        s.get()
    })
}

fn note(line: String) {
    NOTES.with(|n| n.borrow_mut().push(line));
}

/// The lines noted so far, oldest first; the log empties.
pub fn take_notes() -> Vec<String> {
    NOTES.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

/// An event of `noteSettingsSearch` (state/telemetry/usage.ts:230).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchEvent {
    Started,
    Empty,
    Dropped,
    Closed,
    Keys,
    KeysOpened,
}

impl SearchEvent {
    /// The usage counter that the event bumps.
    pub fn name(self) -> &'static str {
        match self {
            SearchEvent::Started => "settingsSearches",
            SearchEvent::Empty => "settingsSearchesEmpty",
            SearchEvent::Dropped => "settingsSearchesDropped",
            SearchEvent::Closed => "settingsSearchesClosed",
            SearchEvent::Keys => "settingsSearchKeySearches",
            SearchEvent::KeysOpened => "settingsSearchKeyHitOpens",
        }
    }
}

/// How a search result was picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    Keyboard,
    Click,
}

/// `noteSettingsSearch` (usage.ts:230).
pub fn note_settings_search(event: SearchEvent, _consent: Option<ConsentToken>) {
    note(event.name().to_owned());
}

/// `noteSettingsSearchReveal` (usage.ts:229): the way, the rank and whether the setting was unshown.
pub fn note_settings_search_reveal(via: Via, rank: usize, unshown: bool) {
    note(
        match via {
            Via::Keyboard => "settingsSearchKeyboardReveals",
            Via::Click => "settingsSearchClickReveals",
        }
        .to_owned(),
    );
    note(
        match rank {
            0 => "settingsSearchTopPicks",
            1 | 2 => "settingsSearchTop3Picks",
            _ => "settingsSearchLowerPicks",
        }
        .to_owned(),
    );
    if unshown {
        note("settingsSearchUnshownReveals".to_owned());
    }
}

/// `trackSettingsSection` (state/telemetry/track.ts:46).
pub fn track_settings_section(pane: SettingsPane) {
    note(format!("settings_section_opened {pane:?}"));
}

/// `warnFor(consent, message)` (state/telemetry/logs.ts) for a window whose content is empty.
pub fn warn_window_empty(id: &str, message: &str, _consent: Option<ConsentToken>) {
    note(format!("warn [window] {id} {message}"));
}

/// `preparePane` (state/settings/paneData.ts).
pub fn prepare_pane(pane: SettingsPane, profile_id: Option<&str>) {
    PREPARED.with(|p| p.borrow_mut().insert((pane, profile_id.map(str::to_owned))));
}

/// `usePaneLoaded` (state/settings/paneData.ts): whether the data of the pane is ready.
pub fn pane_loaded(pane: SettingsPane, profile_id: Option<&str>) -> bool {
    PREPARED.with(|p| p.borrow().contains(&(pane, profile_id.map(str::to_owned))))
}

/// The rows of `pane` from the settings index: each section's header, then a group of its rows with their anchors.
/// The pane issues replace it with the real pane.
pub fn placeholder_pane_body<S: 'static>(pane: SettingsPane) -> El {
    let mut sections: Vec<&'static str> = Vec::new();
    for entry in SETTINGS.iter().filter(|e| e.pane == pane) {
        if !sections.contains(&entry.section) {
            sections.push(entry.section);
        }
    }
    col()
        .w_full()
        .gap(space::XL)
        .children(sections.into_iter().filter_map(|section| {
            let rows = SETTINGS
                .iter()
                .filter(|e| e.pane == pane && e.section == section)
                .map(|e| Row::<S>::new().anchor(e.id).build());
            let rows = group(None, rows)?;
            let header = SectionHeader::new().title(section).build::<S>();
            Some(col().w_full().gap(space::M).children(header).child(rows))
        }))
}

/// `usePluginTitle(name)` (state/plugins/hooks.ts): the title of an official plugin.
pub fn plugin_title(name: &str) -> Option<&'static str> {
    placeholder_official_catalogue()
        .iter()
        .find(|p| p.name == name)
        .map(|p| p.title)
}

/// A command with a key: its title, the menus above it, and the key it is bound to (`MenuShortcut`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuCommand {
    pub id: String,
    pub title: String,
    pub path: Vec<String>,
    pub keys: Shortcut,
}

/// `shortcutItems` (state/settings/paneData.ts) with their resolved bindings: every command of the fixture menus
/// that has a key.
pub fn placeholder_menu_commands() -> &'static [MenuCommand] {
    static COMMANDS: LazyLock<Vec<MenuCommand>> = LazyLock::new(|| {
        let menus = main_menu(&menu_state(&Fixture::default().snapshot(), None), "Ria");
        let mut out = Vec::new();
        for menu in &menus {
            walk(&menu.items, &mut vec![menu.title.clone()], &mut out);
        }
        out
    });
    &COMMANDS
}

fn walk(items: &[MenuItem], path: &mut Vec<String>, out: &mut Vec<MenuCommand>) {
    for item in items.iter().filter(|i| !i.hidden && !i.alternate) {
        match &item.kind {
            Kind::Submenu(children) => {
                path.push(item.title.clone());
                walk(children, path, out);
                path.pop();
            }
            Kind::Command { .. } | Kind::Standard(_) => {
                if let Some(keys) = &item.key
                    && !out
                        .iter()
                        .any(|c: &MenuCommand| c.title == item.title && c.keys == *keys)
                {
                    out.push(MenuCommand {
                        id: format!("{}:{}", path.join("/"), item.title),
                        title: item.title.clone(),
                        path: path.clone(),
                        keys: keys.clone(),
                    });
                }
            }
            _ => {}
        }
    }
}

/// The panes in sidebar order, for the prefetch.
pub fn every_pane() -> impl Iterator<Item = SettingsPane> {
    PANES.iter().map(|p| p.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pane_loads_once_prepared() {
        assert!(!pane_loaded(SettingsPane::Tabs, Some("p-1")));
        prepare_pane(SettingsPane::Tabs, Some("p-1"));
        assert!(pane_loaded(SettingsPane::Tabs, Some("p-1")));
        assert!(!pane_loaded(SettingsPane::Tabs, None));
    }

    #[test]
    fn the_fixture_menus_give_commands_with_keys() {
        let commands = placeholder_menu_commands();
        assert!(!commands.is_empty());
        assert!(
            commands
                .iter()
                .all(|c| !c.path.is_empty() && !c.keys.key.is_empty())
        );
    }
}
