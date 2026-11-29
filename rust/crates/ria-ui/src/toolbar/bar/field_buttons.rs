// Ported from ardia apps/browser/src/components/toolbar/fieldButtons.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! Which buttons of the address field show.
//!
//! Changes from Ardia: the setting has a third value, [`FieldButtonsMode::Never`], which hides the hover buttons.

use super::state::FieldButtonsMode;

/// `fieldButtonsShown` (fieldButtons.ts:3).
pub fn field_buttons_shown(mode: FieldButtonsMode, hovered: bool) -> bool {
    match mode {
        FieldButtonsMode::Always => true,
        FieldButtonsMode::Hover => hovered,
        FieldButtonsMode::Never => false,
    }
}

/// The buttons of the sidebar field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarFieldButtons {
    pub leading: bool,
    pub site_controls: bool,
    pub page: bool,
    pub extensions: bool,
}

/// `sidebarFieldButtons` (fieldButtons.ts:5-13).
pub fn sidebar_field_buttons(
    mode: FieldButtonsMode,
    hovered: bool,
    insecure: bool,
    extensions_held: bool,
) -> SidebarFieldButtons {
    let shown = field_buttons_shown(mode, hovered);
    SidebarFieldButtons {
        leading: mode == FieldButtonsMode::Always || insecure,
        site_controls: shown && mode == FieldButtonsMode::Hover && !insecure,
        page: shown,
        extensions: shown || extensions_held,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FieldButtonsMode::*;

    #[test]
    fn the_mode_picks_when_the_buttons_show() {
        assert!(!field_buttons_shown(Hover, false));
        assert!(field_buttons_shown(Hover, true));
        assert!(field_buttons_shown(Always, false));
        assert!(!field_buttons_shown(Never, true));
    }

    #[test]
    fn the_sidebar_field_leads_with_the_lock_or_the_controls() {
        let hover = sidebar_field_buttons(Hover, true, false, false);
        assert!(!hover.leading && hover.site_controls && hover.page && hover.extensions);
        let insecure = sidebar_field_buttons(Hover, true, true, false);
        assert!(insecure.leading && !insecure.site_controls);
        let always = sidebar_field_buttons(Always, false, false, false);
        assert!(always.leading && !always.site_controls && always.page);
        let held = sidebar_field_buttons(Hover, false, false, true);
        assert!(!held.page && held.extensions);
    }
}
