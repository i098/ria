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
//! - `consentKeyDown` is split by key (Space, Tab) into helpers, so each function stays small (issue #85).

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

/// `consentKeyDown` (consentKeys.ts:13-28): the next state and the button to press.
pub fn consent_key_down(
    state: ConsentKeyState,
    e: &KeyEvent,
    can_install: bool,
) -> (ConsentKeyState, Option<ConsentButton>) {
    if shortcut(e) {
        return (state, None);
    }
    match &e.key {
        Key::Escape => (state, (!e.mods.shift).then_some(ConsentButton::Cancel)),
        Key::Text(t) if t == " " => space_press(state, e, can_install),
        Key::Tab => (tab(state, e.mods.shift, can_install), None),
        _ => (state, None),
    }
}

/// Alt, Ctrl or Command makes the key a shortcut of the window (consentKeys.ts:15).
fn shortcut(e: &KeyEvent) -> bool {
    e.mods.alt || e.mods.ctrl || e.mods.cmd
}

/// Space (consentKeys.ts:17-21): the selected action, once per hold.
fn space_press(
    state: ConsentKeyState,
    e: &KeyEvent,
    can_install: bool,
) -> (ConsentKeyState, Option<ConsentButton>) {
    if e.mods.shift || state.space_down {
        return (state, None);
    }
    let press = match state.selected {
        Some(ConsentButton::Install) if !can_install => None,
        selected => selected,
    };
    (
        ConsentKeyState {
            space_down: true,
            ..state
        },
        press,
    )
}

/// Tab and Shift+Tab (consentKeys.ts:22-27): the next or the previous action, without a disabled confirmation.
fn tab(state: ConsentKeyState, back: bool, can_install: bool) -> ConsentKeyState {
    let order = [ConsentButton::Cancel, ConsentButton::Install];
    let len = 1 + usize::from(can_install);
    let at = state
        .selected
        .and_then(|s| order[..len].iter().position(|b| *b == s));
    let next = match (at, back) {
        (None, true) => len - 1,
        (None, false) => 0,
        (Some(at), true) => (at + len - 1) % len,
        (Some(at), false) => (at + 1) % len,
    };
    ConsentKeyState {
        selected: Some(order[next]),
        ..state
    }
}

/// `CONSENT_KEYS` (consentKeys.ts:7): Escape, Tab and Space reach the key area, and it takes each of them.
fn takes_key(e: &KeyEvent) -> bool {
    matches!(&e.key, Key::Escape | Key::Tab) || matches!(&e.key, Key::Text(t) if t == " ")
}

/// `consentKeyUp` (consentKeys.ts:30).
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

/// `close` (PluginConsentSheet.tsx:28-30): the sheet goes only when the owner accepts the request ID.
fn close<S: Host>(s: &mut S, owner: ConsentOwner, id: u64) {
    if with_consent(|c| c.fixture.dismiss_as(owner, id)) {
        closed(s);
    }
}

/// `confirm` (PluginConsentSheet.tsx:31-33).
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

/// `PluginConsentSheet` (PluginConsentSheet.tsx:16-83) for `request`, answered as `owner`.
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
                "plugin-consent-cancel",
                selected == Some(ConsentButton::Cancel),
                Push::new("Cancel").build(&theme, move |s: &mut S| close(s, owner, id)),
            ),
            ring(
                "plugin-consent-install",
                selected == Some(ConsentButton::Install),
                Push::new(button)
                    .kind(PushKind::Primary)
                    .disabled(changed)
                    .build(&theme, move |s: &mut S| confirm(s, owner, id)),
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
            let pressed = with_consent(|c| {
                let keys = c.keys_for(&key_down);
                let (next, pressed) = consent_key_down(*keys, e, can_install);
                *keys = next;
                pressed
            });
            if let Some(button) = pressed {
                press(s, owner, id, button);
            }
            takes_key(e)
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

/// `Ring` (PluginConsentSheet.tsx:85-87): the accent ring of the selected action, clear when it is not selected.
fn ring(key: &'static str, on: bool, child: El) -> El {
    let theme = use_theme();
    el().key(key)
        .radius(radius(RadiusName::Control) + RING * 2.0)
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
    use rune::{Cx, Env, Mods, Runtime, TextEdit};

    use super::*;
    use crate::host::{StripAction, StripTab, TabAction, Ui};
    use crate::plugins::consent::ask;
    use crate::plugins::consent::fixture::plugin_consent_fixture;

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
        let (s, press) = consent_key_down(fresh, &key(Key::Tab, true), true);
        assert_eq!((s.selected, press), (Some(ConsentButton::Install), None));
        let (s, _) = consent_key_down(s, &key(Key::Tab, false), true);
        assert_eq!(s.selected, Some(ConsentButton::Cancel));
        let (s, _) = consent_key_down(s, &key(Key::Tab, true), true);
        assert_eq!(s.selected, Some(ConsentButton::Install));
        let (s, _) = consent_key_down(fresh, &key(Key::Tab, true), false);
        assert_eq!(s.selected, Some(ConsentButton::Cancel));
        let (_, press) = consent_key_down(fresh, &key(Key::Escape, false), false);
        assert_eq!(press, Some(ConsentButton::Cancel));
        let (_, press) = consent_key_down(fresh, &key(Key::Escape, true), false);
        assert_eq!(press, None, "Shift+Escape does nothing");
    }

    #[test]
    fn alt_ctrl_and_cmd_keys_do_nothing() {
        let fresh = ConsentKeyState::default();
        for mods in [
            Mods {
                alt: true,
                ..Mods::default()
            },
            Mods {
                ctrl: true,
                ..Mods::default()
            },
            Mods {
                cmd: true,
                ..Mods::default()
            },
        ] {
            let e = KeyEvent {
                key: Key::Escape,
                mods,
            };
            assert_eq!(consent_key_down(fresh, &e, true), (fresh, None));
        }
    }

    #[test]
    fn space_presses_once_until_release() {
        let selected = ConsentKeyState {
            selected: Some(ConsentButton::Install),
            space_down: false,
        };
        let (down, press) = consent_key_down(selected, &space(), true);
        assert_eq!(press, Some(ConsentButton::Install));
        let (_, repeat) = consent_key_down(down, &space(), true);
        assert_eq!(repeat, None, "a held Space does not press again");
        let up = consent_key_up(down, &space());
        let (_, press) = consent_key_down(up, &space(), true);
        assert_eq!(press, Some(ConsentButton::Install));
        let (_, press) = consent_key_down(selected, &space(), false);
        assert_eq!(press, None, "a changed listing has no confirmation");
    }

    // The sheet in the real runtime, headless: the overlay layer of the shell over a control of the page.

    const KEYS: &str = "plugin-consent-keys";

    #[derive(Default)]
    struct State {
        ui: Ui,
        address: TextEdit,
        presses: u32,
    }

    impl Host for State {
        fn ui(&self) -> &Ui {
            &self.ui
        }
        fn ui_mut(&mut self) -> &mut Ui {
            &mut self.ui
        }
        fn address(&self) -> &TextEdit {
            &self.address
        }
        fn address_mut(&mut self) -> &mut TextEdit {
            &mut self.address
        }
        fn can_go_back(&self) -> bool {
            false
        }
        fn can_go_forward(&self) -> bool {
            false
        }
        fn tabs(&self) -> Vec<StripTab> {
            Vec::new()
        }
        fn strip(&mut self, _: StripAction) {}
        fn tab(&mut self, _: TabAction) {}
    }

    /// A control of the page, then the overlay layer, as the browser window stacks them.
    fn window(state: &State, cx: &mut Cx<State>) -> El {
        col()
            .w_full()
            .h_full()
            .child(
                el().key("behind")
                    .w(200.0)
                    .h(40.0)
                    .role("button")
                    .on_press(|s: &mut State| s.presses += 1),
            )
            .child(crate::shell::overlay(state, true, cx))
    }

    fn settle(rt: &mut Runtime<State>) {
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
    }

    /// A window that shows the sheet, as `RIA_OPEN=plugin-consent` opens it.
    fn open(changed: bool) -> Runtime<State> {
        with_consent(|c| {
            c.fixture = plugin_consent_fixture(changed);
            c.keys = Default::default();
        });
        let mut state = State::default();
        state.ui.open(Route::PluginConsent);
        let mut rt = Runtime::new(state, window, (800.0, 700.0), Env::new(true, 1.0));
        settle(&mut rt);
        rt
    }

    /// A key pressed and released.
    fn tap(rt: &mut Runtime<State>, of: Key, shift: bool) {
        rt.key(key(of.clone(), shift));
        settle(rt);
        rt.key_up(key(of, shift));
        settle(rt);
    }

    fn focus(rt: &mut Runtime<State>) -> Option<String> {
        let mut focused = None;
        rt.update(|_, tx| focused = tx.focused().map(str::to_owned));
        focused
    }

    /// A press at the centre of the element keyed `at`.
    fn click(rt: &mut Runtime<State>, at: &str) {
        let (x, y) = rt
            .find(at)
            .unwrap_or_else(|| panic!("nothing is keyed {at}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        settle(rt);
        rt.pointer_up(x, y);
        settle(rt);
    }

    fn request() -> Option<ConsentRequest> {
        with_consent(|c| c.fixture.consent.clone())
    }

    fn approved() -> Option<String> {
        with_consent(|c| c.fixture.approved.clone())
    }

    fn selected() -> Option<ConsentButton> {
        with_consent(|c| c.keys.1.selected)
    }

    fn shows_sheet(rt: &Runtime<State>) -> bool {
        rt.state.ui.overlays.contains(&Route::PluginConsent)
    }

    #[test]
    fn the_sheet_takes_focus_and_keeps_it_while_tab_selects_an_action() {
        let mut rt = open(false);
        assert!(focus(&mut rt).is_some_and(|k| k.ends_with(KEYS)));
        assert_eq!(selected(), None);
        tap(&mut rt, Key::Tab, false);
        assert_eq!(selected(), Some(ConsentButton::Cancel));
        tap(&mut rt, Key::Tab, false);
        assert_eq!(selected(), Some(ConsentButton::Install));
        tap(&mut rt, Key::Tab, true);
        assert_eq!(selected(), Some(ConsentButton::Cancel));
        assert!(focus(&mut rt).is_some_and(|k| k.ends_with(KEYS)));
        click(&mut rt, "behind");
        assert_eq!(
            rt.state.presses, 0,
            "the page behind the sheet takes no press"
        );
        assert!(shows_sheet(&rt), "a press outside does not close the sheet");
    }

    #[test]
    fn space_presses_the_selected_action_once_per_hold() {
        let mut rt = open(false);
        rt.key(space());
        settle(&mut rt);
        assert!(
            shows_sheet(&rt),
            "Space with no action selected does nothing"
        );
        tap(&mut rt, Key::Tab, false);
        rt.repeat_key(space());
        settle(&mut rt);
        assert!(
            shows_sheet(&rt),
            "a held Space does not press the action that Tab selects"
        );
        rt.key_up(space());
        rt.key(space());
        settle(&mut rt);
        assert_eq!(
            (request(), approved()),
            (None, None),
            "Space cancels after the release"
        );
        assert!(!shows_sheet(&rt));
    }

    #[test]
    fn space_confirms_the_selected_action_and_closes_the_sheet() {
        let mut rt = open(false);
        let hash = request().unwrap().hash;
        tap(&mut rt, Key::Tab, false);
        tap(&mut rt, Key::Tab, false);
        rt.key(space());
        settle(&mut rt);
        assert_eq!(approved().as_deref(), Some(hash.as_str()));
        assert_eq!(request(), None);
        assert!(!shows_sheet(&rt));
    }

    #[test]
    fn escape_cancels_and_shift_escape_does_nothing() {
        let mut rt = open(false);
        tap(&mut rt, Key::Escape, true);
        assert!(shows_sheet(&rt), "Shift+Escape keeps the sheet");
        tap(&mut rt, Key::Escape, false);
        assert_eq!((request(), approved()), (None, None));
        assert!(!shows_sheet(&rt));
        click(&mut rt, "behind");
        assert_eq!(rt.state.presses, 1, "the page takes presses again");
    }

    #[test]
    fn a_changed_listing_keeps_the_confirmation_off() {
        let mut rt = open(true);
        let before = request();
        tap(&mut rt, Key::Tab, false);
        assert_eq!(selected(), Some(ConsentButton::Cancel));
        tap(&mut rt, Key::Tab, true);
        assert_eq!(
            selected(),
            Some(ConsentButton::Cancel),
            "Tab never selects the confirmation"
        );
        click(&mut rt, "plugin-consent-install");
        assert_eq!(
            (request(), approved()),
            (before, None),
            "a press on the confirmation does nothing"
        );
        assert!(shows_sheet(&rt));
    }

    #[test]
    fn a_new_request_shows_the_sheet_with_no_action_selected() {
        let mut rt = open(false);
        tap(&mut rt, Key::Tab, false);
        assert_eq!(selected(), Some(ConsentButton::Cancel));
        rt.update(|s, _| ask(s, ConsentOwner::Onboarding));
        settle(&mut rt);
        assert_eq!(
            request().map(|r| r.id),
            Some(1),
            "a second ask changes nothing while a request is open"
        );
        tap(&mut rt, Key::Escape, false);
        assert!(!shows_sheet(&rt));
        // A change from outside a handler goes through `update`, or the next frame keeps the old view.
        rt.update(|s, _| ask(s, ConsentOwner::Onboarding));
        settle(&mut rt);
        assert!(shows_sheet(&rt));
        assert_eq!(selected(), None, "a new request ID remounts the sheet");
        assert!(focus(&mut rt).is_some_and(|k| k.ends_with(KEYS)));
        tap(&mut rt, Key::Tab, true);
        rt.key(space());
        settle(&mut rt);
        assert_eq!(request(), None, "onboarding answers its own request");
        assert!(!shows_sheet(&rt));
    }

    #[test]
    fn settings_shows_only_a_request_that_it_owns() {
        with_consent(|c| c.fixture = plugin_consent_fixture(false));
        let mut rt = Runtime::new(
            State::default(),
            |_, _| crate::plugins::consent::settings_sheet::view::<State>(),
            (800.0, 700.0),
            Env::new(true, 1.0),
        );
        settle(&mut rt);
        assert!(
            rt.find(KEYS).is_some(),
            "Settings owns the request of the fixture"
        );
        rt.update(|_, _| with_consent(|c| c.fixture.owner = ConsentOwner::Onboarding));
        settle(&mut rt);
        assert!(rt.find(KEYS).is_none(), "onboarding owns the request now");
    }
}
