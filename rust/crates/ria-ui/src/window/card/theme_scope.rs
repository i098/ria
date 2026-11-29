// Ported from ardia apps/browser/src/components/window/ThemeScope.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The theme scope of a window or a page: the scoped theme, the glass look and the toolbar row for every view built
//! inside it (`ThemeScope.tsx:11-23`), and the theme of a profile (`useProfileTheme`, `:25-27`).
//!
//! Changes from Ardia:
//! - The three React providers are the scope slots of [`crate::ui::theme`]: [`with_theme_override`] (or
//!   [`with_page_theme`] for a page scope) and [`with_toolbar_row`]. The glass look has no scope slot yet, so the
//!   scope sets it while `body` builds and puts the last look back after.
//! - `liquidGlass` is the platform probe; Ria draws no liquid glass yet, so the look keeps glass off and only the
//!   tint follows the settings.
//! - The profile, the app appearance and the settings come from [`theme_source`] and [`ThemeFacts`] until the
//!   settings and profile stores replace them.

use std::rc::Rc;

use ria_state::browser::is_incognito_profile;

use crate::ui::floating::glass::GlassLook;
use crate::ui::floating::{glass_look, set_glass_look};
use crate::ui::theme::scope::with_toolbar_row;
use crate::ui::theme::theme::{LookSource, Theme, scoped_theme};
use crate::ui::theme::{ToolbarRowKind, theme_source, with_page_theme, with_theme_override};

/// `liquidGlass` (`Glass.tsx`): whether the platform draws liquid glass. Ria has no glass material yet.
const LIQUID_GLASS: bool = false;

/// The settings a theme scope reads (`useGlassSettings`, `useToolbarRow`, `settings.adaptTextToColor`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeFacts {
    pub dark: bool,
    pub glass: bool,
    pub tint: f32,
    pub compact_toolbar: bool,
    pub spaces_follow_appearance: bool,
    pub adapt_text_to_color: bool,
}

impl Default for ThemeFacts {
    /// The defaults of `settings.ts`: no glass, no tint, the regular row, a space keeps its own look, adapted text.
    fn default() -> ThemeFacts {
        ThemeFacts {
            dark: theme_source().app_dark(),
            glass: false,
            tint: 0.0,
            compact_toolbar: false,
            spaces_follow_appearance: false,
            adapt_text_to_color: true,
        }
    }
}

/// `useProfileTheme` (`ThemeScope.tsx:25-27`): the theme of `profile_id` under the app appearance.
pub fn profile_theme(profile_id: &str, facts: ThemeFacts) -> Rc<Theme> {
    let profile = theme_source().profile();
    // `spaceLookSource` (`profileLook.ts:75`).
    let source = if facts.spaces_follow_appearance {
        LookSource::App
    } else {
        LookSource::Own
    };
    scoped_theme(
        is_incognito_profile(profile_id),
        Some(&profile),
        facts.dark,
        source,
        None,
        facts.adapt_text_to_color,
    )
}

/// `ThemeScope` (`ThemeScope.tsx:11-23`): build `body` under `theme`, the glass look of the settings and the
/// toolbar row. A `page` scope sets the page theme, which wins over the window theme.
pub fn theme_scope<R>(
    page: bool,
    theme: Rc<Theme>,
    facts: ThemeFacts,
    body: impl FnOnce() -> R,
) -> R {
    let glass = LIQUID_GLASS && facts.glass;
    let last = glass_look();
    set_glass_look(GlassLook {
        controls: glass,
        panes: glass,
        tint: facts.tint,
    });
    let row = ToolbarRowKind::of(facts.compact_toolbar);
    let built = if page {
        with_page_theme(theme, || with_toolbar_row(row, body))
    } else {
        with_theme_override(theme, || with_toolbar_row(row, body))
    };
    set_glass_look(last);
    built
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::TOOLBAR_ROWS;
    use crate::ui::theme::{use_theme, use_toolbar_row};

    #[test]
    fn the_scope_sets_the_theme_and_the_row_only_while_it_builds() {
        let light = ThemeFacts {
            dark: false,
            compact_toolbar: true,
            tint: 0.3,
            ..ThemeFacts::default()
        };
        let theme = profile_theme("profile-1", light);
        assert!(!theme.dark);
        let (dark, row, look) = theme_scope(false, Rc::clone(&theme), light, || {
            (use_theme().dark, use_toolbar_row(), glass_look())
        });
        assert!(!dark);
        assert_eq!(row, TOOLBAR_ROWS[1]);
        assert_eq!((look.controls, look.panes, look.tint), (false, false, 0.3));
        assert_eq!(
            use_toolbar_row(),
            TOOLBAR_ROWS[0],
            "the row goes back after the scope"
        );
        assert!(
            profile_theme("incognito:window-1@profile-1", light).dark,
            "incognito is dark"
        );
    }
}
