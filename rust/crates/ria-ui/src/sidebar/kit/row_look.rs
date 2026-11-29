// Ported from ardia apps/browser/src/components/sidebar/rowLook.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The look of the rows of the sidebar, and the text scope of the sidebar (`rowLook.ts`, `SidebarTextScope.tsx`).
//!
//! Changes from Ardia:
//! - `useSidebarRowLook` and `useQuietRows` read a React context. A Rust view receives the
//!   [`SidebarRowLook`] as an argument.
//! - The sidebar text scope is a thread-local of `ui/primitives/text.rs`, which [`sidebar_text`] sets for its
//!   body. The caller gives the strong-text setting; Ardia reads it from the settings store in the hook.

use std::rc::Rc;

use super::placeholder::Glow;
use super::placeholder::RowLookSource;
use crate::ui::primitives::{TextScope, with_text_scope};
use crate::ui::theme::{
    SelectedTabGlow, Theme, contrast_theme, selected_tab_glow, theme_override, tint_theme,
    use_theme,
};

/// The look of the rows of the sidebar (`rowLook.ts:9`).
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarRowLook {
    /// The glow of the selected row.
    pub glow: Glow,
    /// The text that says that a row goes back to its pin.
    pub back_to_pin_hint: Option<String>,
    /// The text that says that a row closes.
    pub close_tab_hint: Option<String>,
    /// The rows of a minimal window: no glow, and the faint text of the `quiet` tokens.
    pub quiet: bool,
    /// A row shows a plain title tooltip, because hover cards are off.
    pub plain_tooltip: bool,
}

impl Default for SidebarRowLook {
    /// The default of the context (`rowLook.ts:11-17`): the glow `full` of the default setting
    /// (`settings.ts:117`), no hint, loud rows, and hover cards on (`settings.ts:99`).
    fn default() -> SidebarRowLook {
        SidebarRowLook {
            glow: Glow::Full,
            back_to_pin_hint: None,
            close_tab_hint: None,
            quiet: false,
            plain_tooltip: false,
        }
    }
}

impl SidebarRowLook {
    /// `useSidebarRowLookSource` (`rowLook.ts:13-21`): the settings that the source gives. A quiet row draws
    /// no glow.
    pub fn from_source(source: &dyn RowLookSource) -> SidebarRowLook {
        let quiet = source.quiet();
        SidebarRowLook {
            glow: if quiet {
                Glow::Off
            } else {
                source.selected_glow()
            },
            back_to_pin_hint: source.return_to_pin_hint(),
            close_tab_hint: source.close_tab_hint(),
            quiet,
            plain_tooltip: !source.hover_cards(),
        }
    }

    /// `useSelectedTabGlow` (`rowLook.ts:27-29`): the glow of a selected row in a theme.
    pub fn selected_glow(&self, theme: &Theme) -> SelectedTabGlow {
        selected_tab_glow(theme, self.glow)
    }
}

/// `sidebarText` (`SidebarTextScope.tsx:7-9`): runs `body` under `theme`, or under its contrast theme when the
/// strong sidebar text setting is on, with the text of `body` in the sidebar text scope.
pub fn sidebar_text<R>(theme: Rc<Theme>, strong: bool, body: impl FnOnce() -> R) -> R {
    theme_override(
        if strong {
            contrast_theme(&theme)
        } else {
            theme
        },
        || with_text_scope(TextScope::Sidebar, body),
    )
}

/// `SidebarTextScope` (`SidebarTextScope.tsx:11-13`): the theme of the scope, under the strong text setting.
pub fn sidebar_text_scope<R>(strong: bool, body: impl FnOnce() -> R) -> R {
    sidebar_text(use_theme(), strong, body)
}

/// `SidebarInk` (`SidebarTextScope.tsx:15-17`): the tint theme of the scope, so that the text reads on the
/// tint of the window.
pub fn sidebar_ink<R>(strong: bool, body: impl FnOnce() -> R) -> R {
    sidebar_text(tint_theme(&use_theme()), strong, body)
}
