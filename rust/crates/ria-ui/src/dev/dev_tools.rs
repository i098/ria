// Ported from ardia packages/ardiacore/ios/WebKitTab+DevTools.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The developer commands of the View > Developer menu and what each asks the host to do.
//!
//! [`run`] ports the `devTools`, `toggleDevTools`, `inspectElements`, `javaScriptConsole` and `viewSource` arms of
//! `runCommand` (commands.ts:252-262), `showWebKitDevTools` (WebKitTab+DevTools.swift:20-42) and
//! `showDevToolsPanel:` (ArdiaWebView+PageCommands.mm:80-87). [`dispatch`] sends the action through the
//! [`DeveloperSource`] and, for a WebKit View Source, opens the source tab that `openSource` opens
//! (WebKitTab+DevTools.swift:70-80).
//!
//! Changes from Ardia:
//! - The engine inspector stays a host surface. Rune draws a small developer panel instead: the selected tab, the
//!   state of its inspector, the four entries of View > Developer and the actions sent, so the intents show in a
//!   background capture.
//! - The source tab is a Rune page ([`super::source_view`]), not a web view on HTML that the host makes.

use std::cell::RefCell;

use ria_state::shared::url::is_web_page_url;
use rune::{El, col, row};

use super::source::{
    DevTab, DeveloperAction, DeveloperSource, Engine, InspectorCall, InspectorPanel,
    developer_source,
};
use super::source_view::SourcePage;
use crate::host::Host;
use crate::ui::primitives::{KeyCap, Row, Text, group};
use crate::ui::theme::{TypeSize, WeightName, space};

/// A command of View > Developer (MainMenu.swift:232-238), with its title and keys (commandCatalog.ts:78-82).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevCommand {
    ViewSource,
    DevTools,
    InspectElements,
    JavaScriptConsole,
    /// Hidden from the menu; F12 only.
    ToggleDevTools,
}

impl DevCommand {
    /// The entries of View > Developer, in menu order. `ToggleDevTools` is a hidden item.
    pub const MENU: [DevCommand; 4] = [
        DevCommand::ViewSource,
        DevCommand::DevTools,
        DevCommand::InspectElements,
        DevCommand::JavaScriptConsole,
    ];

    pub fn title(self) -> &'static str {
        match self {
            DevCommand::ViewSource => "View Source",
            DevCommand::DevTools => "Developer Tools",
            DevCommand::InspectElements => "Inspect Elements",
            DevCommand::JavaScriptConsole => "JavaScript Console",
            DevCommand::ToggleDevTools => "Toggle Developer Tools",
        }
    }

    pub fn keys(self) -> &'static str {
        match self {
            DevCommand::ViewSource => "⌥⌘U",
            DevCommand::DevTools => "⌥⌘I",
            DevCommand::InspectElements => "⌥⌘C",
            DevCommand::JavaScriptConsole => "⌥⌘J",
            DevCommand::ToggleDevTools => "F12",
        }
    }
}

/// The panel of `web.showDevTools(panel)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Toggle,
    Inspect,
    Console,
}

/// What `command` asks the host to do on the selected tab of `source`. `None` when there is no selected tab, or for
/// View Source on a page that is not a web page (commands.ts:260).
pub fn run(source: &dyn DeveloperSource, command: DevCommand) -> Option<DeveloperAction> {
    let tab = source.selected_tab()?;
    let panel = match command {
        DevCommand::DevTools | DevCommand::ToggleDevTools => Panel::Toggle,
        DevCommand::InspectElements => Panel::Inspect,
        DevCommand::JavaScriptConsole => Panel::Console,
        DevCommand::ViewSource => return view_source(tab),
    };
    Some(match tab.engine {
        Engine::Chromium => DeveloperAction::ChromeCommand {
            command: match panel {
                Panel::Toggle => 40237,
                Panel::Inspect => 40023,
                Panel::Console => 40005,
            },
            tab: tab.id,
        },
        Engine::Webkit => {
            let inspector = source.inspector(&tab.id);
            let calls = match panel {
                Panel::Toggle if inspector.visible => vec![InspectorCall::Close],
                Panel::Toggle => vec![InspectorCall::Show],
                Panel::Console => vec![InspectorCall::ShowConsole],
                // Ardia selects after the inspector shows, and only when selection is off.
                Panel::Inspect if inspector.selecting => vec![InspectorCall::Show],
                Panel::Inspect => vec![InspectorCall::Show, InspectorCall::ToggleElementSelection],
            };
            DeveloperAction::Inspector { tab: tab.id, calls }
        }
    })
}

/// commands.ts:259-262: a WebKit tab runs its page command, a Chromium tab opens `view-source:` in a new tab.
fn view_source(tab: DevTab) -> Option<DeveloperAction> {
    if !is_web_page_url(&tab.url) {
        return None;
    }
    Some(match tab.engine {
        Engine::Webkit => DeveloperAction::ViewSource { tab: tab.id },
        Engine::Chromium => DeveloperAction::OpenTab {
            url: format!("view-source:{}", tab.url),
            opener: tab.id,
        },
    })
}

/// The state of the developer tools of this window: the actions sent, most recent last, and the source tab.
#[derive(Clone, Debug, Default)]
pub struct Developer {
    pub sent: Vec<DeveloperAction>,
    pub page: Option<SourcePage>,
    /// The menu row under the pointer.
    pub hovered: Option<DevCommand>,
}

thread_local! {
    // shortcut: the window state of the dev screen lives here because `Ui` has no field for it; move it into the
    // host state when a store gives the screens their own state.
    static DEVELOPER: RefCell<Developer> = RefCell::new(launch_fixture());
}

/// The launch fixture of `RIA_OPEN=dev-tools`: View Source of the selected tab, already open.
fn launch_fixture() -> Developer {
    let mut developer = Developer::default();
    dispatch_into(&mut developer, &*developer_source(), DevCommand::ViewSource);
    developer
}

/// The developer state of this thread.
pub fn developer() -> Developer {
    DEVELOPER.with(|d| d.borrow().clone())
}

/// Change the developer state of this thread.
pub fn update(f: impl FnOnce(&mut Developer)) {
    DEVELOPER.with(|d| f(&mut d.borrow_mut()));
}

/// Run `command` from a menu item, a shortcut or a row of the panel.
pub fn dispatch(command: DevCommand) {
    let source = developer_source();
    update(|developer| dispatch_into(developer, &*source, command));
}

fn dispatch_into(developer: &mut Developer, source: &dyn DeveloperSource, command: DevCommand) {
    let Some(action) = run(source, command) else {
        return;
    };
    source.send(&action);
    if let DeveloperAction::ViewSource { tab } = &action
        && let (Some(text), Some(selected)) = (source.main_resource(tab), source.selected_tab())
    {
        developer.page = Some(SourcePage::new(&text, &selected.url));
    }
    developer.sent.push(action);
}

/// The actions the panel lists, most recent first.
const LOG_ROWS: usize = 4;

/// The developer panel: the selected tab, its inspector, the entries of View > Developer and the last actions.
pub fn panel<S: Host>(developer: &Developer) -> El {
    let source = developer_source();
    let tab = source.selected_tab();
    let caption = |s: String| {
        Text::new(s)
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build()
    };
    let head = match &tab {
        Some(tab) => {
            let inspector = source.inspector(&tab.id);
            let state = match (inspector.visible, inspector.panel, inspector.selecting) {
                (false, _, _) => "closed".to_string(),
                (true, InspectorPanel::Console, _) => "open, Console".to_string(),
                (true, InspectorPanel::Elements, true) => "open, Elements, selecting".to_string(),
                (true, InspectorPanel::Elements, false) => "open, Elements".to_string(),
            };
            format!(
                "{} · {} · {} · Inspector {state}",
                tab.id,
                tab.engine.title(),
                tab.url
            )
        }
        None => "No selected tab".to_string(),
    };
    let rows = DevCommand::MENU.into_iter().map(|command| {
        let mut keys = row()
            .gap(space::S)
            .child(KeyCap::new(&[command.keys()]).build());
        if command == DevCommand::DevTools {
            keys = keys.child(KeyCap::new(&[DevCommand::ToggleDevTools.keys()]).build());
        }
        Row::new()
            .title(command.title())
            .trailing(keys)
            .pressable()
            .hovered(developer.hovered == Some(command))
            .build()
            .on_press(move |_: &mut S| dispatch(command))
            .on_hover_change(move |_: &mut S, on: bool, _| {
                update(|d| match (on, d.hovered == Some(command)) {
                    (true, _) => d.hovered = Some(command),
                    (false, true) => d.hovered = None,
                    (false, false) => {}
                })
            })
    });
    let log = developer
        .sent
        .iter()
        .rev()
        .take(LOG_ROWS)
        .fold(col().gap(space::XXS), |log, action| {
            log.child(caption(action.describe()))
        });
    col()
        .key("dev-panel")
        .w_full()
        .padding(space::L)
        .gap(space::M)
        .child(
            Text::new("Developer")
                .size(TypeSize::Title)
                .weight(WeightName::Semibold)
                .build(),
        )
        .child(caption(head))
        .child(group(rows))
        .child(log)
}

#[cfg(test)]
mod tests {
    use super::super::source::{Inspector, PlaceholderDeveloper};
    use super::*;

    #[test]
    fn webkit_toggle_closes_an_open_inspector() {
        let source = PlaceholderDeveloper::webkit();
        let toggle = |source: &PlaceholderDeveloper| {
            let action = run(source, DevCommand::ToggleDevTools).unwrap();
            source.send(&action);
            action
        };
        assert_eq!(
            toggle(&source),
            DeveloperAction::Inspector {
                tab: "tab-1".into(),
                calls: vec![InspectorCall::Show]
            }
        );
        assert!(source.inspector("tab-1").visible);
        assert_eq!(
            toggle(&source),
            DeveloperAction::Inspector {
                tab: "tab-1".into(),
                calls: vec![InspectorCall::Close]
            }
        );
        assert_eq!(source.inspector("tab-1"), Inspector::default());
    }

    #[test]
    fn inspect_and_console_pick_their_panel() {
        let source = PlaceholderDeveloper::webkit();
        let inspect = run(&source, DevCommand::InspectElements).unwrap();
        source.send(&inspect);
        assert!(source.inspector("tab-1").selecting);
        // Selection is on already: Inspect only shows the inspector, as `isElementSelectionActive` guards.
        assert_eq!(
            run(&source, DevCommand::InspectElements),
            Some(DeveloperAction::Inspector {
                tab: "tab-1".into(),
                calls: vec![InspectorCall::Show]
            })
        );
        source.send(&run(&source, DevCommand::JavaScriptConsole).unwrap());
        assert_eq!(source.inspector("tab-1").panel, InspectorPanel::Console);
        // Chromium runs the chrome command of the panel.
        let chromium = PlaceholderDeveloper::new(Engine::Chromium, "https://a.test/");
        let commands: Vec<_> = [
            DevCommand::DevTools,
            DevCommand::InspectElements,
            DevCommand::JavaScriptConsole,
        ]
        .map(|command| match run(&chromium, command) {
            Some(DeveloperAction::ChromeCommand { command, .. }) => command,
            other => panic!("{other:?}"),
        })
        .into();
        assert_eq!(commands, [40237, 40023, 40005]);
    }

    #[test]
    fn view_source_needs_a_web_page_and_follows_the_engine() {
        let chromium = PlaceholderDeveloper::new(Engine::Chromium, "https://a.test/x");
        assert_eq!(
            run(&chromium, DevCommand::ViewSource),
            Some(DeveloperAction::OpenTab {
                url: "view-source:https://a.test/x".into(),
                opener: "tab-1".into()
            })
        );
        for url in [
            "ardia://settings",
            "about:blank",
            "view-source:https://a.test/",
        ] {
            let internal = PlaceholderDeveloper::new(Engine::Webkit, url);
            assert_eq!(run(&internal, DevCommand::ViewSource), None, "{url}");
        }
        let mut developer = Developer::default();
        dispatch_into(
            &mut developer,
            &PlaceholderDeveloper::new(Engine::Webkit, "FILE:///tmp/a.html"),
            DevCommand::ViewSource,
        );
        assert_eq!(
            developer.page.map(|page| page.title),
            Some("view-source:FILE:///tmp/a.html".to_string()),
            "the scheme strip matches lowercase schemes only, as Ardia's regex does"
        );
    }
}
