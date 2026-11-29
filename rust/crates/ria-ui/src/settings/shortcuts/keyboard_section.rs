// Ported from ardia apps/browser/src/components/settings/panes/Shortcuts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `KeyboardSection` and `CtrlTabRow` (Shortcuts.tsx:59-219): the Ctrl-Tab row, the toolbar that searches and
//! filters the menu commands, a section per top menu and the extension commands.
//!
//! Changes from Ardia:
//! - Key search telemetry (Shortcuts.tsx:124-130) is left out (issue #279).
//! - "Edit…" opens `chrome://extensions/shortcuts` in a new tab through the host's tab actions.
//! - "Choose…" opens the Appearance pane and flashes its Ctrl-Tab setting, as a Settings search pick does.

use std::rc::Rc;
use std::time::{Duration, Instant};

use ria_state::commands::CtrlTabPreset;
use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{El, TextEdit, col};

use super::placeholder::{
    MenuShortcut, ShortcutSource, overrides, placeholder_shortcuts, reset_all_shortcuts,
    set_mouse_shortcut, set_shortcut_override,
};
use super::shortcut_field::{ShortcutField, shortcut_field};
use super::{Filter, ShortcutsUi};
use crate::commands::key_notation::{Shortcut, format_shortcut, parse_shortcut, same_shortcut};
use crate::commands::shortcuts::Resolved;
use crate::host::{Host, TabAction};
use crate::pages::layout::page_layout::matches_query;
use crate::route::Route;
use crate::settings::appearance::placeholder::CtrlTabChoice;
use crate::settings::form::placeholder::flash_setting;
use crate::settings::form::{Anchor, AnchorShape, Row, SectionHeader, group, setting_toggle};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit, PickOption, PopUp, Push, SearchField};
use crate::ui::primitives::{Content, Text, empty_state};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, use_theme};

/// `EXTENSION_ITEM` (Shortcuts.tsx:28).
const EXTENSION_ITEM: &str = "openExtension:";
/// `KEY_SEARCH_CANCEL_PRESS_MS` (Shortcuts.tsx:30).
const KEY_SEARCH_CANCEL_PRESS: Duration = Duration::from_millis(600);

/// `FILTERS` (Shortcuts.tsx:31-35).
const FILTERS: [(Filter, &str); 3] = [
    (Filter::All, "All Shortcuts"),
    (Filter::Customized, "Customized Shortcuts"),
    (Filter::Conflicts, "Conflicting Shortcuts"),
];

/// `parseCombo` (state/commands/comboQuery.ts) for glyph queries such as `⌘T`: a key with at least one modifier.
// shortcut: glyph notation only, as settings/window/search.rs; word combos ("cmd+t") match nothing until
// comboQuery.ts is ported.
pub fn parse_combo(query: &str) -> Option<Shortcut> {
    let text = query.trim();
    if text.is_empty() {
        return None;
    }
    let combo = parse_shortcut(text);
    (!combo.modifiers.is_empty() && combo.key.chars().count() == 1).then_some(combo)
}

/// `searchKeys` guard (Shortcuts.tsx:95): a key search starts no sooner than 600 ms after the last one ended, so the
/// press that ends one does not start the next.
pub fn may_start_key_search(ui: &ShortcutsUi, now: Instant) -> bool {
    ui.key_search_ended_at
        .is_none_or(|ended| now.duration_since(ended) >= KEY_SEARCH_CANCEL_PRESS)
}

/// The commands that the query and the filter show (Shortcuts.tsx:107-117).
pub fn shown_items(
    items: &[MenuShortcut],
    resolved: &Resolved,
    query: &str,
    filter: Filter,
) -> Vec<MenuShortcut> {
    let combo = parse_combo(query);
    let customized = overrides();
    let matches = |item: &MenuShortcut| match &combo {
        Some(combo) => resolved
            .keys_of(item.id)
            .iter()
            .any(|binding| !binding.key.is_empty() && same_shortcut(binding, combo)),
        None => {
            let path = item.path.join(" ");
            let keys = resolved
                .keys_of(item.id)
                .first()
                .map(format_shortcut)
                .unwrap_or_default();
            let mouse = resolved
                .mouse
                .get(item.id)
                .map(format_shortcut)
                .unwrap_or_default();
            matches_query(
                query,
                &[item.title, path.as_str(), keys.as_str(), mouse.as_str()],
            )
        }
    };
    items
        .iter()
        .filter(|item| matches(*item))
        .filter(|item| match filter {
            Filter::All => true,
            Filter::Customized => {
                customized.contains_key(item.id) || resolved.mouse.contains_key(item.id)
            }
            Filter::Conflicts => !conflicts_of(resolved, items, item).is_empty(),
        })
        .copied()
        .collect()
}

/// `conflictsOf` (Shortcuts.tsx:82): the other listed commands bound to this command's keys.
fn conflicts_of(
    resolved: &Resolved,
    items: &[MenuShortcut],
    item: &MenuShortcut,
) -> Vec<MenuShortcut> {
    resolved
        .conflicts_of(item.id)
        .iter()
        .filter_map(|id| items.iter().find(|i| i.id == id.as_str()).copied())
        .collect()
}

/// `KeyboardSection` (Shortcuts.tsx:59-204).
pub fn keyboard_section<S: Host>(state: &S) -> Vec<El> {
    let source = placeholder_shortcuts();
    let items = source.items();
    let resolved = source.resolved();
    let ui = &state.ui().shortcuts;
    let query = ui.query.text.clone();
    let combo = parse_combo(&query);
    let shown = shown_items(&items, &resolved, &query, ui.filter);
    let (extension_items, menu_items): (Vec<_>, Vec<_>) = shown
        .iter()
        .copied()
        .partition(|i| i.id.starts_with(EXTENSION_ITEM));
    let mut menus: Vec<&str> = Vec::new();
    for item in &menu_items {
        let menu = item.path.first().copied().unwrap_or("");
        if !menus.contains(&menu) {
            menus.push(menu);
        }
    }
    let row_of = |item: &MenuShortcut| item_row::<S>(item, &items, &resolved, ui);

    let mut parts: Vec<El> = SectionHeader::new()
        .title("Keyboard")
        .build::<S>()
        .into_iter()
        .collect();
    parts.push(
        col()
            .gap(space::XL)
            .children(group(None, [ctrl_tab_row::<S>(source.ctrl_tab_choice()), setting_toggle::<S>(SettingId::ShortcutsUndoReopensClosedTab, None)]))
            .children(toolbar::<S>(ui, overrides().len() + resolved.mouse.len()))
            .child(
                Text::new(if PLATFORM_FEATURES.mouse_shortcuts {
                    "To use a mouse button, click a shortcut, then press the middle button or a side button."
                } else {
                    "Mouse buttons as shortcuts work on Mac only for now."
                })
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .build(),
            ),
    );
    let empty = match &combo {
        Some(_) => shown.is_empty(),
        None => menu_items.is_empty(),
    };
    if empty {
        let (symbol, title) = match &combo {
            Some(combo) => (
                "keyboard",
                format!("No command uses {}", format_shortcut(combo)),
            ),
            None => ("magnifyingglass", "No matching commands".to_owned()),
        };
        parts.push(
            col()
                .mt(space::HUGE)
                .child(empty_state(symbol, &title, None)),
        );
    }
    for menu in menus {
        parts.extend(SectionHeader::new().title(menu).build::<S>());
        parts.extend(group(
            None,
            menu_items
                .iter()
                .filter(|i| i.path.first().copied().unwrap_or("") == menu)
                .map(row_of),
        ));
    }
    let edit = Push::new("Edit…").build(&use_theme(), |s: &mut S| {
        s.tab(TabAction::NewTab);
        s.tab(TabAction::Go("chrome://extensions/shortcuts".to_owned()));
    });
    parts.extend(
        group(
            None,
            std::iter::once(
                Row::<S>::new()
                    .anchor(SettingId::ShortcutsExtensionShortcuts)
                    .child(edit)
                    .build(),
            )
            .chain(extension_items.iter().map(row_of)),
        )
        .map(|g| col().mt(space::XXXL).child(g)),
    );
    parts
}

/// The toolbar row (Shortcuts.tsx:171-178): search, search by keys, filter and reset.
fn toolbar<S: Host>(ui: &ShortcutsUi, customized_count: usize) -> Option<El> {
    let theme = use_theme();
    let searching = ui.key_searching;
    // While a key search runs the field shows empty (Shortcuts.tsx:173).
    let empty = TextEdit::default();
    let field = SearchField::new(
        if searching { &empty } else { &ui.query },
        |s: &mut S| &mut s.ui_mut().shortcuts.query,
        if searching {
            "Type Shortcut"
        } else {
            "Search menu commands"
        },
    )
    .build(&theme);
    let keys = IconButton::new("keyboard")
        .size(IconSize::M)
        .active(searching)
        .tooltip("Search by Keys")
        .build(
            &theme,
            &Lit::new(false),
            |s: &mut S, _| toggle_key_search(&mut s.ui_mut().shortcuts, Instant::now()),
            None,
        );
    let current = FILTERS
        .iter()
        .find(|(f, _)| *f == ui.filter)
        .map_or("", |&(_, title)| title);
    let filter = PopUp::new(
        "shortcuts-filter",
        current,
        FILTERS
            .iter()
            .map(|&(_, title)| PickOption::new(title, title))
            .collect(),
    )
    .min_width(170.0)
    .build(&theme, |s: &mut S, picked| {
        if let Some(&(f, _)) = FILTERS.iter().find(|(_, title)| *title == picked) {
            s.ui_mut().shortcuts.filter = f;
        }
    });
    let reset = Push::new("Reset All Shortcuts")
        .disabled(customized_count == 0)
        .build(&theme, |_: &mut S| reset_all_shortcuts());
    Anchor::new(Some(SettingId::ShortcutsMenuCommands))
        .shape(AnchorShape::Row)
        .build::<S>(
            rune::row()
                .items_center()
                .gap(space::M)
                .child(col().grow(1.0).min_w(0.0).child(field))
                .child(keys)
                .child(filter)
                .child(reset),
        )
}

/// The press on "Search by Keys" (Shortcuts.tsx:175): a second press cancels the search that runs.
pub fn toggle_key_search(ui: &mut ShortcutsUi, now: Instant) {
    if ui.key_searching {
        ui.key_searching = false;
        ui.key_search_ended_at = Some(now);
    } else if may_start_key_search(ui, now) {
        ui.recording = None;
        ui.key_searching = true;
    }
}

/// `itemRow` (Shortcuts.tsx:132-161).
fn item_row<S: Host>(
    item: &MenuShortcut,
    items: &[MenuShortcut],
    resolved: &Resolved,
    ui: &ShortcutsUi,
) -> Option<El> {
    let others = conflicts_of(resolved, items, item);
    let description: Option<Content> = if !others.is_empty() {
        let lead = if others.len() == 1 {
            "This shortcut conflicts with another shortcut:"
        } else {
            "This shortcut conflicts with other shortcuts:"
        };
        let names: Vec<&str> = others.iter().map(|o| o.title).collect();
        Some(Content::Node(
            Text::new(format!("{lead} {}", names.join(", ")))
                .size(TypeSize::Caption)
                .tone(|r| r.warning)
                .build()
                .mt(space::XXS),
        ))
    } else if item.path.len() > 1 {
        Some(Content::Text(item.path[1..].join(" › ")))
    } else {
        None
    };
    let id = item.id;
    let mut row = Row::<S>::new().title(item.title);
    if let Some(description) = description {
        row = row.description(description);
    }
    if overrides().contains_key(id) {
        row = row.child(
            IconButton::new("arrow.uturn.backward")
                .size(IconSize::M)
                .tooltip("Reset to Default")
                .build(
                    &use_theme(),
                    &Lit::new(false),
                    move |_: &mut S, _| set_shortcut_override(id, None),
                    None,
                ),
        );
    }
    let has_default = !resolved.defaults_of(id).is_empty();
    row.child(shortcut_field(ShortcutField::<S> {
        id: id.to_owned(),
        combo: resolved
            .keys_of(id)
            .first()
            .cloned()
            .unwrap_or_else(|| Shortcut::new("", [])),
        mouse: resolved.mouse.get(id).cloned(),
        remappable: item.remappable,
        recording: ui.recording.as_deref() == Some(id),
        on_record: Rc::new(move |s: &mut S| {
            let ui = &mut s.ui_mut().shortcuts;
            ui.key_searching = false;
            ui.recording = Some(id.to_owned());
        }),
        on_clear: Rc::new(move |_: &mut S| {
            let empty = Shortcut::new("", []);
            set_shortcut_override(id, has_default.then_some(&empty));
        }),
        on_clear_mouse: Rc::new(move |_: &mut S| set_mouse_shortcut(id, None)),
    }))
    .build()
}

/// `CTRL_TAB_NOW` (Shortcuts.tsx:206-210).
fn ctrl_tab_now(choice: CtrlTabChoice) -> &'static str {
    match choice {
        CtrlTabChoice::Preset(CtrlTabPreset::Step) => "Steps through your tabs in order.",
        CtrlTabChoice::Preset(CtrlTabPreset::Switcher) => "Opens the recent tabs switcher.",
        CtrlTabChoice::Custom => "Set to your own shortcuts below.",
    }
}

/// `CtrlTabRow` (Shortcuts.tsx:212-219).
fn ctrl_tab_row<S: Host>(choice: CtrlTabChoice) -> Option<El> {
    let choose = Push::new("Choose…").build(&use_theme(), |s: &mut S| {
        flash_setting(SettingId::AppearanceCtrlTab);
        s.ui_mut().open(Route::SettingsAppearance);
    });
    Row::<S>::new()
        .title(setting(SettingId::AppearanceCtrlTab).title.clone())
        .description(ctrl_tab_now(choice))
        .child(choose)
        .build()
}

#[cfg(test)]
mod tests {
    use super::super::placeholder::placeholder_shortcut_items;
    use super::*;

    fn ids(items: &[MenuShortcut]) -> Vec<&'static str> {
        items.iter().map(|i| i.id).collect()
    }

    #[test]
    fn a_combo_query_matches_bindings_and_a_text_query_matches_title_path_and_keys() {
        let items = placeholder_shortcut_items();
        let resolved = placeholder_shortcuts().resolved();
        assert_eq!(
            ids(&shown_items(items, &resolved, "⇧⌘T", Filter::All)),
            ["reopenClosedTab"]
        );
        assert_eq!(
            ids(&shown_items(items, &resolved, "zoom", Filter::All)),
            ["actualSize"]
        );
        assert!(shown_items(items, &resolved, "⌃⌥⌘Q", Filter::All).is_empty());
    }

    #[test]
    fn the_conflicts_filter_shows_the_pair_that_shares_a_key() {
        let items = placeholder_shortcut_items();
        let resolved = placeholder_shortcuts().resolved();
        assert_eq!(
            ids(&shown_items(items, &resolved, "", Filter::Conflicts)),
            ["savePage", "toggleSidebar"]
        );
    }
}
