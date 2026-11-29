// Ria original, no Ardia source.

//! What the Shortcuts pane reads from stores that Ria does not have yet. Each item names the Ardia source that
//! replaces it.
//!
//! - [`ShortcutSource`] and [`placeholder_shortcuts`]: `shortcutItems` of state/settings/paneData, and
//!   `resolvedShortcuts`, `recordShortcut` and `useCtrlTabChoice` of state/commands/commandShortcuts.
//! - [`placeholder_shortcut_items`]: the commands that the native menu bar reports (`menuShortcuts`): menu commands
//!   across File, Edit, View and Tabs, one fixed command, one conflict pair, one command with a mouse button and two
//!   extension commands.
//! - [`overrides`], [`mouse_overrides`], [`set_shortcut_override`], [`set_mouse_shortcut`] and
//!   [`reset_all_shortcuts`]: `settings.shortcuts`, `settings.mouseShortcuts`, `setShortcutOverride`,
//!   `setMouseShortcut` and `updateSettings` of state/settings. They read and write the in-memory settings of the
//!   Settings form, so the Clicks toggles and these overrides share one copy.
//!
//! `RIA_SHORTCUTS_STATE` seeds the pane once, for a proof render: a comma list of `recording`, `key-search`,
//! `customized`, `conflicts` and `query=<text>`.

use std::cell::Cell;

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{Key, KeyEvent, TextEdit};

use super::{Filter, ShortcutsUi};
use crate::commands::key_notation::{
    FIRST_FUNCTION_KEY, Modifier, Shortcut, parse_shortcut, stored,
};
use crate::commands::shortcuts::{self, Resolved};
use crate::commands::source::Overrides;
use crate::settings::appearance::placeholder::{CtrlTabChoice, placeholder_ctrl_tab_choice};
use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};

/// `MenuShortcut` (platform/commands): a command the menu bar offers, with its default key in glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuShortcut {
    pub id: &'static str,
    pub title: &'static str,
    /// The top menu first, then the submenus.
    pub path: &'static [&'static str],
    /// The default key in glyphs; empty for none.
    pub keys: &'static str,
    pub remappable: bool,
    pub mouse_bindable: bool,
}

/// What the pane reads about commands and keys.
pub trait ShortcutSource {
    /// `shortcutItems`: the commands, in menu order.
    fn items(&self) -> Vec<MenuShortcut>;
    /// `resolvedShortcuts`: bindings, defaults, mouse buttons and conflicts under the current overrides.
    fn resolved(&self) -> Resolved;
    /// `recordShortcut`: the combo of a key pressed while a field records; `None` cancels.
    fn record(&self, key: &KeyEvent) -> Option<Shortcut>;
    /// `useCtrlTabChoice`.
    fn ctrl_tab_choice(&self) -> CtrlTabChoice;
}

/// The placeholder commands over the in-memory settings.
pub struct PlaceholderShortcuts;

/// The commands of [`placeholder_shortcut_items`].
const ITEMS: &[MenuShortcut] = &[
    item("newTab", "New Tab", &["File"], "⌘T"),
    item("newWindow", "New Window", &["File"], "⌘N"),
    item("reopenClosedTab", "Reopen Closed Tab", &["File"], "⇧⌘T"),
    item("savePage", "Save Page As…", &["File"], "⌘S"),
    item("closeTab", "Close Tab", &["File"], "⌘W"),
    MenuShortcut {
        remappable: false,
        ..item("system:Copy", "Copy", &["Edit"], "⌘C")
    },
    item("copyUrl", "Copy URL", &["Edit"], "⇧⌘C"),
    item("find", "Find…", &["Edit", "Find"], "⌘F"),
    item("findNext", "Find Next", &["Edit", "Find"], "⌘G"),
    item("toggleSidebar", "Toggle Sidebar", &["View"], "⌘S"),
    item("reload", "Reload Page", &["View"], "⌘R"),
    MenuShortcut {
        mouse_bindable: true,
        ..item("back", "Back", &["View", "History"], "⌘[")
    },
    item("actualSize", "Actual Size", &["View", "Zoom"], "⌘0"),
    item("nextTab", "Select Next Tab", &["Tabs"], "⌃⇥"),
    item("previousTab", "Select Previous Tab", &["Tabs"], "⌃⇧⇥"),
    item("duplicateTab", "Duplicate Tab", &["Tabs"], ""),
    item("pinTab", "Pin Tab", &["Tabs"], "⌘D"),
    item(
        "openExtension:grammarly",
        "Activate Grammarly",
        &["Extensions", "Grammarly"],
        "⌥G",
    ),
    item(
        "openExtension:1password",
        "Open 1Password",
        &["Extensions", "1Password"],
        "⇧⌘X",
    ),
];

const fn item(
    id: &'static str,
    title: &'static str,
    path: &'static [&'static str],
    keys: &'static str,
) -> MenuShortcut {
    MenuShortcut {
        id,
        title,
        path,
        keys,
        remappable: true,
        mouse_bindable: false,
    }
}

/// The commands that the native menu bar reports, until Ria's menu bar reports its own.
pub fn placeholder_shortcut_items() -> &'static [MenuShortcut] {
    ITEMS
}

/// The command with `id`.
pub fn item_by_id(id: &str) -> Option<MenuShortcut> {
    ITEMS.iter().find(|item| item.id == id).copied()
}

/// The placeholder source.
pub fn placeholder_shortcuts() -> PlaceholderShortcuts {
    PlaceholderShortcuts
}

impl ShortcutSource for PlaceholderShortcuts {
    fn items(&self) -> Vec<MenuShortcut> {
        seed_settings_once();
        ITEMS.to_vec()
    }

    fn resolved(&self) -> Resolved {
        seed_settings_once();
        let sources: Vec<shortcuts::ShortcutSource> = ITEMS
            .iter()
            .map(|item| shortcuts::ShortcutSource {
                id: item.id.to_owned(),
                keys: (!item.keys.is_empty())
                    .then(|| parse_shortcut(item.keys))
                    .into_iter()
                    .collect(),
                fixed: !item.remappable,
            })
            .collect();
        let mouse = if PLATFORM_FEATURES.mouse_shortcuts {
            mouse_overrides()
        } else {
            Overrides::new()
        };
        shortcuts::resolve(&sources, &overrides(), &mouse)
    }

    fn record(&self, key: &KeyEvent) -> Option<Shortcut> {
        recorded_combo(key)
    }

    fn ctrl_tab_choice(&self) -> CtrlTabChoice {
        placeholder_ctrl_tab_choice()
    }
}

/// The keys that `NSEvent` names with a control or private-use character.
const NAMED_KEYS: [(Key, &str); 12] = [
    (Key::Tab, "\t"),
    (Key::Enter, "\r"),
    (Key::Backspace, "\u{7f}"),
    (Key::Delete, "\u{f728}"),
    (Key::Up, "\u{f700}"),
    (Key::Down, "\u{f701}"),
    (Key::Left, "\u{f702}"),
    (Key::Right, "\u{f703}"),
    (Key::Home, "\u{f729}"),
    (Key::End, "\u{f72b}"),
    (Key::PageUp, "\u{f72c}"),
    (Key::PageDown, "\u{f72d}"),
];

/// The key of an event as `NSEvent` gives it, or `None` for a key that no shortcut takes.
fn key_name(key: &Key) -> Option<String> {
    match key {
        Key::Text(text) => Some(text.clone()),
        Key::Command(c) => Some(c.to_string()),
        Key::Function(n @ 1..=20) => {
            char::from_u32(FIRST_FUNCTION_KEY + u32::from(*n) - 1).map(String::from)
        }
        _ => NAMED_KEYS
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, name)| (*name).to_owned()),
    }
}

/// The combo of a key event, in the notation of `NSEvent` (`storedShortcut`). Escape and lone modifiers give none.
pub fn recorded_combo(event: &KeyEvent) -> Option<Shortcut> {
    let key = key_name(&event.key)?;
    let m = event.mods;
    let shifted = key.chars().count() == 1 && key != key.to_lowercase();
    let modifiers = [
        // Off macOS, Ctrl arrives as `cmd` with `ctrl` (rune Mods): it is the primary modifier, ⌘.
        (m.ctrl && cfg!(target_os = "macos"), Modifier::Control),
        (m.alt, Modifier::Option),
        (m.shift || shifted, Modifier::Shift),
        (m.cmd, Modifier::Command),
    ]
    .into_iter()
    .filter_map(|(held, modifier)| held.then_some(modifier));
    Some(Shortcut::new(key.to_lowercase(), modifiers))
}

/// `settings.shortcuts`.
pub fn overrides() -> Overrides {
    placeholder_settings().shortcuts.into_iter().collect()
}

/// `settings.mouseShortcuts`.
pub fn mouse_overrides() -> Overrides {
    placeholder_settings().mouse_shortcuts.into_iter().collect()
}

/// `setShortcutOverride`: `None` removes the override; an empty combo clears the command's keys.
pub fn set_shortcut_override(id: &str, combo: Option<&Shortcut>) {
    update_placeholder_settings(|s| match combo {
        Some(combo) if combo.key.is_empty() => {
            s.shortcuts.insert(id.to_owned(), Vec::new());
        }
        Some(combo) => {
            s.shortcuts.insert(id.to_owned(), stored(combo));
        }
        None => {
            s.shortcuts.remove(id);
        }
    });
}

/// `setMouseShortcut`: `None` removes the command's mouse button.
pub fn set_mouse_shortcut(id: &str, combo: Option<&Shortcut>) {
    update_placeholder_settings(|s| match combo {
        Some(combo) => {
            s.mouse_shortcuts.insert(id.to_owned(), stored(combo));
        }
        None => {
            s.mouse_shortcuts.remove(id);
        }
    });
}

/// "Reset All Shortcuts" (Shortcuts.tsx:177): the mouse buttons go too where the platform has them.
pub fn reset_all_shortcuts() {
    update_placeholder_settings(|s| {
        s.shortcuts.clear();
        if PLATFORM_FEATURES.mouse_shortcuts {
            s.mouse_shortcuts.clear();
        }
    });
}

thread_local! {
    static SETTINGS_SEEDED: Cell<bool> = const { Cell::new(false) };
    static UI_SEEDED: Cell<bool> = const { Cell::new(false) };
}

/// The mouse button of Back, so the mouse field shows from the start.
fn seed_settings_once() {
    if SETTINGS_SEEDED.with(|s| s.replace(true)) {
        return;
    }
    update_placeholder_settings(|s| {
        s.mouse_shortcuts
            .entry("back".to_owned())
            .or_insert_with(|| vec!["mouse:4".to_owned()]);
    });
}

/// Apply `RIA_SHORTCUTS_STATE` once, on the first mount.
pub fn seed_shortcuts_ui(ui: &mut ShortcutsUi) {
    if UI_SEEDED.with(|s| s.replace(true)) {
        return;
    }
    let state = std::env::var("RIA_SHORTCUTS_STATE").unwrap_or_default();
    for token in state.split(',').map(str::trim) {
        match token {
            "recording" => ui.recording = Some("newTab".to_owned()),
            "key-search" => ui.key_searching = true,
            "customized" => ui.filter = Filter::Customized,
            "conflicts" => ui.filter = Filter::Conflicts,
            _ => {
                if let Some(query) = token.strip_prefix("query=") {
                    ui.query = TextEdit::new(query);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    #[test]
    fn the_placeholder_has_a_conflict_pair_a_fixed_command_and_a_mouse_button() {
        let resolved = placeholder_shortcuts().resolved();
        assert_eq!(resolved.conflicts_of("savePage"), ["toggleSidebar"]);
        assert_eq!(
            resolved.mouse.get("back").map(|b| b.key.as_str()),
            Some("mouse:4")
        );
        set_shortcut_override("system:Copy", Some(&parse_shortcut("⌘K")));
        let resolved = placeholder_shortcuts().resolved();
        assert_eq!(resolved.keys_of("system:Copy"), [parse_shortcut("⌘C")]);
    }

    #[test]
    fn a_key_event_records_as_its_glyph_combo() {
        let event = |key: Key, mods: Mods| KeyEvent { key, mods };
        let cmd_shift = Mods {
            cmd: true,
            shift: true,
            ..Mods::default()
        };
        assert_eq!(
            recorded_combo(&event(Key::Command('t'), cmd_shift)),
            Some(parse_shortcut("⇧⌘T"))
        );
        assert_eq!(recorded_combo(&event(Key::Escape, Mods::default())), None);
        assert_eq!(
            recorded_combo(&event(Key::Function(5), Mods::default())),
            Some(parse_shortcut("F5"))
        );
    }
}
