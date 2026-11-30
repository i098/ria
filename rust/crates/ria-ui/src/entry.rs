// Ria original, no Ardia source.

//! The entry table: the one place that maps an Ardia menu item, shortcut or button to a [`Route`] or a tab action.
//!
//! Issue `app-menu-shortcuts` (#249) fills the real table and the macOS menu. This module defines its types, the
//! parse of a macOS key chord, and the entries that the browser window needs today.

use crate::route::Route;

/// A command the user starts. A menu item, a shortcut and a button send the same id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Command {
    NewTab,
    Back,
    Forward,
    Reload,
    /// Open the command bar over the address field (Command-L, `focusCommandBar` of `commands.ts:169-176`).
    CommandBar,
    Find,
    Settings,
    Import,
    LittleArdia,
    KitGallery,
    IconPicker,
}

impl Command {
    /// The route the command opens. A tab action that is no screen opens the home route: the tab's page.
    pub fn route(self) -> Route {
        match self {
            Command::Find => Route::Find,
            Command::Settings => Route::Settings,
            Command::Import => Route::Import,
            Command::LittleArdia => Route::LittleArdia,
            Command::KitGallery => Route::KitGallery,
            Command::IconPicker => Route::IconPicker,
            Command::CommandBar => Route::CommandBar,
            Command::NewTab | Command::Back | Command::Forward | Command::Reload => Route::home(),
        }
    }

    /// Whether the host runs the command on the active tab, so it is no screen to show.
    pub fn is_tab_action(self) -> bool {
        self.route() == Route::home()
    }
}

/// A command and where the user finds it. The route it opens is [`Entry::route`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub command: Command,
    /// The menu title, as Ardia writes it.
    pub title: &'static str,
    /// The macOS key chord, as a user reads it: `"Cmd+,"`, `"Cmd+F"`. `None` for an entry without one.
    pub shortcut: Option<&'static str>,
    /// The title of the menu that lists the entry, such as `"View"` or `"Ria"`.
    pub menu: &'static str,
}

impl Entry {
    /// The route the command opens.
    pub fn route(&self) -> Route {
        self.command.route()
    }
}

/// The modifier keys of a chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub command: bool,
    pub shift: bool,
    pub option: bool,
    pub control: bool,
}

impl Modifiers {
    pub const COMMAND: Modifiers = Modifiers {
        command: true,
        shift: false,
        option: false,
        control: false,
    };
}

/// A key chord of an entry, as AppKit receives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub modifiers: Modifiers,
    pub key: char,
}

impl Chord {
    /// Parse a chord of the entry table: `"Cmd+T"`, `"Cmd+Shift+S"`, `"Cmd+,"`.
    pub fn parse(shortcut: &str) -> Option<Chord> {
        let mut modifiers = Modifiers::default();
        let mut key = None;
        for part in shortcut.split('+') {
            match part.to_ascii_lowercase().as_str() {
                "cmd" => modifiers.command = true,
                "shift" => modifiers.shift = true,
                "opt" => modifiers.option = true,
                "ctrl" => modifiers.control = true,
                _ => {
                    let mut chars = part.chars();
                    let c = chars.next()?;
                    if chars.next().is_some() || key.is_some() {
                        return None;
                    }
                    key = Some(c);
                }
            }
        }
        key.map(|key| Chord { modifiers, key })
    }
}

/// The menus of the main menu, in order. The macOS menu is built from them (`ria-host-mac` `launch/menu.rs`).
pub const MENUS: [&str; 5] = ["Ria", "File", "Edit", "View", "Go"];

/// The entries that the browser window needs today. A screen issue adds its entry here, or in #249.
pub fn table() -> Vec<Entry> {
    vec![
        Entry {
            command: Command::Settings,
            title: "Settings…",
            shortcut: Some("Cmd+,"),
            menu: "Ria",
        },
        Entry {
            command: Command::NewTab,
            title: "New Tab",
            shortcut: Some("Cmd+T"),
            menu: "File",
        },
        Entry {
            command: Command::CommandBar,
            title: "Open Command Bar",
            shortcut: Some("Cmd+L"),
            menu: "File",
        },
        Entry {
            command: Command::Import,
            title: "Import…",
            shortcut: None,
            menu: "File",
        },
        Entry {
            command: Command::LittleArdia,
            title: "New Little Ardia Window",
            shortcut: Some("Cmd+Opt+N"),
            menu: "File",
        },
        Entry {
            command: Command::Find,
            title: "Find…",
            shortcut: Some("Cmd+F"),
            menu: "Edit",
        },
        Entry {
            command: Command::KitGallery,
            title: "Kit Gallery",
            shortcut: None,
            menu: "View",
        },
        Entry {
            command: Command::IconPicker,
            title: "Change Icon…",
            shortcut: None,
            menu: "View",
        },
        Entry {
            command: Command::Back,
            title: "Back",
            shortcut: None,
            menu: "Go",
        },
        Entry {
            command: Command::Forward,
            title: "Forward",
            shortcut: None,
            menu: "Go",
        },
        Entry {
            command: Command::Reload,
            title: "Reload",
            shortcut: None,
            menu: "Go",
        },
    ]
}

/// The entries of one menu, in the order of the table.
pub fn entries_of(menu: &str) -> Vec<Entry> {
    table()
        .into_iter()
        .filter(|entry| entry.menu == menu)
        .collect()
}

/// The entry that a key chord starts: the entry whose chord it is, with no other modifier held.
pub fn entry_for_chord(chord: Chord) -> Option<Entry> {
    table()
        .into_iter()
        .find(|entry| entry.shortcut.and_then(Chord::parse) == Some(chord))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn chords_parse() {
        assert_eq!(
            Chord::parse("Cmd+T"),
            Some(Chord {
                modifiers: Modifiers::COMMAND,
                key: 'T'
            })
        );
        assert_eq!(
            Chord::parse("Cmd+Shift+S").map(|c| (c.modifiers.shift, c.key)),
            Some((true, 'S'))
        );
        assert_eq!(
            Chord::parse("Cmd+Opt+N").map(|c| c.modifiers.option),
            Some(true)
        );
        assert_eq!(Chord::parse("Cmd+,").map(|c| c.key), Some(','));
        assert!(Chord::parse("Cmd+TS").is_none(), "two key letters");
        assert!(Chord::parse("Cmd").is_none(), "no key");
        assert!(Chord::parse("").is_none());
    }

    #[test]
    fn every_entry_is_unique_and_in_a_menu() {
        let table = table();
        let commands: BTreeSet<_> = table.iter().map(|entry| entry.command).collect();
        assert_eq!(commands.len(), table.len(), "two entries share a command");
        let chords: BTreeSet<_> = table.iter().filter_map(|entry| entry.shortcut).collect();
        assert_eq!(
            chords.len(),
            table
                .iter()
                .filter(|entry| entry.shortcut.is_some())
                .count(),
            "two entries share a chord"
        );
        for entry in &table {
            assert!(MENUS.contains(&entry.menu), "{}", entry.title);
            assert!(
                entry
                    .shortcut
                    .is_none_or(|shortcut| Chord::parse(shortcut).is_some()),
                "{}",
                entry.title
            );
            assert_eq!(
                entry.command.is_tab_action(),
                entry.route() == Route::home(),
                "{}",
                entry.title
            );
        }
    }

    #[test]
    fn a_chord_finds_its_entry() {
        let route = |chord: &str| {
            entry_for_chord(Chord::parse(chord).unwrap())
                .as_ref()
                .map(Entry::route)
        };
        assert_eq!(route("Cmd+,"), Some(Route::Settings));
        assert_eq!(route("Cmd+F"), Some(Route::Find));
        // The home default: Command-T is a tab action, so it opens the tab's page. Command-L opens the command bar.
        assert_eq!(route("Cmd+T"), Some(Route::home()));
        assert_eq!(route("Cmd+L"), Some(Route::CommandBar));
        // A chord with an extra modifier is no entry.
        let extra = Chord {
            modifiers: Modifiers {
                command: true,
                shift: true,
                option: true,
                control: true,
            },
            key: 'T',
        };
        assert!(entry_for_chord(extra).is_none());
    }

    #[test]
    fn every_menu_lists_its_entries() {
        let count: usize = MENUS.iter().map(|menu| entries_of(menu).len()).sum();
        assert_eq!(
            count,
            table().len(),
            "an entry names a menu that is not in MENUS"
        );
        assert_eq!(entries_of("Ria")[0].title, "Settings…");
        assert_eq!(
            entries_of("Go")
                .iter()
                .map(|entry| entry.command)
                .collect::<Vec<_>>(),
            [Command::Back, Command::Forward, Command::Reload]
        );
    }
}
