// Ported from ardia apps/browser/src/components/plugins/PluginConsentSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginConsentSheet`: the title, the permission lines or the changed-plugin warning, and Cancel and the
//! confirmation, with the keys of `state/plugins/consentKeys.ts`.
//!
//! Changes from Ardia:
//! - The key state lives in the module state ([`super::with_consent`]) and resets when the sheet's key changes, as a
//!   React remount does.
//! - Every key that the key area takes is consumed; Ardia lists them in `keyDownEvents`.

use rune::{El, Key, KeyEvent, ScrollSpec, col, el, row};

use super::fixture::{ConsentContext, ConsentOwner, ConsentRequest, consent_lines};
use super::with_consent;
use crate::host::Host;
use crate::route::Route;
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{RadiusName, WeightName, ink, radius, space, use_theme};

/// `ConsentButton` (consentKeys.ts:1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsentButton {
    Cancel,
    Install,
}

/// `ConsentKeyState` (consentKeys.ts:3); the default is `FRESH_CONSENT_KEYS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsentKeyState {
    pub selected: Option<ConsentButton>,
    pub space_down: bool,
}

/// `consentKeyDown` (consentKeys.ts:13-30): the next state, the button to press, and whether the key area takes the key.
pub fn consent_key_down(
    state: ConsentKeyState,
    e: &KeyEvent,
    can_install: bool,
) -> (ConsentKeyState, Option<ConsentButton>, bool) {
    if e.mods.alt || e.mods.ctrl || e.mods.cmd {
        return (state, None, false);
    }
    match &e.key {
        Key::Escape if e.mods.shift => (state, None, false),
        Key::Escape => (state, Some(ConsentButton::Cancel), true),
        Key::Text(t) if t == " " => {
            if e.mods.shift || state.space_down {
                return (state, None, true);
            }
            let press = match state.selected {
                Some(ConsentButton::Install) if !can_install => None,
                selected => selected,
            };
            let next = ConsentKeyState {
                space_down: true,
                ..state
            };
            (next, press, true)
        }
        Key::Tab => {
            let order: &[ConsentButton] = if can_install {
                &[ConsentButton::Cancel, ConsentButton::Install]
            } else {
                &[ConsentButton::Cancel]
            };
            let at = state
                .selected
                .and_then(|s| order.iter().position(|b| *b == s));
            let next = match (at, e.mods.shift) {
                (None, true) => order.len() - 1,
                (None, false) => 0,
                (Some(at), true) => (at + order.len() - 1) % order.len(),
                (Some(at), false) => (at + 1) % order.len(),
            };
            let next = ConsentKeyState {
                selected: Some(order[next]),
                ..state
            };
            (next, None, true)
        }
        _ => (state, None, false),
    }
}

/// `consentKeyUp` (consentKeys.ts:32).
pub fn consent_key_up(state: ConsentKeyState, e: &KeyEvent) -> ConsentKeyState {
    match &e.key {
        Key::Text(t) if t == " " => ConsentKeyState {
            space_down: false,
            ..state
        },
        _ => state,
    }
}

const RING: f32 = 2.0;
const TITLE_ICON: f32 = 28.0;
const LINE_ICON: f32 = 18.0;

/// The key of the sheet of `request`: a new request ID or hash remounts it (SettingsConsentSheet.tsx:17).
pub fn sheet_key(request: &ConsentRequest) -> String {
    format!("plugin-consent-{}:{}", request.id, request.hash)
}

/// `close` (PluginConsentSheet.tsx:27-29): the sheet goes only when the owner accepts the request ID.
fn close<S: Host>(s: &mut S, owner: ConsentOwner, id: u64) {
    if with_consent(|c| c.fixture.dismiss_as(owner, id)) {
        closed(s);
    }
}

/// `confirm` (PluginConsentSheet.tsx:30-32).
fn confirm<S: Host>(s: &mut S, owner: ConsentOwner, id: u64) {
    if with_consent(|c| c.fixture.confirm_as(owner, id)) {
        closed(s);
    }
}

/// `onClosed`: the overlay route goes with the request.
fn closed<S: Host>(s: &mut S) {
    s.ui_mut()
        .overlays
        .retain(|shown| *shown != Route::PluginConsent);
}

fn press<S: Host>(s: &mut S, owner: ConsentOwner, id: u64, button: ConsentButton) {
    match button {
        ConsentButton::Cancel => close(s, owner, id),
        ConsentButton::Install => confirm(s, owner, id),
    }
}

/// `PluginConsentSheet` (PluginConsentSheet.tsx:16-81) for `request`, answered as `owner`.
pub fn view<S: Host>(request: &ConsentRequest, owner: ConsentOwner) -> El {
    let theme = use_theme();
    let key = sheet_key(request);
    let (listing, verb, control_off, moves, selected) = with_consent(|c| {
        let selected = c.keys_for(&key).selected;
        let f = &c.fixture;
        (
            f.listing(&request.name).cloned(),
            f.verb(request),
            f.control_off,
            f.never_chosen,
            selected,
        )
    });
    let m = listing.as_ref().and_then(|l| l.manifest.as_ref());
    let changed = m.is_none() || listing.as_ref().map(|l| l.hash.as_str()) != Some(&request.hash);
    let (verb_title, button) = verb.words();
    let title = format!(
        "{verb_title} {}?",
        m.map_or(request.name.as_str(), |m| m.title.as_str())
    );
    let icon = el().size(TITLE_ICON, TITLE_ICON).center().child(symbol(
        m.and_then(|m| m.icon).unwrap_or("puzzlepiece.fill"),
        22.0,
        WeightName::Regular,
        theme.roles.icon,
    ));
    let subtitle = m
        .filter(|m| !m.description.is_empty())
        .map(|m| Subtitle::Text(m.description.clone()));
    let body = match m {
        Some(m) if !changed => {
            let context = ConsentContext {
                control_off,
                official: listing.as_ref().is_some_and(|l| l.official),
                moves_profiles: moves,
            };
            consent_lines(m, context)
                .into_iter()
                .map(|line| {
                    row()
                        .gap(space::M)
                        .child(el().size(LINE_ICON, LINE_ICON).center().child(symbol(
                            line.icon,
                            13.0,
                            WeightName::Regular,
                            theme.roles.icon,
                        )))
                        .child(Text::new(line.text).build().grow(1.0).min_w(0.0))
                })
                .collect()
        }
        _ => vec![
            Text::new("The plugin changed while this was open. Close this and try again.")
                .tone(|r| r.text_secondary)
                .build(),
        ],
    };
    let lines = col()
        .key("plugin-consent-lines")
        .w_full()
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(col().gap(space::S).padding(space::M).children(body));
    let id = request.id;
    let can_install = !changed;
    let actions = dialog_actions(
        None,
        None,
        vec![
            ring(
                selected == Some(ConsentButton::Cancel),
                Push::new("Cancel").build(&theme, move |s: &mut S| close(s, owner, id)),
            ),
            ring(
                selected == Some(ConsentButton::Install),
                Push::new(button)
                    .kind(PushKind::Primary)
                    .disabled(changed)
                    .build(&theme, move |s: &mut S| {
                        if can_install {
                            confirm(s, owner, id)
                        }
                    }),
            ),
        ],
    );
    let key_down = key.clone();
    let key_up = key.clone();
    let keys = col()
        .key("plugin-consent-keys")
        .w_full()
        .min_h(0.0)
        .shrink()
        .focusable(true)
        .autofocus()
        .no_focus_ring()
        .on_key(move |s: &mut S, e, _| {
            let (pressed, taken) = with_consent(|c| {
                let keys = c.keys_for(&key_down);
                let (next, pressed, taken) = consent_key_down(*keys, e, can_install);
                *keys = next;
                (pressed, taken)
            });
            if let Some(button) = pressed {
                press(s, owner, id, button);
            }
            taken
        })
        .on_key_up(move |_: &mut S, e, _| {
            with_consent(|c| {
                let keys = c.keys_for(&key_up);
                *keys = consent_key_up(*keys, e);
            });
            false
        })
        .child(dialog_title(&title, Some(icon), subtitle))
        .child(lines)
        .child(actions);
    el().key(key).w_full().h_full().child(
        sheet::<S>(SheetSize::M, false, move |s: &mut S, _| close(s, owner, id))
            .build("plugin-consent", || keys),
    )
}

/// `Ring` (PluginConsentSheet.tsx:83-85): the accent ring of the selected action, clear when it is not selected.
fn ring(on: bool, child: El) -> El {
    let theme = use_theme();
    el().radius(radius(RadiusName::Control) + RING * 2.0)
        .border(
            RING,
            if on {
                theme.roles.form_accent
            } else {
                ink::CLEAR
            },
        )
        .padding(RING)
        .mx(-RING * 2.0)
        .my(-RING * 2.0)
        .child(child)
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;

    fn key(key: Key, shift: bool) -> KeyEvent {
        KeyEvent {
            key,
            mods: Mods {
                shift,
                ..Mods::default()
            },
        }
    }

    fn space() -> KeyEvent {
        key(Key::Text(" ".into()), false)
    }

    #[test]
    fn tab_cycles_the_actions_and_skips_a_disabled_confirmation() {
        let fresh = ConsentKeyState::default();
        let (s, ..) = consent_key_down(fresh, &key(Key::Tab, true), true);
        assert_eq!(s.selected, Some(ConsentButton::Install));
        let (s, ..) = consent_key_down(s, &key(Key::Tab, false), true);
        assert_eq!(s.selected, Some(ConsentButton::Cancel));
        let (s, ..) = consent_key_down(fresh, &key(Key::Tab, true), false);
        assert_eq!(s.selected, Some(ConsentButton::Cancel));
        let (_, press, taken) = consent_key_down(fresh, &key(Key::Escape, false), false);
        assert_eq!((press, taken), (Some(ConsentButton::Cancel), true));
    }

    #[test]
    fn space_presses_once_until_release() {
        let selected = ConsentKeyState {
            selected: Some(ConsentButton::Install),
            space_down: false,
        };
        let (down, press, _) = consent_key_down(selected, &space(), true);
        assert_eq!(press, Some(ConsentButton::Install));
        let (_, repeat, _) = consent_key_down(down, &space(), true);
        assert_eq!(repeat, None);
        let up = consent_key_up(down, &space());
        assert_eq!(
            consent_key_down(up, &space(), true).1,
            Some(ConsentButton::Install)
        );
        assert_eq!(consent_key_down(selected, &space(), false).1, None);
    }
}
