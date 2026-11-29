// Ported from ardia apps/browser/src/components/toolbar/DeveloperToolsButtons.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `DeveloperToolsButtons`: Toggle Console, Toggle Network Panel and Inspect Element, in a row. A WebKit page has
//! no panels, so it shows none.
//!
//! Changes from Ardia: the `look` prop is `row` only, the one look the developer bar draws.

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{El, Tx, row};

use super::icons::{DeveloperIcon, row_button};
use super::state::{DeveloperPress, with_store, with_store_mut};
use crate::commands::catalog::Cmd;
use crate::commands::shortcuts::with_shortcut;
use crate::ui::theme::ToolbarPalette;

/// The key of the command `cmd` (`useShortcutHint`).
fn hint(cmd: Cmd) -> Option<&'static str> {
    cmd.spec().keys.first().copied()
}

/// `open(panel)` (DeveloperToolsButtons.tsx:15-19): note the press and show the panel.
fn open<S: 'static>(press: DeveloperPress) -> impl Fn(&mut S, &mut Tx) + 'static {
    move |_: &mut S, _: &mut Tx| {
        // shortcut: no engine yet, so `webviews.get(tabId).showDevTools(panel)` only notes the press; call the
        // engine of the tab when ria-engine gives a tab its developer tools.
        with_store_mut(|s| s.note_press(press));
    }
}

/// The buttons, or `None` on a WebKit page.
pub fn developer_tools_buttons<S: 'static>(
    tab: &str,
    palette: &ToolbarPalette,
    glyph: f32,
) -> Option<El> {
    if with_store(|s| s.webkit(tab)) {
        return None;
    }
    let button = |icon, press, title: String| {
        row_button::<S>(
            format!("developer-tools-{tab}-{press:?}"),
            icon,
            palette,
            glyph,
            false,
            title,
            open::<S>(press),
        )
    };
    let mut buttons = row().center_y().child(button(
        DeveloperIcon::Console,
        DeveloperPress::Console,
        with_shortcut("Toggle Console", hint(Cmd::JavaScriptConsole)),
    ));
    if PLATFORM_FEATURES.dev_tools_panels {
        buttons = buttons.child(button(
            DeveloperIcon::Network,
            DeveloperPress::Network,
            "Toggle Network Panel".to_owned(),
        ));
    }
    Some(buttons.child(button(
        DeveloperIcon::Inspect,
        DeveloperPress::Inspect,
        with_shortcut("Inspect Element", hint(Cmd::InspectElements)),
    )))
}
