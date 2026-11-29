// Ported from ardia apps/browser/src/components/settings/panes/Shortcuts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings Shortcuts pane (issue #279) and the screen of the route `settings-shortcuts`.
//!
//! Changes from Ardia:
//! - Until the Settings window draws real panes, the route draws the pane alone on the Settings window fill, in the
//!   theme of the Appearance setting, as the Appearance pane does.
//! - The pane's local state (`useState`, the refs and `shortcutsQuery`) is [`ShortcutsUi`] on the window's `Ui`,
//!   because the search field edits a `rune::TextEdit` of the host state.
//! - Rune has no unmount hook, so the reset that Ardia runs as the pane leaves (Shortcuts.tsx:74-77) runs as the
//!   pane mounts: a zero-size keyed element reports its first layout, and the pane starts with no recording and
//!   with the query that another screen left for it, else an empty one.
//! - Recording waits for the next key at the pane: the pane root takes focus and its `on_key` hands the key to
//!   [`ShortcutSource::record`], in place of the native `recordShortcut` bridge. Escape cancels.

pub mod clicks_section;
pub mod keyboard_section;
pub mod placeholder;
pub mod shortcut_field;

use std::time::Instant;

use ria_state::settings::SettingsAppearance;
use rune::{Cx, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el};

use crate::commands::key_notation::{Shortcut, format_shortcut, is_mouse_key, same_shortcut};
use crate::host::Host;
use crate::settings::appearance::placeholder::{
    AppearanceSettingsSource, placeholder_appearance_settings, set_shortcuts_query, shortcuts_query,
};
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{begin_frame, use_settings_colors, with_settings_pane};
use crate::settings::index::SettingsPane;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};
use placeholder::{
    ShortcutSource, item_by_id, placeholder_shortcuts, seed_shortcuts_ui, set_mouse_shortcut,
    set_shortcut_override,
};

/// The key of the pane root, which takes focus while a field records.
pub const PANE_KEY: &str = "settings-shortcuts";

/// `Filter` (Shortcuts.tsx:24).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Customized,
    Conflicts,
}

/// The pane's state while it shows (Shortcuts.tsx:66-71).
#[derive(Clone, Default)]
pub struct ShortcutsUi {
    /// `shortcutsQuery` of state/settings/searchState.
    pub query: TextEdit,
    pub filter: Filter,
    /// The id of the command whose key field waits for a key.
    pub recording: Option<String>,
    /// The search by keys waits for a key.
    pub key_searching: bool,
    /// `keySearchEndedAt`.
    pub key_search_ended_at: Option<Instant>,
}

/// The screen of the route `settings-shortcuts`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let dark = match placeholder_appearance_settings().settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Shortcuts, || {
            col()
                .key(PANE_KEY)
                .w_full()
                .h_full()
                .fill(use_settings_colors().window_fill)
                .focusable(true)
                .no_focus_ring()
                .on_key(take_key::<S>)
                .on_middle_press(|s: &mut S, _: &mut Tx| {
                    let ui = &mut s.ui_mut().shortcuts;
                    if ui.recording.is_some() || ui.key_searching {
                        finish_recording(
                            ui,
                            Some(Shortcut::new("mouse:middle", [])),
                            Instant::now(),
                        );
                    }
                })
                .child(mount_effect::<S>())
                .child(
                    col()
                        .w_full()
                        .h_full()
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(
                            col()
                                .w_full()
                                .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                                .padding(space::XXL)
                                .pb(settings_layout::PANE_BOTTOM)
                                .child(shortcuts_pane::<S>(state)),
                        ),
                )
        })
    })
}

/// `ShortcutsPane` (Shortcuts.tsx:50-57).
pub fn shortcuts_pane<S: Host>(state: &S) -> El {
    col()
        .children(keyboard_section::keyboard_section::<S>(state))
        .children(clicks_section::clicks_section::<S>())
}

/// Runs [`mount`] once each time the pane mounts (Rune reports a keyed element's first layout once).
fn mount_effect<S: Host>() -> El {
    el().key("settings-shortcuts-mount")
        .w(0.0)
        .h(0.0)
        .pin(Some(0.0), Some(0.0), None, None)
        .on_layout_tx(|s: &mut S, _, _: &mut Tx| {
            let ui = s.ui_mut();
            let pending = std::mem::take(&mut ui.settings.search.shortcuts_query);
            mount(&mut ui.shortcuts, pending);
        })
}

/// The pane starts fresh, with the query that a screen left for it (Shortcuts.tsx:74-77 run at mount).
pub fn mount(ui: &mut ShortcutsUi, pending: String) {
    let left = shortcuts_query();
    set_shortcuts_query(String::new());
    let query = if left.is_empty() { pending } else { left };
    *ui = ShortcutsUi {
        query: TextEdit::new(&query),
        ..ShortcutsUi::default()
    };
    seed_shortcuts_ui(ui);
}

/// The key that a recording or a key search waits for; any other key goes on.
fn take_key<S: Host>(s: &mut S, key: &KeyEvent, _: &mut Tx) -> bool {
    let ui = &mut s.ui_mut().shortcuts;
    if (ui.recording.is_none() && !ui.key_searching) || matches!(key.key, Key::Modifier { .. }) {
        return false;
    }
    let combo = if key.key == Key::Escape {
        None
    } else {
        placeholder_shortcuts().record(key)
    };
    finish_recording(ui, combo, Instant::now());
    true
}

/// The end of `record` and `searchKeys` (Shortcuts.tsx:84-105): a key search makes the combo the query; a
/// recording saves it as the command's override, or as its mouse shortcut when the command takes one.
pub fn finish_recording(ui: &mut ShortcutsUi, combo: Option<Shortcut>, now: Instant) {
    if ui.key_searching {
        ui.key_searching = false;
        ui.key_search_ended_at = Some(now);
        if let Some(combo) = combo {
            ui.query.replace_text(format_shortcut(&combo));
        }
        return;
    }
    let (Some(id), Some(combo)) = (ui.recording.take(), combo) else {
        return;
    };
    if is_mouse_key(&combo.key) {
        if item_by_id(&id).is_some_and(|item| item.remappable && item.mouse_bindable) {
            set_mouse_shortcut(&id, Some(&combo));
        }
        return;
    }
    let resolved = placeholder_shortcuts().resolved();
    let is_default = resolved
        .defaults_of(&id)
        .first()
        .is_some_and(|default| same_shortcut(&combo, default));
    set_shortcut_override(&id, (!is_default).then_some(&combo));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::key_notation::parse_shortcut;
    use std::time::Duration;

    #[test]
    fn a_recorded_default_clears_the_override_and_a_new_combo_saves_it() {
        let mut ui = ShortcutsUi {
            recording: Some("newTab".into()),
            ..Default::default()
        };
        finish_recording(&mut ui, Some(parse_shortcut("⌥⌘K")), Instant::now());
        assert_eq!(
            placeholder_shortcuts().resolved().keys_of("newTab"),
            [parse_shortcut("⌥⌘K")]
        );
        ui.recording = Some("newTab".into());
        finish_recording(&mut ui, Some(parse_shortcut("⌘T")), Instant::now());
        assert!(!placeholder::overrides().contains_key("newTab"));
        assert!(ui.recording.is_none());
    }

    #[test]
    fn a_key_search_puts_the_combo_in_the_query_and_a_quick_second_press_is_ignored() {
        let mut ui = ShortcutsUi {
            key_searching: true,
            ..ShortcutsUi::default()
        };
        let ended = Instant::now();
        finish_recording(&mut ui, Some(parse_shortcut("⇧⌘T")), ended);
        assert_eq!(ui.query.text, "⇧⌘T");
        assert!(!keyboard_section::may_start_key_search(
            &ui,
            ended + Duration::from_millis(599)
        ));
        assert!(keyboard_section::may_start_key_search(
            &ui,
            ended + Duration::from_millis(600)
        ));
    }
}
