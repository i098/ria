// Ported from ardia apps/browser/src/state/commands/keyNotation.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports macGlyphs.ts, modifiers.ts and mouseButtons.ts.

//! The key notation of a shortcut: its modifiers, the Mac glyphs that a menu shows, and the mouse buttons.
//!
//! Changes from Ardia: the macOS notation is the only one, so `keyNotation.ts` re-exports nothing; the function
//! and navigation keys are the AppKit private-use characters (`U+F700` to `U+F8FF`), as `NSEvent` gives them.

/// A modifier key. The order of the variants is `MODIFIER_ORDER` (`modifiers.ts:3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    Control,
    Option,
    Shift,
    Command,
    Function,
}

impl Modifier {
    pub const ORDER: [Modifier; 5] = [
        Modifier::Control,
        Modifier::Option,
        Modifier::Shift,
        Modifier::Command,
        Modifier::Function,
    ];

    /// The stored name (`ShortcutModifier`).
    pub fn name(self) -> &'static str {
        match self {
            Modifier::Control => "control",
            Modifier::Option => "option",
            Modifier::Shift => "shift",
            Modifier::Command => "command",
            Modifier::Function => "function",
        }
    }

    /// `isModifier` (`modifiers.ts:7`).
    pub fn from_name(name: &str) -> Option<Modifier> {
        Modifier::ORDER.into_iter().find(|m| m.name() == name)
    }

    /// `MODIFIER_GLYPHS` (`macGlyphs.ts:5`).
    pub fn glyph(self) -> char {
        match self {
            Modifier::Control => '⌃',
            Modifier::Option => '⌥',
            Modifier::Shift => '⇧',
            Modifier::Command => '⌘',
            Modifier::Function => '🌐',
        }
    }
}

/// `ALTERNATE_MODIFIER` (`keyNotation.ts:5`): the modifier that turns a profile row into its new-window row.
pub const ALTERNATE_MODIFIER: Modifier = Modifier::Command;

/// `FIRST_FUNCTION_KEY` and `LAST_FUNCTION_KEY` (`modifiers.ts:4-5`): F1 to F20.
pub const FIRST_FUNCTION_KEY: u32 = 0xf704;
pub const LAST_FUNCTION_KEY: u32 = 0xf717;

/// A key and its modifiers, in [`Modifier::ORDER`] (`Shortcut`, `shortcuts.ts:9`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub key: String,
    pub modifiers: Vec<Modifier>,
}

impl Shortcut {
    pub fn new(key: impl Into<String>, modifiers: impl IntoIterator<Item = Modifier>) -> Shortcut {
        Shortcut {
            key: key.into(),
            modifiers: ordered(modifiers),
        }
    }

    pub fn has(&self, modifier: Modifier) -> bool {
        self.modifiers.contains(&modifier)
    }
}

/// `ordered` (`modifiers.ts:8`): the modifiers in [`Modifier::ORDER`], each once.
pub fn ordered(modifiers: impl IntoIterator<Item = Modifier>) -> Vec<Modifier> {
    let mut list: Vec<Modifier> = modifiers.into_iter().collect();
    list.sort();
    list.dedup();
    list
}

/// `KEY_GLYPHS` (`macGlyphs.ts:6-23`). `GLYPH_KEYS` is the same table read backwards; the first `⌫` row wins.
const KEY_GLYPHS: [(&str, &str); 16] = [
    ("\t", "⇥"),
    ("\r", "↩"),
    ("\u{3}", "⌤"),
    ("\u{8}", "⌫"),
    ("\u{7f}", "⌫"),
    ("\u{f728}", "⌦"),
    ("\u{1b}", "⎋"),
    (" ", "Space"),
    ("\u{f700}", "↑"),
    ("\u{f701}", "↓"),
    ("\u{f702}", "←"),
    ("\u{f703}", "→"),
    ("\u{f729}", "↖"),
    ("\u{f72b}", "↘"),
    ("\u{f72c}", "⇞"),
    ("\u{f72d}", "⇟"),
];

fn function_number(key: &str) -> Option<u32> {
    let mut chars = key.chars();
    let code = chars.next()? as u32;
    (chars.next().is_none() && (FIRST_FUNCTION_KEY..=LAST_FUNCTION_KEY).contains(&code))
        .then(|| code - FIRST_FUNCTION_KEY + 1)
}

/// `formatMacShortcut` (`macGlyphs.ts:43-48`): `⇧⌘T`, `⌃⇥`, `F12`.
pub fn format_keys(shortcut: &Shortcut) -> String {
    if shortcut.key.is_empty() {
        return String::new();
    }
    let name = KEY_GLYPHS
        .iter()
        .find(|(key, _)| *key == shortcut.key)
        .map(|(_, glyph)| (*glyph).to_owned())
        .or_else(|| function_number(&shortcut.key).map(|n| format!("F{n}")))
        .unwrap_or_else(|| shortcut.key.to_uppercase());
    let mut text: String = ordered(shortcut.modifiers.iter().copied())
        .into_iter()
        .map(Modifier::glyph)
        .collect();
    text.push_str(&name);
    text
}

/// `parseMacShortcut` (`macGlyphs.ts:50-62`): the reverse of [`format_keys`].
pub fn parse_shortcut(text: &str) -> Shortcut {
    let glyphs: Vec<char> = text.chars().collect();
    let mut modifiers = Vec::new();
    let mut i = 0;
    while i + 1 < glyphs.len() {
        let Some(modifier) = Modifier::ORDER.into_iter().find(|m| m.glyph() == glyphs[i]) else {
            break;
        };
        modifiers.push(modifier);
        i += 1;
    }
    let name: String = glyphs[i..].iter().collect();
    let function = name
        .strip_prefix('F')
        .filter(|n| (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<u32>().ok())
        .and_then(|n| char::from_u32(FIRST_FUNCTION_KEY + n - 1));
    let key = KEY_GLYPHS
        .iter()
        .find(|(_, glyph)| *glyph == name)
        .map(|(key, _)| (*key).to_owned())
        .or_else(|| function.map(String::from))
        .unwrap_or_else(|| name.to_lowercase());
    Shortcut::new(key, modifiers)
}

/// `MOUSE_BUTTONS` (`mouseButtons.ts:3-7`): the key of a mouse binding and its title.
pub const MOUSE_BUTTONS: [(&str, &str); 3] = [
    ("mouse:middle", "Middle Click"),
    ("mouse:4", "Mouse Button 4"),
    ("mouse:5", "Mouse Button 5"),
];

/// `isMouseKey` (`mouseButtons.ts:11`).
pub fn is_mouse_key(key: &str) -> bool {
    MOUSE_BUTTONS.iter().any(|(k, _)| *k == key)
}

/// `formatShortcut` (`shortcuts.ts:46-50`): a key shortcut in glyphs, a mouse shortcut with the button's title.
pub fn format_shortcut(shortcut: &Shortcut) -> String {
    let Some((_, title)) = MOUSE_BUTTONS.iter().find(|(k, _)| *k == shortcut.key) else {
        return format_keys(shortcut);
    };
    if shortcut.modifiers.is_empty() {
        return (*title).to_owned();
    }
    let glyphs: String = shortcut.modifiers.iter().map(|m| m.glyph()).collect();
    format!("{glyphs} {title}")
}

/// `LAYOUT_CODES_OF_FUNCTION_KEYS` (`shortcuts.ts:22-32`): the code a layout gives a navigation key with Fn held.
const LAYOUT_CODES: [(char, char); 9] = [
    ('\u{1c}', '\u{f702}'),
    ('\u{1d}', '\u{f703}'),
    ('\u{1e}', '\u{f700}'),
    ('\u{1f}', '\u{f701}'),
    ('\u{1}', '\u{f729}'),
    ('\u{4}', '\u{f72b}'),
    ('\u{b}', '\u{f72c}'),
    ('\u{c}', '\u{f72d}'),
    ('\u{7f}', '\u{f728}'),
];

/// `isNavigationOrFunctionKey` (`shortcuts.ts:34-37`).
pub fn is_navigation_or_function_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if ('\u{f700}'..='\u{f8ff}').contains(&c))
}

/// `storedShortcut` (`shortcuts.ts:54-60`): a recorded `[key, ...modifiers]` as a shortcut. A layout code with Fn
/// held becomes its navigation key, and a shifted letter becomes the lower letter with Shift.
pub fn stored_shortcut(raw: &[String]) -> Shortcut {
    let first = raw.first().map(String::as_str).unwrap_or("");
    let mut first_chars = first.chars();
    let layout = match (first_chars.next(), first_chars.next()) {
        (Some(c), None) => LAYOUT_CODES.iter().find(|(code, _)| *code == c),
        _ => None,
    };
    let function_held = raw.iter().skip(1).any(|m| m == "function");
    let (key, names): (String, Vec<&str>) = match layout {
        Some((_, nav)) if function_held => (
            nav.to_string(),
            raw.iter()
                .skip(1)
                .map(String::as_str)
                .filter(|m| *m != "function")
                .collect(),
        ),
        _ => (
            first.to_owned(),
            raw.iter().skip(1).map(String::as_str).collect(),
        ),
    };
    let mut modifiers: Vec<Modifier> = names.into_iter().filter_map(Modifier::from_name).collect();
    let shifted = key.chars().count() == 1 && key != key.to_lowercase();
    if shifted {
        modifiers.push(Modifier::Shift);
        return Shortcut::new(key.to_lowercase(), modifiers);
    }
    Shortcut::new(key, modifiers)
}

/// `[key, ...modifiers]`: the stored form of a shortcut (`stored`, `commandShortcuts.ts:85`).
pub fn stored(shortcut: &Shortcut) -> Vec<String> {
    std::iter::once(shortcut.key.clone())
        .chain(shortcut.modifiers.iter().map(|m| m.name().to_owned()))
        .collect()
}

/// `comboKey` (`shortcuts.ts:62-65`): one string for every way to write the same chord.
pub fn combo_key(shortcut: &Shortcut) -> String {
    let lower = shortcut.key.to_lowercase();
    let shifted = (shortcut.key != lower).then_some(Modifier::Shift);
    let names: Vec<&str> = ordered(shortcut.modifiers.iter().copied().chain(shifted))
        .into_iter()
        .map(Modifier::name)
        .collect();
    format!("{}|{lower}", names.join("+"))
}

/// `sameShortcut` (`shortcuts.ts:67`).
pub fn same_shortcut(a: &Shortcut, b: &Shortcut) -> bool {
    combo_key(a) == combo_key(b)
}

/// `profileSwitchKey` (`keyNotation.ts:9`).
pub fn profile_switch_key(n: usize) -> String {
    format!("⌃{n}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_round_trip_and_keep_keys_apart() {
        for text in [
            "⌘T",
            "⇧⌘T",
            "⌥⇧⌘C",
            "⌃⇥",
            "⌃⇧⇥",
            "⌥⌘↓",
            "F12",
            "F7",
            "⌘↩",
            "⇧⌘⌫",
            "⌃⇧=",
            "⌘.",
            "🌐F",
            "⌃⇧⇟",
        ] {
            assert_eq!(format_keys(&parse_shortcut(text)), text, "{text}");
        }
        // Function, navigation, punctuation and letters stay distinct keys.
        assert_eq!(parse_shortcut("F12").key, "\u{f70f}");
        assert_eq!(parse_shortcut("⌘↑").key, "\u{f700}");
        assert_eq!(parse_shortcut("⌘[").key, "[");
        assert_eq!(parse_shortcut("⌘T").key, "t");
        // A lone glyph is a key, not a modifier.
        assert_eq!(parse_shortcut("⌘").key, "⌘");
        assert_eq!(
            parse_shortcut("⌃⌘F").modifiers,
            [Modifier::Control, Modifier::Command]
        );
    }

    #[test]
    fn stored_shortcuts_fold_shift_and_layout_codes() {
        let raw = |parts: &[&str]| parts.iter().map(|p| p.to_string()).collect::<Vec<_>>();
        assert_eq!(
            stored_shortcut(&raw(&["T", "command"])),
            Shortcut::new("t", [Modifier::Shift, Modifier::Command])
        );
        assert_eq!(
            stored_shortcut(&raw(&["\u{1c}", "command", "function"])),
            Shortcut::new("\u{f702}", [Modifier::Command])
        );
        // Without Fn the control code stays.
        assert_eq!(stored_shortcut(&raw(&["\u{1c}", "command"])).key, "\u{1c}");
        assert_eq!(
            combo_key(&Shortcut::new("T", [Modifier::Command])),
            combo_key(&Shortcut::new("t", [Modifier::Shift, Modifier::Command]))
        );
    }

    #[test]
    fn mouse_shortcuts_read_as_buttons() {
        assert_eq!(
            format_shortcut(&Shortcut::new("mouse:4", [])),
            "Mouse Button 4"
        );
        assert_eq!(
            format_shortcut(&Shortcut::new("mouse:middle", [Modifier::Command])),
            "⌘ Middle Click"
        );
    }
}
