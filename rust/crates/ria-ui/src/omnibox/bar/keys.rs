// Ported from ardia apps/browser/src/components/omnibox/omniboxKeys.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The key table of the bar field and the key handler.
//!
//! Changes from Ardia:
//! - The handler returns what the bar must do ([`KeyAction`]) in place of calling the bar; the bar applies it.
//!   `cancelBang` is the bar's, before it applies the action.
//! - A Rune field gets every key first ([`rune::El::on_input_key`]); [`listed`] is the table check that
//!   `keyDownEvents` makes natively, so a key off the table goes on to the editor.
//! - `dispositionFor` of `state/omnibox/openFromBar.ts` is here: the bar is its only caller.
//! - `PASTED_TYPES` is not ported: a Rune field pastes plain text only.

use ria_core::omnibox::suggestion::Suggestion;
use ria_core::search::site_search::{
    SearchScope, SiteSearchKey, SiteSearchKeyModifiers, SiteSearchKeyState, site_search_key,
};
use ria_state::omnibox::{ClosePanelToHeroBarReason, Disposition};
use rune::{Key, KeyEvent};

use super::bar_text::{BarEvent, BarText};
use crate::omnibox::suggestions::rows::is_removable;

/// The modifiers of a key, by the names of the web: `meta` is ⌘ on the Mac.
pub type Modifiers = SiteSearchKeyModifiers;

/// One key of the table: a key name and the modifiers it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySpec {
    pub key: &'static str,
    pub shift: bool,
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
}

const fn spec(key: &'static str) -> KeySpec {
    KeySpec {
        key,
        shift: false,
        ctrl: false,
        meta: false,
        alt: false,
    }
}

/// `BASE_KEYS` (`omniboxKeys.ts:8-23`).
const BASE_KEYS: [KeySpec; 14] = [
    spec("Escape"),
    spec("ArrowUp"),
    spec("ArrowDown"),
    spec("PageUp"),
    spec("PageDown"),
    spec("Tab"),
    KeySpec {
        shift: true,
        ..spec("Tab")
    },
    KeySpec {
        ctrl: true,
        ..spec("n")
    },
    KeySpec {
        ctrl: true,
        ..spec("p")
    },
    KeySpec {
        meta: true,
        ..spec("Enter")
    },
    KeySpec {
        alt: true,
        ..spec("Enter")
    },
    KeySpec {
        shift: true,
        ..spec("Enter")
    },
    KeySpec {
        ctrl: true,
        ..spec("Enter")
    },
    KeySpec {
        ctrl: true,
        shift: true,
        ..spec("Enter")
    },
];

/// `barKeyDownEvents` (`omniboxKeys.ts:24-29`): Backspace joins in a scope, Shift+Delete on a removable row.
pub fn bar_key_down_events(scope_asks_for_backspace: bool, removable: bool) -> Vec<KeySpec> {
    let mut keys = BASE_KEYS.to_vec();
    if scope_asks_for_backspace {
        keys.push(spec("Backspace"));
    } else if removable {
        keys.push(KeySpec {
            shift: true,
            ..spec("Delete")
        });
    }
    keys
}

/// The web name and the modifiers of a Rune key; `None` for a key the table never lists.
pub fn key_name(ev: &KeyEvent) -> Option<(String, Modifiers)> {
    let name = match &ev.key {
        Key::Escape => "Escape".to_owned(),
        Key::Up => "ArrowUp".to_owned(),
        Key::Down => "ArrowDown".to_owned(),
        Key::PageUp => "PageUp".to_owned(),
        Key::PageDown => "PageDown".to_owned(),
        Key::Tab => "Tab".to_owned(),
        Key::Enter => "Enter".to_owned(),
        Key::Backspace => "Backspace".to_owned(),
        Key::Delete => "Delete".to_owned(),
        Key::Text(t) => t.to_lowercase(),
        _ => return None,
    };
    let m = ev.mods;
    // Off the Mac Rune sets `cmd` with Ctrl, so ⌘ is the logo key there.
    let meta = if cfg!(target_os = "macos") {
        m.cmd
    } else {
        m.logo
    };
    Some((
        name,
        Modifiers {
            shift: m.shift,
            alt: m.alt,
            meta,
            ctrl: m.ctrl,
        },
    ))
}

/// Whether the table lists the key with exactly these modifiers, as `keyDownEvents` matches.
pub fn listed(table: &[KeySpec], key: &str, m: Modifiers) -> bool {
    table.iter().any(|s| {
        s.key == key && s.shift == m.shift && s.ctrl == m.ctrl && s.meta == m.meta && s.alt == m.alt
    })
}

/// `dispositionFor` (`openFromBar.ts:15-20`): ⌥ splits, ⌘ opens a tab, ⇧ a window.
pub fn disposition_for(m: Modifiers) -> Disposition {
    if m.alt {
        Disposition::Split
    } else if m.meta {
        Disposition::NewTab
    } else if m.shift {
        Disposition::NewWindow
    } else {
        Disposition::Current
    }
}

/// What the key handler reads (`BarKeyContext`, `omniboxKeys.ts:33-52`).
#[derive(Clone, Copy, Debug)]
pub struct KeyContext<'a> {
    pub bar: &'a BarText,
    pub hero: bool,
    pub shown_completion: &'a str,
    /// The text the bar acts on: the preview while one shows, else the typed text.
    pub input: &'a str,
    pub item_count: usize,
    pub selected_index: usize,
    pub previewing: bool,
    pub current: Option<&'a Suggestion>,
    pub tab_scope: Option<&'a SearchScope>,
    pub rows_held: bool,
}

/// What a key asks the bar to do.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyAction {
    Event(BarEvent),
    ReleaseRows,
    /// `onDone(reason)`.
    Done(ClosePanelToHeroBarReason),
    Reset,
    RemoveRow(String),
    ForceSearch,
    Go(String, Disposition),
    /// Choose the current row by Enter, with a disposition.
    Choose(Disposition),
}

/// `barKeyDown` (`omniboxKeys.ts:54-90`).
pub fn bar_key_down(key: &str, m: Modifiers, k: &KeyContext<'_>) -> Option<KeyAction> {
    match key {
        "Escape" => Some(escape_action(k)),
        "ArrowDown" => Some(move_by(k, 1)),
        "ArrowUp" => Some(move_by(k, -1)),
        "n" if m.ctrl => Some(move_by(k, 1)),
        "p" if m.ctrl => Some(move_by(k, -1)),
        "PageUp" => Some(navigate(k, 0)),
        "PageDown" => Some(navigate(k, k.item_count.saturating_sub(1))),
        "Delete" if m.shift => remove_action(k),
        "Tab" if !m.ctrl => scope_key_action(key, m, k),
        "Backspace" => scope_key_action(key, m, k),
        "Enter" => enter_action(m, k),
        _ => None,
    }
}

/// Selects row `index`, or releases held rows first (`Omnibox.tsx:211`).
fn navigate(k: &KeyContext<'_>, index: usize) -> KeyAction {
    if k.rows_held {
        KeyAction::ReleaseRows
    } else {
        KeyAction::Event(BarEvent::Selected { index })
    }
}

/// Moves the selection by `delta`, wrapping around the row count.
fn move_by(k: &KeyContext<'_>, delta: isize) -> KeyAction {
    let n = k.item_count;
    let index = if n == 0 {
        0
    } else {
        (k.selected_index as isize + delta).rem_euclid(n as isize) as usize
    };
    navigate(k, index)
}

/// Escape (`omniboxKeys.ts:65-71`): leave a preview, leave a scope, close the panel, drop the completion, reset.
fn escape_action(k: &KeyContext<'_>) -> KeyAction {
    if k.previewing {
        KeyAction::Event(BarEvent::Selected { index: 0 })
    } else if k.bar.scope.is_some() {
        KeyAction::Event(BarEvent::LeftScope { restore: None })
    } else if !k.hero {
        KeyAction::Done(ClosePanelToHeroBarReason::Escape)
    } else if !k.shown_completion.is_empty() {
        KeyAction::Event(BarEvent::CompletionDropped)
    } else {
        KeyAction::Reset
    }
}

/// Shift+Delete removes the selected removable row.
fn remove_action(k: &KeyContext<'_>) -> Option<KeyAction> {
    match k.current {
        Some(Suggestion::Page { url, .. }) if is_removable(k.current) => {
            Some(KeyAction::RemoveRow(url.clone()))
        }
        _ => None,
    }
}

/// Tab and Backspace: enter, leave or accept a scope; a Tab that does none moves the selection.
fn scope_key_action(key: &str, m: Modifiers, k: &KeyContext<'_>) -> Option<KeyAction> {
    let bar = k.bar;
    let state = SiteSearchKeyState {
        typed: &bar.typed,
        completion: k.shown_completion,
        scope: bar.scope.as_ref(),
        offered: k.tab_scope,
        scope_from: &bar.scope_from,
    };
    let event = match site_search_key(key, &m, &state) {
        Some(SiteSearchKey::Enter { scope, from }) => BarEvent::EnteredScope {
            scope: scope.clone(),
            from,
        },
        Some(SiteSearchKey::Leave { text }) => BarEvent::LeftScope {
            restore: Some(text.to_owned()),
        },
        Some(SiteSearchKey::Accept { text }) => BarEvent::TabAccepted { text },
        None if key == "Tab" => return Some(move_by(k, if m.shift { -1 } else { 1 })),
        None => return None,
    };
    Some(KeyAction::Event(event))
}

/// Enter with modifiers: force a search, complete a word to a `.com` address, or choose with a disposition.
fn enter_action(m: Modifiers, k: &KeyContext<'_>) -> Option<KeyAction> {
    let input = k.input.trim();
    if m.meta && m.shift {
        return Some(KeyAction::ForceSearch);
    }
    if m.ctrl && is_bare_word(input) {
        let disposition = if m.shift {
            Disposition::NewWindow
        } else {
            Disposition::Current
        };
        return Some(KeyAction::Go(
            format!("https://www.{input}.com"),
            disposition,
        ));
    }
    (m.meta || m.alt || m.shift).then(|| KeyAction::Choose(disposition_for(m)))
}

/// `!/[\s./:]/.test(input)` on a non-empty input.
fn is_bare_word(input: &str) -> bool {
    !input.is_empty()
        && !input.contains(|c: char| c.is_whitespace() || matches!(c, '.' | '/' | ':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(bar: &BarText) -> KeyContext<'_> {
        KeyContext {
            bar,
            hero: false,
            shown_completion: "",
            input: &bar.typed,
            item_count: 3,
            selected_index: 0,
            previewing: false,
            current: None,
            tab_scope: None,
            rows_held: false,
        }
    }

    fn none() -> Modifiers {
        Modifiers::default()
    }

    #[test]
    fn arrows_and_ctrl_n_p_wrap_around_the_rows() {
        let bar = BarText::default();
        let k = context(&bar);
        let ctrl = Modifiers {
            ctrl: true,
            ..none()
        };
        let at = |i| Some(KeyAction::Event(BarEvent::Selected { index: i }));
        assert_eq!(bar_key_down("ArrowUp", none(), &k), at(2));
        assert_eq!(bar_key_down("p", ctrl, &k), at(2));
        assert_eq!(bar_key_down("n", ctrl, &k), at(1));
        assert_eq!(bar_key_down("PageDown", none(), &k), at(2));
        assert_eq!(bar_key_down("PageUp", none(), &k), at(0));
        let held = KeyContext {
            rows_held: true,
            ..k
        };
        assert_eq!(
            bar_key_down("ArrowDown", none(), &held),
            Some(KeyAction::ReleaseRows)
        );
    }

    #[test]
    fn escape_leaves_the_preview_then_the_scope_then_closes() {
        let bar = BarText::default();
        let k = context(&bar);
        let previewing = KeyContext {
            previewing: true,
            ..k
        };
        assert_eq!(
            bar_key_down("Escape", none(), &previewing),
            Some(KeyAction::Event(BarEvent::Selected { index: 0 }))
        );
        assert_eq!(
            bar_key_down("Escape", none(), &k),
            Some(KeyAction::Done(ClosePanelToHeroBarReason::Escape))
        );
        let hero = KeyContext { hero: true, ..k };
        assert_eq!(
            bar_key_down("Escape", none(), &hero),
            Some(KeyAction::Reset)
        );
    }

    #[test]
    fn enter_with_modifiers_searches_goes_or_chooses() {
        let bar = BarText {
            typed: "ria".into(),
            ..BarText::default()
        };
        let k = context(&bar);
        let ctrl = Modifiers {
            ctrl: true,
            ..none()
        };
        assert_eq!(
            bar_key_down("Enter", ctrl, &k),
            Some(KeyAction::Go(
                "https://www.ria.com".into(),
                Disposition::Current
            ))
        );
        let cmd_shift = Modifiers {
            meta: true,
            shift: true,
            ..none()
        };
        assert_eq!(
            bar_key_down("Enter", cmd_shift, &k),
            Some(KeyAction::ForceSearch)
        );
        let alt = Modifiers {
            alt: true,
            ..none()
        };
        assert_eq!(
            bar_key_down("Enter", alt, &k),
            Some(KeyAction::Choose(Disposition::Split))
        );
    }

    #[test]
    fn the_table_adds_backspace_in_a_scope_and_shift_delete_on_a_removable_row() {
        let shift = Modifiers {
            shift: true,
            ..none()
        };
        assert!(listed(
            &bar_key_down_events(true, true),
            "Backspace",
            none()
        ));
        assert!(!listed(&bar_key_down_events(true, true), "Delete", shift));
        assert!(listed(&bar_key_down_events(false, true), "Delete", shift));
        assert!(!listed(&bar_key_down_events(false, false), "Enter", none()));
    }
}
