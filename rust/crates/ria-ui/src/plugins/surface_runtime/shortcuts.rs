// Ported from ardia apps/browser/src/components/plugins/surfaceShortcuts.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The keyboard shortcuts of a plugin surface: the registrations of its action panels by depth and order, the
//! browser's own shortcuts first, and the hints that a button or a menu row shows.
//!
//! Changes from Ardia:
//! - The React context and `useId`/`useEffect` registration are [`ShortcutScope`], a value in the screen state:
//!   a panel registers when it opens and unregisters when it closes, by its own ID.
//! - `commandsHolding` reads the host assignments that the screen passes ([`HostShortcut`]), not the browser
//!   store. The placeholder of [`super::fixture`] gives them.
//! - `panelShortcuts` gives the shortcut of each action by its index, because a Rust map of node references has no
//!   identity key.
//! - `menuKeyOf` has no port: the menu is a Rune popover, and it shows the [`shortcut_hint`] text.

use ria_state::shared::plugin_protocol::PluginNode;
use ria_state::shared::plugin_shortcuts::{
    CommandFlag, PluginShortcut, PluginShortcutModifier, ShortcutBinding, ShortcutHandledKey,
    ShortcutKeyEvent, ShortcutRegistration, handled_keys_of, merge_shortcut_bindings,
    plugin_shortcut_key_char, plugin_shortcut_modifiers, plugin_shortcut_of, pressed_binding,
};
use rune::{Key, KeyEvent};

use super::nodes::prop;

/// `COMMAND_KEY` (keyNotation.ts:11): ⌘ is the command flag on macOS.
const COMMAND_KEY: CommandFlag = CommandFlag::MetaKey;
/// `FIRST_FUNCTION_KEY` (modifiers.ts:4): the character of F1.
const FIRST_FUNCTION_KEY: u32 = 0xf704;

/// A shortcut that a browser command holds (`Shortcut` of shortcuts.ts with the command ID).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostShortcut {
    pub command: String,
    pub key: String,
    pub modifiers: Vec<PluginShortcutModifier>,
}

/// `comboKey` (shortcuts.ts:61-64): the modifiers in order and the key in lower case.
fn combo(key: &str, modifiers: &[PluginShortcutModifier]) -> (String, [bool; 4]) {
    let shifted = key != key.to_lowercase();
    let has = |m| modifiers.contains(&m);
    use PluginShortcutModifier as M;
    (
        key.to_lowercase(),
        [
            has(M::Control),
            has(M::Option),
            has(M::Shift) || shifted,
            has(M::Command),
        ],
    )
}

/// `heldByArdia` (surfaceShortcuts.ts:45): whether a browser command holds the shortcut, so the plugin loses it.
pub fn held_by_ardia(s: &PluginShortcut, host: &[HostShortcut]) -> bool {
    let own = combo(&plugin_shortcut_key_char(s), &plugin_shortcut_modifiers(s));
    host.iter().any(|h| combo(&h.key, &h.modifiers) == own)
}

/// `bindingsOf` (pluginShortcuts.ts:137): the actions whose `shortcut` prop is a plugin shortcut.
pub fn bindings_of(actions: &[&PluginNode]) -> Vec<ShortcutBinding<PluginNode>> {
    actions
        .iter()
        .filter_map(|a| {
            plugin_shortcut_of(prop(a, "shortcut")).map(|shortcut| ShortcutBinding {
                shortcut,
                action: (*a).clone(),
            })
        })
        .collect()
}

/// `SurfaceShortcutScope` (SurfaceActions.tsx:37-75): the registrations of a surface and the bindings that win.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShortcutScope {
    registrations: Vec<(String, ShortcutRegistration<PluginNode>)>,
    next_seq: i64,
    bindings: Vec<ShortcutBinding<PluginNode>>,
}

impl ShortcutScope {
    /// `register` (SurfaceActions.tsx:44-54): `None` removes the panel `id`. A panel keeps the sequence number of
    /// its first registration; a new panel with no bindings registers nothing.
    pub fn register(
        &mut self,
        id: &str,
        depth: i64,
        list: Option<Vec<ShortcutBinding<PluginNode>>>,
        host: &[HostShortcut],
    ) {
        let known = self.registrations.iter().position(|(k, _)| k == id);
        match (list, known) {
            (None, None) => return,
            (None, Some(at)) => {
                self.registrations.remove(at);
            }
            (Some(list), None) if list.is_empty() => return,
            (Some(bindings), Some(at)) => {
                let seq = self.registrations[at].1.seq;
                self.registrations[at].1 = ShortcutRegistration {
                    depth,
                    seq,
                    bindings,
                };
            }
            (Some(bindings), None) => {
                let seq = self.next_seq;
                self.next_seq += 1;
                self.registrations.push((
                    id.to_owned(),
                    ShortcutRegistration {
                        depth,
                        seq,
                        bindings,
                    },
                ));
            }
        }
        self.merge(host);
    }

    /// The effect on `assignments` (SurfaceActions.tsx:67-69): the bindings again, after the browser's shortcuts
    /// change.
    pub fn reassign(&mut self, host: &[HostShortcut]) {
        if !self.registrations.is_empty() {
            self.merge(host);
        }
    }

    fn merge(&mut self, host: &[HostShortcut]) {
        let registrations = self.registrations.iter().map(|(_, r)| r.clone());
        self.bindings = merge_shortcut_bindings(registrations, |s| held_by_ardia(s, host));
    }

    /// The bindings that win, in the order of their registrations.
    pub fn bindings(&self) -> &[ShortcutBinding<PluginNode>] {
        &self.bindings
    }

    /// `handledKeysOf` (SurfaceActions.tsx:70): the key events the surface takes from the window.
    pub fn keys(&self) -> Vec<ShortcutHandledKey> {
        handled_keys_of(&self.bindings, COMMAND_KEY)
    }

    /// `press` (SurfaceActions.tsx:55-64): the action of the winning binding that `e` presses, unless the browser
    /// holds its shortcut now.
    pub fn press(&self, e: &ShortcutKeyEvent, host: &[HostShortcut]) -> Option<&PluginNode> {
        let hit = pressed_binding(&self.bindings, e, COMMAND_KEY)?;
        (!held_by_ardia(&hit.shortcut, host)).then_some(&hit.action)
    }
}

/// `panelShortcuts` (surfaceShortcuts.ts:47-50): the shortcut that each action of one panel wins, by index.
pub fn panel_shortcuts(
    actions: &[&PluginNode],
    host: &[HostShortcut],
) -> Vec<Option<PluginShortcut>> {
    let bindings: Vec<ShortcutBinding<usize>> = actions
        .iter()
        .enumerate()
        .filter_map(|(index, a)| {
            plugin_shortcut_of(prop(a, "shortcut")).map(|shortcut| ShortcutBinding {
                shortcut,
                action: index,
            })
        })
        .collect();
    let merged = merge_shortcut_bindings(
        [ShortcutRegistration {
            depth: 0,
            seq: 0,
            bindings,
        }],
        |s| held_by_ardia(s, host),
    );
    let mut out = vec![None; actions.len()];
    for b in merged {
        out[b.action] = Some(b.shortcut);
    }
    out
}

/// `shortcutHint` (surfaceShortcuts.ts:52) through `formatMacShortcut` (macGlyphs.ts:41-46): `⌃⌥⇧⌘` in order,
/// then `Space`, `F<n>` or the key in upper case.
pub fn shortcut_hint(s: Option<&PluginShortcut>) -> Option<String> {
    let s = s?;
    let key = plugin_shortcut_key_char(s);
    let code = key.chars().next().map_or(0, u32::from);
    let name = match key.as_str() {
        " " => "Space".to_owned(),
        _ if (FIRST_FUNCTION_KEY..FIRST_FUNCTION_KEY + 35).contains(&code) => {
            format!("F{}", code - FIRST_FUNCTION_KEY + 1)
        }
        _ => key.to_uppercase(),
    };
    let glyphs: String = plugin_shortcut_modifiers(s)
        .into_iter()
        .map(|m| match m {
            PluginShortcutModifier::Control => '⌃',
            PluginShortcutModifier::Option => '⌥',
            PluginShortcutModifier::Shift => '⇧',
            PluginShortcutModifier::Command => '⌘',
        })
        .collect();
    Some(glyphs + &name)
}

/// The `ShortcutKeyEvent` of a Rune key: ⌘ chords arrive as `Key::Command`, F keys as `Key::Function`.
pub fn key_event_of(key: &KeyEvent) -> ShortcutKeyEvent {
    ShortcutKeyEvent {
        key: match &key.key {
            Key::Command(c) => Some(c.to_string()),
            Key::Function(n) => Some(format!("F{n}")),
            Key::Text(t) => Some(t.clone()),
            _ => None,
        },
        meta_key: key.mods.cmd,
        ctrl_key: key.mods.ctrl,
        alt_key: key.mods.alt,
        shift_key: key.mods.shift,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_core::identity::telemetry_wire::Json;

    fn action(title: &str, shortcut: &str) -> PluginNode {
        PluginNode {
            r#type: "Action".into(),
            key: None,
            props: vec![
                ("title".into(), Json::String(title.into())),
                ("shortcut".into(), Json::String(shortcut.into())),
            ],
            children: Vec::new(),
        }
    }

    fn cmd(key: &str, shift: bool) -> ShortcutKeyEvent {
        ShortcutKeyEvent {
            key: Some(key.into()),
            meta_key: true,
            shift_key: shift,
            ..ShortcutKeyEvent::default()
        }
    }

    fn title(node: Option<&PluginNode>) -> Option<String> {
        super::super::nodes::str_(prop(node?, "title"))
    }

    #[test]
    fn shallow_and_early_registrations_win_and_the_host_goes_first() {
        let host = vec![HostShortcut {
            command: "bookmark".into(),
            key: "d".into(),
            modifiers: vec![PluginShortcutModifier::Command],
        }];
        let root = [action("Open", "cmd+o"), action("Bookmark", "cmd+d")];
        let form = [action("Open Folder", "cmd+o"), action("Save", "cmd+s")];
        let detail = [
            action("Copy Title", "cmd+o"),
            action("Share", "cmd+shift+s"),
        ];
        let refs = |a: &[PluginNode]| bindings_of(&a.iter().collect::<Vec<_>>());
        let mut scope = ShortcutScope::default();
        scope.register("detail", 1, Some(refs(&detail)), &host);
        scope.register("root", 0, Some(refs(&root)), &host);
        scope.register("form", 0, Some(refs(&form)), &host);
        let titles: Vec<String> = scope
            .bindings()
            .iter()
            .map(|b| title(Some(&b.action)).unwrap())
            .collect();
        // Depth 0 first; at depth 0 the root registered before the form; the host holds ⌘D.
        assert_eq!(titles, ["Open", "Save", "Share"]);
        assert_eq!(
            title(scope.press(&cmd("O", false), &host)).as_deref(),
            Some("Open")
        );
        assert_eq!(
            title(scope.press(&cmd("s", true), &host)).as_deref(),
            Some("Share")
        );
        assert_eq!(scope.press(&cmd("d", false), &host), None);
        // A re-register keeps the first sequence number: the root still wins ⌘O over the form.
        scope.register("root", 0, Some(refs(&root)), &host);
        assert_eq!(
            title(scope.press(&cmd("o", false), &host)).as_deref(),
            Some("Open")
        );
        // The root closes: the form wins ⌘O now.
        scope.register("root", 0, None, &host);
        assert_eq!(
            title(scope.press(&cmd("o", false), &host)).as_deref(),
            Some("Open Folder")
        );
        // The host takes ⌘S: the binding goes after the reassignment.
        let mut host = host;
        host.push(HostShortcut {
            command: "save".into(),
            key: "s".into(),
            modifiers: vec![PluginShortcutModifier::Command],
        });
        scope.reassign(&host);
        assert_eq!(scope.press(&cmd("s", false), &host), None);
        assert_eq!(scope.keys().len(), 2 + 2, "⌘O and ⇧⌘S, each in two cases");
    }

    #[test]
    fn panel_hints_show_only_winners() {
        let host = vec![HostShortcut {
            command: "reload".into(),
            key: "r".into(),
            modifiers: vec![PluginShortcutModifier::Command],
        }];
        let actions = [
            action("A", "cmd+shift+c"),
            action("B", "cmd+shift+c"),
            action("C", "cmd+r"),
            action("D", "cmd+q"),
            action("E", "ctrl+opt+cmd+f5"),
            action("F", "cmd+space"),
        ];
        let refs: Vec<&PluginNode> = actions.iter().collect();
        let hints: Vec<Option<String>> = panel_shortcuts(&refs, &host)
            .iter()
            .map(|s| shortcut_hint(s.as_ref()))
            .collect();
        assert_eq!(
            hints,
            [
                Some("⇧⌘C".to_owned()),
                None,
                None,
                None,
                Some("⌃⌥⌘F5".to_owned()),
                None
            ]
        );
    }
}
