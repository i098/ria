// Ported from ardia apps/browser/src/components/settings/panes/Shortcuts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports splitLinkModifierOf and withLinkKeysApart of state/settings/settings.ts.

//! `ClicksSection` (Shortcuts.tsx:221-245): which click peeks a link, which opens it in split view, and the two
//! tab group clicks.
//!
//! Changes from Ardia: `keyText` is the macOS text, so the option titles are fixed strings.

use ria_state::settings::{Settings, SettingsPeekModifier, SettingsSplitLinkModifier};
use rune::El;

use crate::settings::form::placeholder::{placeholder_settings, update_placeholder_settings};
use crate::settings::form::{Row, SectionHeader, group, setting_toggle};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::{PickOption, PopUp};
use crate::ui::theme::use_theme;

/// `PEEK_WITH` (Shortcuts.tsx:37-41), with the ⌥ title that says split view moves (:224).
fn peek_with(split: SettingsSplitLinkModifier) -> [(SettingsPeekModifier, &'static str); 3] {
    let alt = if split == SettingsSplitLinkModifier::Alt {
        "⌥-click (split view moves to ⌥⇧-click)"
    } else {
        "⌥-click"
    };
    [
        (SettingsPeekModifier::Shift, "⇧-click"),
        (SettingsPeekModifier::Alt, alt),
        (SettingsPeekModifier::Off, "Off"),
    ]
}

/// `SPLIT_WITH` (Shortcuts.tsx:43-46), with the ⌥ title that says Peek moves (:225).
fn split_with(peek: SettingsPeekModifier) -> [(SettingsSplitLinkModifier, &'static str); 2] {
    let alt = if peek == SettingsPeekModifier::Alt {
        "⌥-click (Peek moves to ⇧-click)"
    } else {
        "⌥-click"
    };
    [
        (SettingsSplitLinkModifier::AltShift, "⌥⇧-click"),
        (SettingsSplitLinkModifier::Alt, alt),
    ]
}

/// `splitLinkModifierOf` (settings.ts:197-198): with Peek on ⌥, split view is on ⌥⇧.
pub fn split_link_modifier_of(s: &Settings) -> SettingsSplitLinkModifier {
    if s.split_link_modifier == SettingsSplitLinkModifier::Alt
        && s.peek_modifier == SettingsPeekModifier::Alt
    {
        SettingsSplitLinkModifier::AltShift
    } else {
        s.split_link_modifier
    }
}

/// `updateSettings({ peekModifier })` through `withLinkKeysApart` (settings.ts:200-203): Peek takes ⌥, so split
/// view moves to ⌥⇧.
pub fn set_peek_modifier(peek: SettingsPeekModifier) {
    update_placeholder_settings(|s| {
        s.peek_modifier = peek;
        if peek == SettingsPeekModifier::Alt
            && s.split_link_modifier == SettingsSplitLinkModifier::Alt
        {
            s.split_link_modifier = SettingsSplitLinkModifier::AltShift;
        }
    });
}

/// `updateSettings({ splitLinkModifier })` through `withLinkKeysApart`: split view takes ⌥, so Peek moves to ⇧.
pub fn set_split_link_modifier(split: SettingsSplitLinkModifier) {
    update_placeholder_settings(|s| {
        s.split_link_modifier = split;
        if split == SettingsSplitLinkModifier::Alt && s.peek_modifier == SettingsPeekModifier::Alt {
            s.peek_modifier = SettingsPeekModifier::Shift;
        }
    });
}

/// `withNote` (Shortcuts.tsx:48): the setting's description and the note.
fn with_note(anchor: SettingId, note: Option<&str>) -> Option<String> {
    let note = note?;
    let description = setting(anchor).description.clone().unwrap_or_default();
    Some(format!("{description} {note}").trim().to_owned())
}

/// A pop-up over `(value, title)` choices whose title is the menu value.
fn pop_up<S: 'static, T: Copy + PartialEq + 'static, const N: usize>(
    id: &'static str,
    current: T,
    choices: [(T, &'static str); N],
    on_change: fn(T),
) -> El {
    let value = choices
        .iter()
        .find(|(choice, _)| *choice == current)
        .map_or("", |&(_, title)| title);
    let options = choices
        .iter()
        .map(|&(_, title)| PickOption::new(title, title))
        .collect();
    PopUp::new(id, value, options).build(&use_theme(), move |_: &mut S, picked| {
        if let Some(&(choice, _)) = choices.iter().find(|(_, title)| *title == picked) {
            on_change(choice);
        }
    })
}

/// `ClicksSection` (Shortcuts.tsx:221-245).
pub fn clicks_section<S: 'static>() -> Vec<El> {
    let settings = placeholder_settings();
    let peek = settings.peek_modifier;
    let split = split_link_modifier_of(&settings);
    let peek_note = (split == SettingsSplitLinkModifier::Alt).then_some(
        "⌥-click opens a split now: choosing it here moves split view back to ⌥⇧-click.",
    );
    let split_note = (peek == SettingsPeekModifier::Alt)
        .then_some("⌥-click peeks now: choosing it here moves Peek back to ⇧-click.");
    let mut peek_row = Row::<S>::new()
        .anchor(SettingId::ShortcutsPeekModifier)
        .child(pop_up::<S, _, 3>(
            "shortcuts-peek-modifier",
            peek,
            peek_with(split),
            set_peek_modifier,
        ));
    if let Some(note) = with_note(SettingId::ShortcutsPeekModifier, peek_note) {
        peek_row = peek_row.description(note);
    }
    let mut split_row = Row::<S>::new()
        .anchor(SettingId::ShortcutsSplitLinkModifier)
        .child(pop_up::<S, _, 2>(
            "shortcuts-split-link-modifier",
            split,
            split_with(peek),
            set_split_link_modifier,
        ));
    if let Some(note) = with_note(SettingId::ShortcutsSplitLinkModifier, split_note) {
        split_row = split_row.description(note);
    }
    SectionHeader::new()
        .title("Clicks")
        .build::<S>()
        .into_iter()
        .chain(group(
            None,
            [
                peek_row.build(),
                split_row.build(),
                setting_toggle::<S>(SettingId::ShortcutsCmdClickCreatesTabGroup, None),
                setting_toggle::<S>(SettingId::ShortcutsOptShiftClickOpensInGroup, None),
            ],
        ))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_alt_for_one_link_click_moves_the_other_off_alt() {
        set_split_link_modifier(SettingsSplitLinkModifier::AltShift);
        set_peek_modifier(SettingsPeekModifier::Alt);
        set_split_link_modifier(SettingsSplitLinkModifier::Alt);
        let s = placeholder_settings();
        assert_eq!(s.peek_modifier, SettingsPeekModifier::Shift);
        set_peek_modifier(SettingsPeekModifier::Alt);
        let s = placeholder_settings();
        assert_eq!(
            split_link_modifier_of(&s),
            SettingsSplitLinkModifier::AltShift
        );
        assert_eq!(s.split_link_modifier, SettingsSplitLinkModifier::AltShift);
    }
}
