// Ported from ardia apps/browser/src/state/settings/searchState.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The state of the Settings search: the query, the selection, the reveal and flash of a setting, and the
//! sections that a reveal or a preview opened.
//!
//! Changes from Ardia:
//! - The store is [`SearchUi`] in [`super::SettingsUi`], so every function takes the state it changes. The
//!   module-level `emptyNoted` flag is a field of it.
//! - `Date.now()` stamps are [`placeholder::stamp`]: a new number per reveal, focus and flash.
//! - A flash also flashes the anchor of the shared form (`settings::form::placeholder::flash_setting`), which the
//!   panes draw.
//! - `settingsSearchHost` is [`super::window`]'s close hook; it calls [`drop_settings_search`] with `Closed`.

use ria_state::telemetry::ConsentToken;

use super::SettingsUi;
use super::nav::settings_profile_for;
use super::placeholder::{
    self, SearchEvent, Via, note_settings_search, note_settings_search_reveal,
};
use crate::settings::index::{SettingId, SettingsPane};

/// A setting that the search can reveal (`Target`, searchState.ts:20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: SettingId,
    pub pane: SettingsPane,
    pub section: &'static str,
}

/// The Keyboard shortcuts row of the Shortcuts pane (`MENU_COMMANDS`, searchState.ts:22).
pub const MENU_COMMANDS: Target = Target {
    id: SettingId::ShortcutsMenuCommands,
    pane: SettingsPane::Shortcuts,
    section: "Keyboard",
};

/// A setting with the stamp of the event that named it (`{ id, at }`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamped {
    pub id: SettingId,
    pub at: u64,
}

/// `SearchUi` (searchState.ts:7-18).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchUi {
    pub query: String,
    pub selected: usize,
    pub keyboard_move: u64,
    pub focus_request: u64,
    pub reveal: Option<Stamped>,
    pub flash: Option<Stamped>,
    pub revealed_sections: Vec<String>,
    pub preview_section: Option<String>,
    pub previewing: bool,
    pub shortcuts_query: String,
    /// `emptyNoted` (searchState.ts:41): the empty result of this query batch is noted.
    pub empty_noted: bool,
}

/// Why a search drops (`why` of `dropSettingsSearch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropWhy {
    Dropped,
    Closed,
}

/// `settingsSectionKey` (searchState.ts:37).
pub fn settings_section_key(pane: SettingsPane, section: &str) -> String {
    format!("{pane:?}\u{0}{section}")
}

/// `sectionRevealed` (searchState.ts:39).
pub fn section_revealed(search: &SearchUi, key: &str) -> bool {
    search.revealed_sections.iter().any(|k| k == key)
        || search.preview_section.as_deref() == Some(key)
}

/// `setSettingsQuery` (searchState.ts:43-50).
pub fn set_settings_query(ui: &mut SettingsUi, query: &str) {
    let search = &mut ui.search;
    if search.query.trim().is_empty() && !query.trim().is_empty() {
        search.empty_noted = false;
        note_settings_search(SearchEvent::Started, placeholder::consent_token());
    }
    query.clone_into(&mut search.query);
    search.selected = 0;
    search.keyboard_move = 0;
    if query.trim().is_empty() {
        search.previewing = false;
    }
}

/// `dropSettingsSearch` (searchState.ts:52-55): the note only when there is a query, then an empty search.
pub fn drop_settings_search(ui: &mut SettingsUi, consent: Option<ConsentToken>, why: DropWhy) {
    let search = &mut ui.search;
    if !search.query.trim().is_empty() {
        let event = match why {
            DropWhy::Dropped => SearchEvent::Dropped,
            DropWhy::Closed => SearchEvent::Closed,
        };
        note_settings_search(event, consent);
    }
    search.query.clear();
    search.selected = 0;
    search.keyboard_move = 0;
    search.reveal = None;
    search.flash = None;
    search.preview_section = None;
    search.previewing = false;
    ui.field = rune::TextEdit::default();
}

/// `noteSettingsSearchEmpty` (searchState.ts:61-65): once per query batch.
pub fn note_settings_search_empty(ui: &mut SettingsUi) {
    if ui.search.empty_noted {
        return;
    }
    ui.search.empty_noted = true;
    note_settings_search(SearchEvent::Empty, placeholder::consent_token());
}

/// `noteSettingsKeySearch` (searchState.ts:69).
pub fn note_settings_key_search(consent: Option<ConsentToken>) {
    note_settings_search(SearchEvent::Keys, consent);
}

/// `focusSettingsSearch` (searchState.ts:76): ⌘F focuses the field and selects its query.
pub fn focus_settings_search(ui: &mut SettingsUi) {
    ui.search.focus_request = placeholder::stamp();
}

/// `moveSettingsSelection` (searchState.ts:80-81): one step, clamped to the `count` results.
pub fn move_settings_selection(ui: &mut SettingsUi, step: i32, count: usize) {
    let search = &mut ui.search;
    let next = search.selected as i64 + i64::from(step);
    search.selected = next.clamp(0, count.saturating_sub(1) as i64) as usize;
    search.keyboard_move += 1;
}

/// `selectSettingsResult` (searchState.ts:83).
pub fn select_settings_result(ui: &mut SettingsUi, index: usize) {
    ui.search.selected = index;
}

/// `clearSettingsReveal` (searchState.ts:85).
pub fn clear_settings_reveal(ui: &mut SettingsUi) {
    ui.search.reveal = None;
}

/// `revealSetting` (searchState.ts:87-90).
pub fn reveal_setting(ui: &mut SettingsUi, target: Target, via: Via, rank: usize, unshown: bool) {
    note_settings_search_reveal(via, rank, unshown);
    jump_to_setting(ui, target);
}

/// `jumpToSetting` (searchState.ts:92-98): the section opens, then the pane shows, with history unless a preview
/// already shows it.
pub fn jump_to_setting(ui: &mut SettingsUi, target: Target) {
    let key = settings_section_key(target.pane, target.section);
    if !ui.search.revealed_sections.contains(&key) {
        ui.search.revealed_sections.push(key);
    }
    if ui.search.previewing {
        show_without_history(ui, target.pane);
    } else {
        let profile = settings_profile_for(target.pane, &ui.nav.place);
        ui.nav.go_to(target.pane, profile, None);
    }
    ui.search.reveal = Some(Stamped {
        id: target.id,
        at: placeholder::stamp(),
    });
    ui.search.previewing = false;
}

/// `previewSetting` (searchState.ts:100-107).
pub fn preview_setting(ui: &mut SettingsUi, target: Target) {
    let search = &ui.search;
    if search.query.trim().is_empty() {
        return;
    }
    if search.reveal.is_some_and(|r| r.id == target.id)
        && search.previewing
        && ui.nav.place.pane == target.pane
    {
        return;
    }
    if search.previewing {
        show_without_history(ui, target.pane);
    } else {
        let profile = settings_profile_for(target.pane, &ui.nav.place);
        ui.nav.go_to(target.pane, profile, None);
    }
    let search = &mut ui.search;
    search.preview_section = Some(settings_section_key(target.pane, target.section));
    search.previewing = true;
    search.reveal = Some(Stamped {
        id: target.id,
        at: placeholder::stamp(),
    });
}

/// `showWithoutHistory` (searchState.ts:109-113).
fn show_without_history(ui: &mut SettingsUi, pane: SettingsPane) {
    let nav = &mut ui.nav;
    let profile_id = settings_profile_for(pane, &nav.place);
    if nav.place.pane != pane || nav.place.profile_id != profile_id || nav.place.detail.is_some() {
        nav.place.pane = pane;
        nav.place.profile_id = profile_id;
        nav.place.detail = None;
        nav.forward.clear();
    }
}

/// `flashSetting` (searchState.ts:115): the reveal ends and the anchor flashes.
pub fn flash_setting(ui: &mut SettingsUi, id: SettingId) {
    ui.search.reveal = None;
    ui.search.flash = Some(Stamped {
        id,
        at: placeholder::stamp(),
    });
    crate::settings::form::placeholder::flash_setting(id);
}

/// `setShortcutsQuery` (searchState.ts:117).
pub fn set_shortcuts_query(ui: &mut SettingsUi, query: &str) {
    query.clone_into(&mut ui.search.shortcuts_query);
}

/// `revealCommandKeys` (searchState.ts:119-123).
pub fn reveal_command_keys(ui: &mut SettingsUi, keys: &str, via: Via, rank: usize) {
    note_settings_search(SearchEvent::KeysOpened, placeholder::consent_token());
    set_shortcuts_query(ui, keys);
    reveal_setting(ui, MENU_COMMANDS, via, rank, false);
}

/// `previewCommandKeys` (searchState.ts:125-128).
pub fn preview_command_keys(ui: &mut SettingsUi, keys: &str) {
    set_shortcuts_query(ui, keys);
    preview_setting(ui, MENU_COMMANDS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::window::placeholder::take_notes;

    #[test]
    fn a_query_notes_started_once_and_a_drop_notes_only_with_a_query() {
        let mut ui = SettingsUi::default();
        take_notes();
        set_settings_query(&mut ui, "d");
        set_settings_query(&mut ui, "da");
        ui.search.selected = 3;
        set_settings_query(&mut ui, "dar");
        assert_eq!(ui.search.selected, 0);
        drop_settings_search(&mut ui, None, DropWhy::Closed);
        drop_settings_search(&mut ui, None, DropWhy::Dropped);
        assert_eq!(
            take_notes(),
            [SearchEvent::Started.name(), SearchEvent::Closed.name()]
        );
        assert_eq!(ui.search.query, "");
    }

    #[test]
    fn the_selection_clamps_to_the_results() {
        let mut ui = SettingsUi::default();
        move_settings_selection(&mut ui, -1, 3);
        assert_eq!(ui.search.selected, 0);
        move_settings_selection(&mut ui, 5, 3);
        assert_eq!(ui.search.selected, 2);
        move_settings_selection(&mut ui, 1, 0);
        assert_eq!(ui.search.selected, 0);
        assert_eq!(ui.search.keyboard_move, 3);
    }

    #[test]
    fn a_preview_replaces_the_place_and_a_reveal_after_it_adds_no_history() {
        let mut ui = SettingsUi::default();
        // Without a query nothing previews.
        preview_setting(&mut ui, MENU_COMMANDS);
        assert_eq!(ui.nav.place.pane, SettingsPane::General);
        set_settings_query(&mut ui, "keys");
        preview_command_keys(&mut ui, "⌘K");
        assert!(ui.search.previewing);
        assert_eq!(ui.search.shortcuts_query, "⌘K");
        assert_eq!(ui.nav.place.pane, SettingsPane::Shortcuts);
        assert_eq!(ui.nav.back.len(), 1);
        reveal_command_keys(&mut ui, "⌘K", Via::Keyboard, 0);
        assert!(!ui.search.previewing);
        assert_eq!(ui.nav.back.len(), 1);
        assert_eq!(
            ui.search.reveal.map(|r| r.id),
            Some(SettingId::ShortcutsMenuCommands)
        );
        assert!(section_revealed(
            &ui.search,
            &settings_section_key(SettingsPane::Shortcuts, "Keyboard")
        ));
        flash_setting(&mut ui, SettingId::ShortcutsMenuCommands);
        assert_eq!(ui.search.reveal, None);
        assert!(ui.search.flash.is_some());
    }
}
