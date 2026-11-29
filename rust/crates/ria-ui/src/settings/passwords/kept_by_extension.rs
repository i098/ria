// Ported from ardia apps/browser/src/components/settings/keptByExtension.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `keptByExtensionNote`: the note of a switch whose value an extension holds against what the user asked.

/// `keptByExtensionNote` (keptByExtension.ts:1-4): the note when `value` and `asked` are both known and differ.
pub fn kept_by_extension_note(value: Option<bool>, asked: Option<bool>) -> Option<String> {
    let (value, asked) = (value?, asked?);
    (value != asked).then(|| {
        format!(
            "An extension keeps this {}. Change it in that extension's settings, or turn the extension off in \
             Extensions.",
            if value { "on" } else { "off" }
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_shows_only_when_the_value_differs_from_the_ask() {
        assert_eq!(kept_by_extension_note(None, Some(true)), None);
        assert_eq!(kept_by_extension_note(Some(true), None), None);
        assert_eq!(kept_by_extension_note(Some(true), Some(true)), None);
        let note = kept_by_extension_note(Some(false), Some(true)).unwrap();
        assert!(note.starts_with("An extension keeps this off."));
    }
}
