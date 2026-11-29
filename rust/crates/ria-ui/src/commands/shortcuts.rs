// Ported from ardia apps/browser/src/state/commands/shortcuts.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports commandShortcuts.ts.

//! Resolve the shortcut of every item from its defaults and the user's overrides, and read hints, menu keys and
//! alternates from the result.
//!
//! Changes from Ardia:
//! - The resolved table is a value the caller keeps ([`Resolved`]), not a module cache keyed by the store; a
//!   change of the overrides or profiles is a new [`resolve_for`] call.
//! - Recording runs in the Settings entry through [`Recorder`]; the host captures the key and calls
//!   [`Recorder::finish`], in place of `recordShortcut` on the native bridge.
//! - The Ctrl-Tab presets (`ctrlTabKeys.ts`) belong to the Shortcuts settings screen; it reads [`Resolved`].

use std::collections::{BTreeMap, BTreeSet};

use super::catalog::{Cmd, shortcut_sources};
use super::key_notation::{
    ALTERNATE_MODIFIER, Modifier, Shortcut, combo_key, format_shortcut, is_mouse_key, stored,
    stored_shortcut,
};
use super::source::{Overrides, Snapshot};

/// `ShortcutSource` (`shortcuts.ts:10`): an item id and its default keys. A fixed source ignores overrides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutSource {
    pub id: String,
    pub keys: Vec<Shortcut>,
    pub fixed: bool,
}

/// `ResolvedShortcuts` (`shortcuts.ts:12-18`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    /// The keys of each item, primary first, in source order.
    pub bindings: Vec<(String, Vec<Shortcut>)>,
    /// The mouse button of each item that has one.
    pub mouse: BTreeMap<String, Shortcut>,
    defaults: BTreeMap<String, Vec<Shortcut>>,
    holders: BTreeMap<String, Vec<String>>,
}

impl Resolved {
    /// The keys of one item.
    pub fn keys_of(&self, id: &str) -> &[Shortcut] {
        self.bindings
            .iter()
            .find(|(held, _)| held == id)
            .map_or(&[], |(_, keys)| keys)
    }

    /// `defaultsOf`.
    pub fn defaults_of(&self, id: &str) -> &[Shortcut] {
        self.defaults.get(id).map_or(&[], Vec::as_slice)
    }

    /// `holdersOf`: every item that a chord starts, in source order.
    pub fn holders_of(&self, shortcut: &Shortcut) -> &[String] {
        self.holders
            .get(&combo_key(shortcut))
            .map_or(&[], Vec::as_slice)
    }

    /// `conflictsOf`: the other items that hold one of this item's keys or its mouse button.
    pub fn conflicts_of(&self, id: &str) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.keys_of(id)
            .iter()
            .chain(self.mouse.get(id))
            .flat_map(|key| self.holders_of(key))
            .filter(|other| *other != id && seen.insert((*other).clone()))
            .cloned()
            .collect()
    }

    /// `shortcutOf`: the primary key of an item.
    pub fn shortcut_of(&self, id: &str) -> Option<&Shortcut> {
        self.keys_of(id).first()
    }

    /// `shortcutHint`: the primary key in glyphs, for a control's tooltip or a menu row.
    pub fn hint(&self, id: &str) -> Option<String> {
        self.shortcut_of(id).map(format_shortcut)
    }

    /// `menuShortcut`: the key equivalent of a menu row. A key with Fn has none: AppKit cannot show it.
    pub fn menu_shortcut(&self, id: &str) -> Option<&Shortcut> {
        self.shortcut_of(id)
            .filter(|key| !key.has(Modifier::Function))
    }

    /// `commandAlternateOf`: the primary key with Command added, when Command is free on it. A row without a key
    /// gets a Command-only alternate.
    pub fn alternate_of(&self, id: &str) -> Option<Shortcut> {
        let primary = self.shortcut_of(id);
        let modifiers = primary.map(|p| p.modifiers.clone()).unwrap_or_default();
        if modifiers.contains(&ALTERNATE_MODIFIER) {
            return None;
        }
        let alternate = Shortcut::new(
            primary.map(|p| p.key.clone()).unwrap_or_default(),
            modifiers.into_iter().chain([ALTERNATE_MODIFIER]),
        );
        if !alternate.key.is_empty() && !self.holders_of(&alternate).is_empty() {
            return None;
        }
        Some(alternate)
    }
}

fn hold(holders: &mut BTreeMap<String, Vec<String>>, combo: String, id: &str) {
    holders.entry(combo).or_default().push(id.to_owned());
}

/// `resolveShortcuts` (`shortcuts.ts:69-102`).
///
/// An override replaces an item's keys; an empty override clears them. A default key that another item's override
/// took is dropped, unless the source is fixed. Each item keeps a key once. A mouse override binds when its item can
/// be rebound and its key is a mouse button.
pub fn resolve(
    sources: &[ShortcutSource],
    overrides: &Overrides,
    mouse_overrides: &Overrides,
) -> Resolved {
    let rebindable: BTreeSet<&str> = sources
        .iter()
        .filter(|s| !s.fixed)
        .map(|s| s.id.as_str())
        .collect();
    let taken: BTreeSet<String> = overrides
        .iter()
        .filter(|(id, stored)| {
            rebindable.contains(id.as_str()) && stored.first().is_some_and(|k| !k.is_empty())
        })
        .map(|(_, stored)| combo_key(&stored_shortcut(stored)))
        .collect();
    let mut resolved = Resolved::default();
    for source in sources {
        let stored = (!source.fixed).then(|| overrides.get(&source.id)).flatten();
        let candidates: Vec<Shortcut> = match stored {
            Some(stored) => vec![stored_shortcut(stored)],
            None => source
                .keys
                .iter()
                .filter(|k| source.fixed || !taken.contains(&combo_key(k)))
                .cloned()
                .collect(),
        };
        let mut seen = Vec::new();
        let keys: Vec<Shortcut> = candidates
            .into_iter()
            .filter(|k| {
                let combo = combo_key(k);
                let fresh = !k.key.is_empty() && !seen.contains(&combo);
                if fresh {
                    seen.push(combo);
                }
                fresh
            })
            .collect();
        for combo in seen {
            hold(&mut resolved.holders, combo, &source.id);
        }
        resolved.bindings.push((source.id.clone(), keys));
    }
    for (id, stored) in mouse_overrides {
        if !rebindable.contains(id.as_str()) || !stored.first().is_some_and(|k| is_mouse_key(k)) {
            continue;
        }
        let recorded = stored_shortcut(stored);
        let button = Shortcut::new(
            recorded.key,
            recorded
                .modifiers
                .into_iter()
                .filter(|m| *m != Modifier::Function),
        );
        hold(&mut resolved.holders, combo_key(&button), id);
        resolved.mouse.insert(id.clone(), button);
    }
    resolved.defaults = sources
        .iter()
        .map(|s| (s.id.clone(), s.keys.clone()))
        .collect();
    resolved
}

/// `MenuBar` (`commandShortcuts.ts:20`): the items the native menu offers, and the system items it cannot rebind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuBar {
    pub listed: BTreeSet<String>,
    pub fixed: Vec<ShortcutSource>,
}

/// `resolvedShortcuts` (`commandShortcuts.ts:37-47`): the catalog's sources, cut to the items the menu bar lists
/// when it has reported them, with its fixed system items added.
pub fn resolve_for(snapshot: &Snapshot, bar: Option<&MenuBar>) -> Resolved {
    let mouse = if snapshot.features.mouse_shortcuts {
        snapshot.mouse_shortcuts.clone()
    } else {
        Overrides::new()
    };
    let overridden: Vec<String> = snapshot
        .shortcuts
        .keys()
        .chain(mouse.keys())
        .cloned()
        .collect();
    let catalog = shortcut_sources(&snapshot.profile_ids(), &overridden);
    let sources = match bar {
        Some(bar) => catalog
            .into_iter()
            .filter(|s| bar.listed.contains(&s.id))
            .chain(bar.fixed.iter().cloned())
            .collect(),
        None => catalog,
    };
    resolve(&sources, &snapshot.shortcuts, &mouse)
}

/// `menuBarBindings` (`commandShortcuts.ts:87-100`): the stored keys of each rebindable item, and the Command
/// alternate of each profile switch row as its new-window row.
pub fn menu_bar_bindings(
    resolved: &Resolved,
    snapshot: &Snapshot,
    bar: Option<&MenuBar>,
) -> BTreeMap<String, Vec<Vec<String>>> {
    let fixed: BTreeSet<&str> = bar
        .map(|b| b.fixed.iter().map(|s| s.id.as_str()).collect())
        .unwrap_or_default();
    let mut bindings: BTreeMap<String, Vec<Vec<String>>> = resolved
        .bindings
        .iter()
        .filter(|(id, _)| !fixed.contains(id.as_str()))
        .map(|(id, keys)| (id.clone(), keys.iter().map(stored).collect()))
        .collect();
    for id in snapshot.profile_ids() {
        let alternate = resolved.alternate_of(&format!("switchProfile:{id}"));
        bindings.insert(
            format!("newWindow:{id}"),
            alternate.iter().map(stored).collect(),
        );
    }
    bindings
}

/// `menuBarMouseBindings` (`commandShortcuts.ts:104-113`): each mouse button whose first holder is the item.
pub fn menu_bar_mouse_bindings(resolved: &Resolved) -> BTreeMap<String, Vec<String>> {
    resolved
        .mouse
        .iter()
        .filter(|(id, button)| resolved.holders_of(button).first() == Some(id))
        .map(|(id, button)| (id.clone(), stored(button)))
        .collect()
}

/// `withShortcut` (`commandShortcuts.ts:115-117`): `Back (⌘[)`.
pub fn with_shortcut(title: &str, hint: Option<&str>) -> String {
    match hint {
        Some(hint) => format!("{title} ({hint})"),
        None => title.to_owned(),
    }
}

/// `NAV_HINTS` (`commandShortcuts.ts:196`): the toolbar controls that show their shortcut in the tooltip.
pub const NAV_HINTS: [Cmd; 3] = [Cmd::Back, Cmd::Forward, Cmd::Reload];

/// The Settings entry's recorder (`recordShortcut`, `cancelShortcutRecording`, `commandShortcuts.ts:15`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recorder {
    /// The item that waits for a key.
    pub recording: Option<String>,
}

impl Recorder {
    /// Wait for a key for `id`. A second start moves the recording.
    pub fn start(&mut self, id: &str) {
        self.recording = Some(id.to_owned());
    }

    /// Stop waiting; the overrides stay.
    pub fn cancel(&mut self) {
        self.recording = None;
    }

    /// Store the recorded key as the override of the item that waits, and stop. `None` stores an empty override,
    /// which clears the item's keys. Returns the item id, so the caller resolves again and refreshes the labels.
    pub fn finish(&mut self, overrides: &mut Overrides, key: Option<&Shortcut>) -> Option<String> {
        let id = self.recording.take()?;
        overrides.insert(id.clone(), key.map(stored).unwrap_or_default());
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::key_notation::parse_shortcut;

    fn src(id: &str, keys: &[&str], fixed: bool) -> ShortcutSource {
        ShortcutSource {
            id: id.into(),
            keys: keys.iter().map(|k| parse_shortcut(k)).collect(),
            fixed,
        }
    }

    fn overrides(rows: &[(&str, &[&str])]) -> Overrides {
        rows.iter()
            .map(|(id, keys)| (id.to_string(), keys.iter().map(|k| k.to_string()).collect()))
            .collect()
    }

    #[test]
    fn overrides_take_keys_from_defaults_but_not_from_fixed_items() {
        let sources = [
            src("newTab", &["⌘T"], false),
            src("reopenClosedTab", &["⇧⌘T"], false),
            src("system:Quit", &["⌘Q"], true),
            src("print", &["⌘P", "⌘P"], false),
        ];
        let resolved = resolve(
            &sources,
            &overrides(&[
                ("newTab", &["T", "command"]),
                ("system:Quit", &["x", "command"]),
                ("print", &[]),
            ]),
            &Overrides::new(),
        );
        // The override of newTab is ⇧⌘T, so reopenClosedTab loses its default.
        assert_eq!(resolved.keys_of("newTab"), [parse_shortcut("⇧⌘T")]);
        assert!(resolved.keys_of("reopenClosedTab").is_empty());
        // A fixed source keeps its key, and an empty override clears the item's keys.
        assert_eq!(resolved.keys_of("system:Quit"), [parse_shortcut("⌘Q")]);
        assert!(resolved.keys_of("print").is_empty());
        assert_eq!(
            resolved.defaults_of("reopenClosedTab"),
            [parse_shortcut("⇧⌘T")]
        );
        assert_eq!(resolved.holders_of(&parse_shortcut("⇧⌘T")), ["newTab"]);
    }

    #[test]
    fn an_override_takes_a_default_and_a_shared_key_conflicts() {
        let sources = [
            src("a", &["⌘K"], false),
            src("b", &["⌥⌘K"], false),
            src("system:Quit", &["⌘Q"], true),
            src("switchProfile:p", &["⌃1"], false),
            src("back", &["⌘["], false),
        ];
        // b takes ⌘K, so a loses its default and the two do not conflict. a takes ⌘Q, which the fixed Quit keeps.
        let resolved = resolve(
            &sources,
            &overrides(&[("b", &["k", "command"]), ("a", &["q", "command"])]),
            &overrides(&[("back", &["mouse:4"]), ("nope", &["mouse:5"])]),
        );
        assert_eq!(resolved.keys_of("a"), [parse_shortcut("⌘Q")]);
        assert!(resolved.conflicts_of("b").is_empty());
        assert_eq!(resolved.conflicts_of("a"), ["system:Quit"]);
        assert_eq!(resolved.conflicts_of("system:Quit"), ["a"]);
        assert_eq!(
            resolved.alternate_of("switchProfile:p"),
            Some(parse_shortcut("⌃⌘1"))
        );
        assert_eq!(resolved.alternate_of("a"), None, "Command is held already");
        assert_eq!(
            resolved.alternate_of("none").map(|s| s.key),
            Some(String::new())
        );
        assert_eq!(
            resolved.mouse.len(),
            1,
            "an unknown item gets no mouse button"
        );
        assert_eq!(menu_bar_mouse_bindings(&resolved)["back"], ["mouse:4"]);
        assert_eq!(
            with_shortcut("Back", resolved.hint("back").as_deref()),
            "Back (⌘[)"
        );
    }

    #[test]
    fn the_recorder_stores_and_cancels() {
        let mut recorder = Recorder::default();
        let mut stored = Overrides::new();
        assert_eq!(recorder.finish(&mut stored, None), None, "nothing records");
        recorder.start("newTab");
        recorder.cancel();
        assert_eq!(recorder.finish(&mut stored, None), None);
        recorder.start("newTab");
        let id = recorder.finish(&mut stored, Some(&parse_shortcut("⌥⌘Y")));
        assert_eq!(id.as_deref(), Some("newTab"));
        assert_eq!(stored["newTab"], ["y", "option", "command"]);
        let resolved = resolve(&[src("newTab", &["⌘T"], false)], &stored, &Overrides::new());
        assert_eq!(resolved.hint("newTab").as_deref(), Some("⌥⌘Y"));
    }
}
