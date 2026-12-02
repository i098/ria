// Ported from ardia apps/browser/src/components/settings/rows/shortcutRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::SettingId;
use super::placeholder::Platform;
use super::types::{SettingSection, row};

pub(super) fn shortcut_rows(p: &Platform) -> Vec<SettingSection> {
    let f = p.features;
    vec![
        SettingSection::new(
            "Keyboard",
            vec![
                row(SettingId::ShortcutsMenuCommands, "Keyboard shortcuts").keywords(&[
                    "shortcuts",
                    "keyboard shortcuts",
                    "hotkeys",
                    "keybindings",
                    "remap",
                    "menu shortcuts",
                    "customize keyboard shortcuts",
                    "mouse button",
                    "middle click",
                    "mouse shortcut",
                    "side button",
                ]),
                row(SettingId::ShortcutsExtensionShortcuts, "Extension commands")
                    .description("Shortcuts that extensions add.")
                    .keywords(&["hotkeys", "extension shortcuts"]),
                row(
                    SettingId::ShortcutsUndoReopensClosedTab,
                    "⌘Z reopens closed tabs",
                )
                .explained()
                .description("Outside text fields. In a text field, ⌘Z still undoes typing.")
                .keywords(&[
                    "undo",
                    "undo close tab",
                    "reopen",
                    "restore tab",
                    "arc",
                    "cmd z",
                ]),
            ],
        ),
        SettingSection::new(
            "Clicks",
            vec![
                row(SettingId::ShortcutsPeekModifier, "Peek a link with")
                    .description("Opens the link in a preview over the page.")
                    .keywords(&["peek", "preview", "shift click", "option click", "arc"]),
                row(
                    SettingId::ShortcutsSplitLinkModifier,
                    "Open a link in split view with",
                )
                .description("Opens the link in a pane beside the page.")
                .keywords(&[
                    "split view",
                    "split screen",
                    "side by side",
                    "option click",
                    "alt click",
                    "option shift click",
                    "download",
                    "dia",
                ])
                .shown(move |_, _| f.split_view),
                row(
                    SettingId::ShortcutsCmdClickCreatesTabGroup,
                    "⌘-clicking links creates tab groups",
                )
                .explained()
                .keywords(&["command click", "cmd click"]),
                row(
                    SettingId::ShortcutsOptShiftClickOpensInGroup,
                    "⌥⇧-click opens tab in group",
                )
                .explained()
                .description("Opens the tab in a group with the current tab.")
                .keywords(&["option shift click", "split"]),
            ],
        ),
    ]
}
