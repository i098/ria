// Ported from ardia apps/browser/src/state/commands/commands.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports commandTarget.ts, commandInteraction.ts, appCommands.ts, littleArdiaCommands.ts and the responder
// rules of KeyEquivalents.swift and MenuTarget.swift.

//! `CommandDispatch`: what a menu click or a key press of a browser command does, as an [`Outcome`] the host runs.
//!
//! Changes from Ardia:
//! - The dispatcher runs nothing. It returns an outcome: a screen of the entry table, a tab action, a setting
//!   change, a page or a native command for the host with its resolved target, or an AppKit action.
//! - A command that `crate::entry` lists goes through that table, so this module keeps no second route map.
//! - The Little Ardia and app handlers (`runLittleArdiaCommand`, `APP_COMMAND_HANDLERS`) are the host's; their
//!   targets are [`Target::Little`] and [`Target::App`].

use super::catalog::{Cmd, Scope, SettingChange, is_little_ardia_page_command, setting_change};
use super::key_notation::{Modifier, Shortcut, is_navigation_or_function_key, stored_shortcut};
use super::menu_state::MenuState;
use super::shortcuts::Resolved;
use super::source::{Responder, Snapshot, WindowKind};
use crate::entry;
use crate::route::Route;

/// `LITTLE_ARDIA_COMMANDS` (`commandTarget.ts:9`): the commands a Little Ardia window runs itself.
pub const LITTLE_ARDIA_COMMANDS: [Cmd; 7] = [
    Cmd::CloseTab,
    Cmd::FocusCommandBar,
    Cmd::OpenFile,
    Cmd::SwitchProfile,
    Cmd::NextProfile,
    Cmd::PreviousProfile,
    Cmd::OpenProfileMenu,
];

/// `CommandTarget` (`commandTarget.ts:14-20`): where a command runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// An app command: no window.
    App,
    /// The settings window, for Close Tab and Find.
    Utility { window: String },
    /// A Little Ardia window that runs the command itself (`runLittleArdiaCommand`).
    Little { window: String, tab: Option<String> },
    /// The peek of a window.
    Peek { window: String, tab: Option<String> },
    /// A browser window and its tab. `redirected` when a Little Ardia window sent the command to its main window.
    Window {
        window: Option<String>,
        tab: Option<String>,
        redirected: bool,
    },
}

/// `commandTarget` (`commandTarget.ts:22-39`). `None` is `missingTab`: the targeted tab is gone or in another window.
pub fn command_target(
    s: &Snapshot,
    cmd: Cmd,
    given: Option<&str>,
    target_tab: Option<&str>,
) -> Option<Target> {
    if cmd.is_app() {
        return Some(Target::App);
    }
    let mut requested = given.and_then(|id| s.window(id));
    if let Some(w) = requested.filter(|w| w.kind == WindowKind::Utility) {
        if matches!(cmd, Cmd::CloseTab | Cmd::FindInPage) {
            return Some(Target::Utility {
                window: w.id.clone(),
            });
        }
        requested = None;
    }
    let targeted = match target_tab {
        Some(tab) => {
            let held = s
                .windows
                .iter()
                .filter(|w| requested.is_none_or(|r| r.id == w.id))
                .any(|w| w.tab.as_ref().is_some_and(|t| t.id == tab));
            if !held {
                return None;
            }
            Some(tab.to_owned())
        }
        None => None,
    };
    let active = |w: &super::source::Window| w.tab.as_ref().map(|t| t.id.clone());
    let small = requested.filter(|w| w.kind == WindowKind::Small);
    if let (None, Some(w)) = (&targeted, small)
        && LITTLE_ARDIA_COMMANDS.contains(&cmd)
    {
        return Some(Target::Little {
            window: w.id.clone(),
            tab: active(w),
        });
    }
    let shown_in = s.resolve_window(requested.map(|w| w.id.as_str()));
    if let (None, Some(w)) = (&targeted, shown_in)
        && w.peek.is_some()
        && matches!(cmd, Cmd::OpenFile | Cmd::CloseTab)
    {
        return Some(Target::Peek {
            window: w.id.clone(),
            tab: w.peek.clone(),
        });
    }
    let redirected = targeted.is_none() && small.is_some() && !is_little_ardia_page_command(cmd);
    let after = match small {
        Some(w) if redirected => s.main_window_for(&w.profile),
        _ => requested,
    };
    let window = s.resolve_window(after.map(|w| w.id.as_str()));
    let tab = window.and_then(|w| {
        targeted.clone().or_else(|| {
            (is_little_ardia_page_command(cmd))
                .then(|| w.peek.clone())
                .flatten()
                .or_else(|| active(w))
        })
    });
    Some(Target::Window {
        window: window.map(|w| w.id.clone()),
        tab,
        redirected,
    })
}

/// `CommandInteraction` (`commandInteraction.ts:3`): whether a command opens UI, may ask first, or runs quietly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interaction {
    Quiet,
    Interactive,
    AsksWhen,
}

/// `COMMAND_INTERACTION` (`commandInteraction.ts:5-119`).
pub fn interaction(cmd: Cmd) -> Interaction {
    use Cmd::*;
    match cmd {
        CloseTab | Back | CloseTabGroup => Interaction::AsksWhen,
        Print
        | HideElement
        | Cast
        | MoveTabToProfile
        | BookmarkPage
        | AddBookmarkToFolder
        | OpenBookmark
        | TogglePageEngine
        | NewProfile
        | ClearBrowsingData
        | ExportBookmarks
        | BookmarkAllTabs
        | ChangeTabIcon
        | TabSwitcher
        | Share
        | ReportProblem
        | ToolTour
        | ShowOnboarding
        | OpenExtension
        | PinExtensions
        | Autofill
        | OpenFile
        | SavePage
        | PrintWithSystemDialog
        | CaretBrowsing
        | OpenProfileMenu => Interaction::Interactive,
        _ => Interaction::Quiet,
    }
}

/// The entry of the scaffold table that a browser command is, when the table lists it.
pub fn entry_command(cmd: Cmd) -> Option<entry::Command> {
    Some(match cmd {
        Cmd::NewTab => entry::Command::NewTab,
        Cmd::Back => entry::Command::Back,
        Cmd::Forward => entry::Command::Forward,
        Cmd::Reload => entry::Command::Reload,
        Cmd::FocusCommandBar => entry::Command::FocusAddress,
        Cmd::FindInPage => entry::Command::Find,
        Cmd::OpenSettings => entry::Command::Settings,
        Cmd::ImportBrowserData => entry::Command::Import,
        Cmd::NewLittleArdia => entry::Command::LittleArdia,
        _ => return None,
    })
}

/// Why a command did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ignored {
    /// The menu state disables the item.
    Disabled,
    /// The targeted tab is gone (`missingTab`).
    MissingTab,
    /// No key or item id names a command.
    Unknown,
    /// The menu or the responder handled this key event already.
    Repeat,
}

/// What the host does for one command (`CommandDispatch`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Open the screen of an entry: `crate::host::Ui::command`.
    Route(entry::Command, Route),
    /// An entry's tab action, which the host runs on the tab.
    Tab {
        command: entry::Command,
        target: Target,
    },
    /// Store a setting.
    Setting(SettingChange),
    /// A page command: the host runs it on the page of the target tab (`scope: "page"`: find, zoom, print).
    Page {
        cmd: Cmd,
        arg: Option<String>,
        target: Target,
        interaction: Interaction,
    },
    /// A native browser command for the host to run on its target: a tab, a window or the app.
    Native {
        cmd: Cmd,
        arg: Option<String>,
        target: Target,
        interaction: Interaction,
    },
    /// An AppKit or host action (`std:copy:`, `app:about`), sent to the first responder.
    Standard(&'static str),
    /// The focused field or engine tool takes the key; the browser runs nothing.
    Responder,
    Ignored(Ignored),
}

/// `runBrowserCommand` (`commands.ts:75-373`): the outcome of a command and its argument, from the menu or a key.
pub fn dispatch(
    s: &Snapshot,
    menu: &MenuState,
    cmd: Cmd,
    arg: Option<&str>,
    window: Option<&str>,
) -> Outcome {
    if !menu.enabled(cmd, arg) {
        return Outcome::Ignored(Ignored::Disabled);
    }
    if let Some(change) = setting_change(cmd, arg, s) {
        return Outcome::Setting(change);
    }
    let Some(target) = command_target(s, cmd, window, None) else {
        return Outcome::Ignored(Ignored::MissingTab);
    };
    let little = matches!(target, Target::Little { .. } | Target::Peek { .. });
    match entry_command(cmd).filter(|_| !little) {
        Some(command) if command.is_tab_action() => Outcome::Tab { command, target },
        Some(command) => Outcome::Route(command, command.route()),
        None => Outcome::action(cmd, arg, target),
    }
}

impl Outcome {
    /// A command that is no entry: a page command runs on the page of its target, a native command on its window.
    fn action(cmd: Cmd, arg: Option<&str>, target: Target) -> Outcome {
        let (arg, interaction) = (arg.map(str::to_owned), interaction(cmd));
        if cmd.spec().scope == Some(Scope::Page) {
            return Outcome::Page {
                cmd,
                arg,
                target,
                interaction,
            };
        }
        Outcome::Native {
            cmd,
            arg,
            target,
            interaction,
        }
    }
}

/// An item id (`newTab`, `selectTab:2`, `std:copy:`) split into what [`dispatch`] reads.
pub enum Item<'a> {
    Command(Cmd, Option<&'a str>),
    Standard(&'a str),
}

/// Parse an item id. A `std:` id keeps its colon form; a command id splits at its first colon.
pub fn parse_item(id: &str) -> Option<Item<'_>> {
    if id.starts_with("std:") {
        return Some(Item::Standard(id));
    }
    let (name, arg) = id.split_once(':').map_or((id, None), |(n, a)| (n, Some(a)));
    Cmd::parse(name).map(|cmd| Item::Command(cmd, arg))
}

/// The standard actions that a focused text field or engine tool runs itself (`MenuTarget.validateMenuItem`).
const EDIT_ACTIONS: [&str; 7] = [
    "std:undo:",
    "std:redo:",
    "std:cut:",
    "std:copy:",
    "std:paste:",
    "std:pasteAndMatchStyle:",
    "std:selectAll:",
];

/// The arrows that move the caret in a field (`MainMenu.caretArrows`).
const CARET_ARROWS: [&str; 4] = ["\u{f700}", "\u{f701}", "\u{f702}", "\u{f703}"];

/// `movesCaret`: an arrow key with Command, or with Command and Shift.
fn moves_caret(key: &Shortcut) -> bool {
    let free = [Modifier::Option, Modifier::Control]
        .into_iter()
        .all(|m| !key.has(m));
    key.has(Modifier::Command) && free && CARET_ARROWS.contains(&key.key.as_str())
}

/// `MenuTarget.validateMenuItem` (`MenuTarget.swift:136-138`): a key press gives Return and the caret keys to a
/// field that edits text.
fn field_keeps(key: &Shortcut) -> bool {
    key.key == "\r" || moves_caret(key)
}

/// Whether the responder takes a key before the menu (`KeyEquivalents.press`, `MainMenu.editsText`): a key with
/// no Command or Control goes to a field, a page or a tool. A function or navigation key is a key equivalent
/// (`ShortcutRecorder.swift:43-46`). An edit action goes to a field or a tool.
fn responder_takes(responder: Responder, key: &Shortcut, holder: Option<&str>) -> bool {
    let plain = !key.has(Modifier::Command)
        && !key.has(Modifier::Control)
        && !is_navigation_or_function_key(&key.key);
    let edit = holder.is_some_and(|id| EDIT_ACTIONS.contains(&id));
    match responder {
        Responder::Window => false,
        Responder::Page => plain,
        Responder::EditingText => plain || edit || field_keeps(key),
        Responder::EngineTool => plain || edit,
    }
}

/// The item that a key runs: its first holder in the shortcut table, else the first bound item whose stored keys
/// hold it. Only the New Window row of a profile has a key that no item of the catalog holds (`menuBarBindings`):
/// the menu item of the host runs it, so a key press runs the same command.
fn holder<'a>(menu: &'a MenuState, resolved: &'a Resolved, key: &Shortcut) -> Option<&'a str> {
    resolved
        .holders_of(key)
        .first()
        .map(String::as_str)
        .or_else(|| {
            menu.shortcuts
                .iter()
                .find(|(_, keys)| keys.iter().any(|stored| stored_shortcut(stored) == *key))
                .map(|(id, _)| id.as_str())
        })
}

/// The key path: the host sends every key press with a serial, and the menu runs it once.
#[derive(Clone, Debug, Default)]
pub struct Keys {
    last: Option<u64>,
}

impl Keys {
    /// The outcome of a key press. The first holder of the chord runs; a press the dispatcher saw already (the
    /// menu's `performKeyEquivalent` and the window's `keyDown` both report it) is [`Ignored::Repeat`].
    pub fn press(
        &mut self,
        s: &Snapshot,
        menu: &MenuState,
        resolved: &Resolved,
        key: &Shortcut,
        serial: u64,
    ) -> Outcome {
        if self.last == Some(serial) {
            return Outcome::Ignored(Ignored::Repeat);
        }
        self.last = Some(serial);
        let holder = holder(menu, resolved, key);
        if responder_takes(s.responder, key, holder) {
            return Outcome::Responder;
        }
        match holder.and_then(parse_item) {
            Some(Item::Command(cmd, arg)) => dispatch(s, menu, cmd, arg, s.focused.as_deref()),
            Some(Item::Standard(id)) => standard(id),
            None => Outcome::Ignored(Ignored::Unknown),
        }
    }
}

/// The outcome of a standard item: its static id from the catalog.
fn standard(id: &str) -> Outcome {
    super::catalog::STANDARD_ITEMS
        .iter()
        .find(|(item, _)| *item == id)
        .map_or(Outcome::Ignored(Ignored::Unknown), |(item, _)| {
            Outcome::Standard(item)
        })
}

/// The outcome of a menu click on an item id.
pub fn click(s: &Snapshot, menu: &MenuState, id: &str) -> Outcome {
    match parse_item(id) {
        Some(Item::Command(cmd, arg)) => dispatch(s, menu, cmd, arg, s.focused.as_deref()),
        Some(Item::Standard(id)) => standard(id),
        None => Outcome::Ignored(Ignored::Unknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::key_notation::parse_shortcut;
    use crate::commands::menu_state::menu_state;
    use crate::commands::shortcuts::resolve_for;
    use crate::commands::source::{CommandSource, Fixture, Scope};

    fn run(scope: Scope, id: &str) -> Outcome {
        let s = Fixture { scope }.snapshot();
        click(&s, &menu_state(&s, None), id)
    }

    #[test]
    fn entries_go_through_the_scaffold_table() {
        assert_eq!(
            run(Scope::Page, "openSettings"),
            Outcome::Route(entry::Command::Settings, Route::Settings)
        );
        assert!(matches!(
            run(Scope::Page, "back"),
            Outcome::Tab {
                command: entry::Command::Back,
                target: Target::Window { tab: Some(_), .. }
            }
        ));
        assert!(matches!(
            run(Scope::Page, "forward"),
            Outcome::Ignored(Ignored::Disabled)
        ));
        // A page command runs on the page of its target; a command of a window or a tab stays native.
        assert!(matches!(
            run(Scope::Page, "zoomIn"),
            Outcome::Page {
                cmd: Cmd::ZoomIn,
                arg: None,
                interaction: Interaction::Quiet,
                ..
            }
        ));
        assert!(matches!(
            run(Scope::Page, "closeTab"),
            Outcome::Native {
                cmd: Cmd::CloseTab,
                ..
            }
        ));
        assert_eq!(
            run(Scope::Page, "setAppearance:dark"),
            Outcome::Setting(SettingChange::Choose {
                key: "appearance",
                to: "dark"
            })
        );
        assert_eq!(
            run(Scope::Page, "std:copy:"),
            Outcome::Standard("std:copy:")
        );
        assert_eq!(run(Scope::Page, "nope"), Outcome::Ignored(Ignored::Unknown));
    }

    #[test]
    fn each_scope_targets_its_window() {
        assert!(matches!(
            run(Scope::App, "reportProblem"),
            Outcome::Native {
                target: Target::App,
                interaction: Interaction::Interactive,
                ..
            }
        ));
        assert!(matches!(
            run(Scope::Little, "closeTab"),
            Outcome::Native {
                target: Target::Little { .. },
                ..
            }
        ));
        // A Little Ardia window sends a window command to the main window of its profile.
        assert!(matches!(
            run(Scope::Little, "duplicateTab"),
            Outcome::Ignored(Ignored::Disabled)
        ));
        assert!(matches!(
            run(Scope::Little, "newTab"),
            Outcome::Tab {
                target: Target::Window {
                    redirected: true,
                    ..
                },
                ..
            }
        ));
        assert!(matches!(
            run(Scope::Utility, "closeTab"),
            Outcome::Native {
                target: Target::Utility { .. },
                ..
            }
        ));
        assert!(matches!(
            run(Scope::Private, "switchProfile:work"),
            Outcome::Ignored(Ignored::Disabled)
        ));
        assert!(matches!(
            run(Scope::Internal, "print"),
            Outcome::Ignored(Ignored::Disabled)
        ));
        let s = Fixture::default().snapshot();
        assert_eq!(command_target(&s, Cmd::CloseTab, None, Some("gone")), None);
    }

    #[test]
    fn keys_respect_the_responder_and_run_once() {
        let mut s = Fixture::default().snapshot();
        let menu = menu_state(&s, None);
        let resolved = resolve_for(&s, None);
        let mut keys = Keys::default();
        let new_tab = parse_shortcut("⌘T");
        assert!(matches!(
            keys.press(&s, &menu, &resolved, &new_tab, 1),
            Outcome::Tab { .. }
        ));
        assert_eq!(
            keys.press(&s, &menu, &resolved, &new_tab, 1),
            Outcome::Ignored(Ignored::Repeat)
        );
        s.responder = Responder::EditingText;
        assert_eq!(
            keys.press(&s, &menu, &resolved, &parse_shortcut("⌘C"), 2),
            Outcome::Responder
        );
        assert!(matches!(
            keys.press(&s, &menu, &resolved, &new_tab, 3),
            Outcome::Tab { .. }
        ));
        s.responder = Responder::Window;
        assert_eq!(
            keys.press(&s, &menu, &resolved, &parse_shortcut("⌘C"), 4),
            Outcome::Standard("std:copy:")
        );
        assert_eq!(
            keys.press(&s, &menu, &resolved, &parse_shortcut("⌘2"), 5),
            Outcome::Native {
                cmd: Cmd::SelectTab,
                arg: Some("2".into()),
                target: Target::Window {
                    window: Some("focused".into()),
                    tab: Some("tab-1".into()),
                    redirected: false
                },
                interaction: Interaction::Quiet,
            }
        );
        // A function key is a key equivalent: the menu runs it before a page or a field.
        let f12 = parse_shortcut("F12");
        for (serial, responder) in [(6, Responder::Page), (7, Responder::EditingText)] {
            s.responder = responder;
            let out = keys.press(&s, &menu, &resolved, &f12, serial);
            assert!(
                matches!(
                    out,
                    Outcome::Page {
                        cmd: Cmd::ToggleDevTools,
                        ..
                    }
                ),
                "{out:?}"
            );
        }
        // A field that edits text keeps a Command arrow for the caret. A page runs the command.
        s.shortcuts
            .insert("back".into(), vec!["\u{f702}".into(), "command".into()]);
        let (menu, resolved) = (menu_state(&s, None), resolve_for(&s, None));
        let caret = parse_shortcut("⌘←");
        s.responder = Responder::EditingText;
        assert_eq!(
            keys.press(&s, &menu, &resolved, &caret, 8),
            Outcome::Responder
        );
        s.responder = Responder::Page;
        assert!(matches!(
            keys.press(&s, &menu, &resolved, &caret, 9),
            Outcome::Tab { .. }
        ));
    }
}
