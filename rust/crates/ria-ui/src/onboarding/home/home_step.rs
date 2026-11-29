// Ported from ardia apps/browser/src/components/onboarding/HomeStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `HomeStep`: the default browser question at question 0 and the external link question at question 1.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). [`system_status`] stands for
//!   `probeOnboardingSystem` of `state/onboarding/systemProbe`, [`seed_home_actions`] for the system calls of
//!   `state/app/appSettings`, and [`link_draft`] for `openLinksInLittleArdia` of `state/settings/settings`. The
//!   calls only record their simulated result here: nothing changes the system or the settings.
//! - The answers, the extras and the link draft live in this module per onboarding session, as the onboarding store
//!   is not ported yet; [`recorded_answers`] gives what Continue recorded.
//! - The probe and the default operation are timed: the step asks Rune to wake when each one is due.
//! - `RIA_ONBOARDING_HOME` picks a sample: `pending`, `default`, `trial`, `no-dock`, `busy` or `failed`.
//! - The app mark is drawn with Rune shapes in the colours of `assets/app-icon.png`, as Ria has no image asset.
//! - `dock.rectangle` is not in Ria's symbol set, so the Dock rows use `rectangle.bottomhalf.inset.filled`.

use std::cell::RefCell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{Cx, El, Shape, Tx, canvas, col, el, row};

use crate::host::Host;
use crate::onboarding::frame::choice_card::ChoiceCard;
use crate::onboarding::frame::choice_list::{ChoiceOption, choice_list, mock_focus};
use crate::onboarding::frame::option_card::{Control, OptionCard};
use crate::onboarding::frame::parts::{close, colors};
use crate::onboarding::frame::screen::{mock_panel, screen_settings};
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::with_flow;
use crate::onboarding::preview_kit::tokens::hx;
use crate::onboarding::preview_window::exports::PreviewId;
use crate::route::Route;
use crate::ui::controls::{CheckLook, CheckSize, Checkbox, ClickModifiers};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{TypeSize, WeightName, capsule, space, use_theme};

/// The product name in the step's text.
const APP: &str = "Ria";
/// `backgroundInstance` of `state/app/appSettings`: Ria runs no background instance yet.
const BACKGROUND_INSTANCE: bool = false;
/// The symbol of the Dock rows (see the module note).
const DOCK_SYMBOL: &str = "rectangle.bottomhalf.inset.filled";
/// How long the simulated system probe and default operation take.
const PROBE: Duration = Duration::from_millis(350);
const OPERATION: Duration = Duration::from_millis(900);
/// `CHIP_HEIGHT` (HomeStep.tsx:133).
const CHIP_HEIGHT: f32 = 34.0;
/// The app mark of `SystemPreview` (HomeStep.tsx:152).
const MARK: f32 = 132.0;

/// `OnboardingSystem` (systemProbe.ts:1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemStatus {
    pub is_default: bool,
    pub in_dock: bool,
    pub dock_available: bool,
    pub login_enabled: bool,
}

/// Placeholder for `probeOnboardingSystem` (systemProbe.ts:9-16): not the default, a Dock without Ria, no login
/// item. A store reads `state/onboarding/systemProbe` here later.
pub fn system_status() -> SystemStatus {
    SystemStatus {
        is_default: false,
        in_dock: false,
        dock_available: true,
        login_enabled: false,
    }
}

/// `Extras` of the onboarding store that this step writes (onboarding.ts:61-67); `None` is a value not yet chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extras {
    pub set_default: Option<bool>,
    pub trial: Option<bool>,
    pub dock: Option<bool>,
    pub login: Option<bool>,
}

/// What the system calls of the step do in a sample: the probe result, whether the probe ends, the extras the user
/// already chose, whether an operation runs and whether `setAsDefaultBrowser` succeeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeActions {
    pub system: SystemStatus,
    pub probe_ends: bool,
    pub extras: Extras,
    pub busy: bool,
    pub default_succeeds: bool,
}

/// Placeholder for `isDefaultBrowser`, `isInDock`, `launchAtLoginStatus`, `setAsDefaultBrowser`, `setLaunchAtLogin`
/// and `addToDock` (state/app/appSettings): the sample that `RIA_ONBOARDING_HOME` names. The calls record simulated
/// results only.
pub fn seed_home_actions() -> HomeActions {
    let ready = HomeActions {
        system: system_status(),
        probe_ends: true,
        extras: Extras::default(),
        busy: false,
        default_succeeds: true,
    };
    match std::env::var("RIA_ONBOARDING_HOME").as_deref() {
        Ok("pending") => HomeActions {
            probe_ends: false,
            ..ready
        },
        Ok("default") => HomeActions {
            system: SystemStatus {
                is_default: true,
                ..ready.system
            },
            ..ready
        },
        Ok("trial") => HomeActions {
            extras: Extras {
                set_default: Some(false),
                trial: Some(true),
                ..Extras::default()
            },
            ..ready
        },
        Ok("no-dock") => HomeActions {
            system: SystemStatus {
                dock_available: false,
                ..ready.system
            },
            ..ready
        },
        Ok("busy") => HomeActions {
            busy: true,
            ..ready
        },
        Ok("failed") => HomeActions {
            default_succeeds: false,
            ..ready
        },
        _ => ready,
    }
}

/// Placeholder for `openLinksInLittleArdia` of `state/settings/settings`, the link answer before the user picks one.
pub fn link_draft() -> bool {
    screen_settings(|_| {}).open_links_in_little_ardia
}

/// `LINK_CHOICES` (HomeStep.tsx:28-31): option 0 is Little Ardia (`true`), option 1 a new tab.
fn link_choices() -> [ChoiceOption; 2] {
    [
        ChoiceOption {
            preview: PreviewId::LinksLittle,
            title: "Little Ardia".into(),
            subtitle: "A small window that's gone when you're done".into(),
        },
        ChoiceOption {
            preview: PreviewId::LinksTab,
            title: "A new tab".into(),
            subtitle: "Right in your main window".into(),
        },
    ]
}

/// The default operation in progress: when it is due (never in the busy sample) and what it records then.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Operation {
    due: Option<Instant>,
    picked: Vec<String>,
    trial: bool,
}

/// The step's state for one onboarding session.
#[derive(Clone, Debug, Default)]
struct Home {
    session: Option<u32>,
    actions: Option<HomeActions>,
    probe_due: Option<Instant>,
    extras: Extras,
    operation: Option<Operation>,
    link: Option<bool>,
    recorded: Vec<(&'static str, Vec<String>)>,
    trial_started: bool,
}

thread_local! {
    static HOME: RefCell<Home> = RefCell::new(Home::default());
}

fn with_home<R>(f: impl FnOnce(&mut Home) -> R) -> R {
    HOME.with_borrow_mut(f)
}

/// The answers that Continue recorded in this session, by question, and whether the trial started
/// (`confirmAnswer`, `recordDefaultBrowserTrial`).
pub fn recorded_answers() -> (Vec<(&'static str, Vec<String>)>, bool) {
    with_home(|h| (h.recorded.clone(), h.trial_started))
}

/// Starts the state of `session` with the sample's extras and starts its probe (HomeStep.tsx:48-50).
fn mount(session: u32) {
    with_home(|h| {
        if h.session == Some(session) {
            return;
        }
        let actions = seed_home_actions();
        *h = Home {
            session: Some(session),
            actions: Some(actions),
            probe_due: actions.probe_ends.then(|| Instant::now() + PROBE),
            extras: actions.extras,
            operation: actions.busy.then(|| Operation {
                due: None,
                picked: Vec::new(),
                trial: false,
            }),
            ..Home::default()
        };
    });
}

/// The probe result once it is due (`system`, HomeStep.tsx:42).
fn probed(h: &Home, now: Instant) -> Option<SystemStatus> {
    let actions = h.actions?;
    h.probe_due
        .filter(|due| *due <= now)
        .map(|_| actions.system)
}

/// What a finished default operation records (HomeStep.tsx:56-61): the line of the permanent choice or of the trial,
/// only when `setAsDefaultBrowser` succeeded, and whether the trial starts.
fn default_result(
    system: SystemStatus,
    set_default: bool,
    trial: bool,
    succeeds: bool,
) -> (Vec<String>, bool) {
    if system.is_default || !(set_default || trial) || !succeeds {
        return (Vec::new(), false);
    }
    let line = if set_default {
        format!("{APP} is your default browser")
    } else {
        "A week as your default browser".to_owned()
    };
    (vec![line], !set_default)
}

/// The values the default question shows (HomeStep.tsx:44-47, :70-71).
#[derive(Clone, Copy, Debug)]
struct Choices {
    set_default: bool,
    trial: bool,
    dock: bool,
    login: bool,
    default_on: bool,
    trying: bool,
}

fn choices(extras: Extras, system: Option<SystemStatus>, redo: bool) -> Choices {
    let set_default = extras.set_default.unwrap_or(!BACKGROUND_INSTANCE);
    let trial = !redo && PLATFORM_FEATURES.sets_default_browser && extras.trial.unwrap_or(false);
    let default_on = system.is_some_and(|s| s.is_default) || set_default;
    Choices {
        set_default,
        trial,
        dock: extras.dock.unwrap_or(true),
        login: extras
            .login
            .or(system.map(|s| s.login_enabled))
            .unwrap_or(false),
        default_on,
        trying: !default_on && trial,
    }
}

/// `HomeStep` (HomeStep.tsx:33-36).
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let (session, sub) = with_flow(|f| (f.session(), f.sub()));
    mount(session);
    if sub == 0 {
        default_browser_question(cx)
    } else {
        links_question(cx)
    }
}

/// Closes the onboarding, or the route that opened the step.
fn close_step<S: Host>(s: &mut S) {
    close(s);
    let ui = s.ui_mut();
    if ui.overlays.last() == Some(&Route::OnboardingHome) {
        ui.dismiss();
    }
}

/// `nextStep` after an answer; the end of the flow closes the onboarding.
fn next<S: Host>(s: &mut S) {
    if !with_flow(|f| f.next()) {
        close_step(s);
    }
}

/// `skipStep`: the link draft goes, and the flow moves past the step.
fn skip<S: Host>(s: &mut S) {
    with_home(|h| h.link = None);
    if !with_flow(|f| f.skip()) {
        close_step(s);
    }
}

/// `apply` (HomeStep.tsx:53-68): the operation starts with the values on screen and records when it is due.
fn apply(c: Choices) {
    with_home(|h| {
        let (Some(system), Some(actions)) = (probed(h, Instant::now()), h.actions) else {
            return;
        };
        let (picked, trial) =
            default_result(system, c.set_default, c.trial, actions.default_succeeds);
        h.operation = Some(Operation {
            due: Some(Instant::now() + OPERATION),
            picked,
            trial,
        });
    });
}

/// The end of the operation (HomeStep.tsx:63-66): `confirmDefaultBrowserAnswer` records the answer and advances
/// when the flow is still at the default question.
fn finish<S: Host>(s: &mut S) {
    let Some(op) = with_home(|h| h.operation.take()) else {
        return;
    };
    if with_flow(|f| f.sub()) != 0 {
        return;
    }
    with_home(|h| {
        h.trial_started |= op.trial;
        h.recorded.retain(|(q, _)| *q != "default");
        h.recorded.push(("default", op.picked));
    });
    next(s);
}

/// The body under a key of the probe and operation phase: a phase that waits asks Rune to wake when it is due, and the
/// due operation finishes.
fn phased<S: Host>(body: El, now: Instant) -> El {
    let (probe_due, op_due) = with_home(|h| {
        (
            h.probe_due.filter(|d| *d > now),
            h.operation.as_ref().map(|o| o.due),
        )
    });
    match (op_due, probe_due) {
        (Some(Some(due)), _) if due <= now => {
            body.key("home-due").on_visible(|s: &mut S, shown, _| {
                if shown {
                    finish(s);
                }
            })
        }
        (Some(Some(due)), _) => waiting::<S>(body, "home-busy", due - now),
        (Some(None), _) => body.key("home-busy-held"),
        (None, Some(due)) => waiting::<S>(body, "home-probing", due - now),
        (None, None) => body.key("home-idle"),
    }
}

/// A body that wakes Rune when `left` has passed. The key holds the time left, so a wake that comes early (a headless
/// run steps a virtual clock) builds a new key and asks again.
fn waiting<S: Host>(body: El, phase: &str, left: Duration) -> El {
    body.key(format!("{phase}-{}", left.as_micros()))
        .on_visible(move |_: &mut S, shown, tx: &mut Tx| {
            if shown {
                tx.wake_after(left);
            }
        })
}

/// A check row of the default question (OptionCard `control="check"`).
fn check<S: Host>(
    key: &str,
    icon: &str,
    title: String,
    subtitle: String,
    selected: bool,
    disabled: bool,
    on_press: impl Fn(&mut Extras) + 'static,
) -> El {
    let mut card = OptionCard::<S>::new(key, title, Control::Check);
    card.icon = Some(icon.into());
    card.subtitle = Some(subtitle);
    card.selected = selected;
    card.disabled = disabled;
    card.build(move |_, _| with_home(|h| on_press(&mut h.extras)))
}

/// The check rows of the default question (HomeStep.tsx:86-105).
fn option_rows<S: Host>(c: Choices, system: Option<SystemStatus>, redo: bool) -> Vec<El> {
    let default_subtitle = if system.is_some_and(|s| s.is_default) {
        format!("{APP} is already your default browser")
    } else if PLATFORM_FEATURES.sets_default_browser {
        format!("Open links and web pages in {APP}")
    } else {
        format!(
            "Continue opens {} Settings, where you choose {APP}",
            PLATFORM_TERMS.os
        )
    };
    let default_on = c.default_on;
    let mut rows = vec![check::<S>(
        "home-default",
        "globe",
        format!("Set {APP} as default browser"),
        default_subtitle,
        default_on,
        system.is_none_or(|s| s.is_default),
        move |e| {
            *e = if default_on {
                Extras {
                    set_default: Some(false),
                    trial: Some(!redo),
                    ..*e
                }
            } else {
                Extras {
                    set_default: Some(true),
                    ..*e
                }
            }
        },
    )];
    if system.is_some() && !default_on && !redo && PLATFORM_FEATURES.sets_default_browser {
        let trial = c.trial;
        rows.push(check::<S>(
            "home-trial",
            "calendar",
            "Try it for seven days".into(),
            "We'll check in to make sure you love it.".into(),
            trial,
            false,
            move |e| e.trial = Some(!trial),
        ));
    }
    if system.is_some_and(|s| s.dock_available && !s.in_dock) {
        let dock = c.dock;
        rows.push(check::<S>(
            "home-dock",
            DOCK_SYMBOL,
            format!("Add {APP} to {}", PLATFORM_TERMS.dock),
            "Quick access whenever you need it".into(),
            dock,
            false,
            move |e| e.dock = Some(!dock),
        ));
    }
    let login = c.login;
    rows.push(check::<S>(
        "home-login",
        "power",
        format!("Open {APP} at login"),
        "Ready when you sign in".into(),
        login,
        false,
        move |e| e.login = Some(!login),
    ));
    rows
}

/// `DefaultBrowserQuestion` (HomeStep.tsx:38-107).
fn default_browser_question<S: Host>(cx: &mut Cx<S>) -> El {
    let now = Instant::now();
    let redo = with_flow(|f| f.redo());
    let (system, extras, busy) = with_home(|h| (probed(h, now), h.extras, h.operation.is_some()));
    let c = choices(extras, system, redo);
    let rows = option_rows::<S>(c, system, redo);
    let body = phased::<S>(col().gap(space::M).children(rows), now);

    let mut actions = StepActions::<S>::new(move |_: &mut S| apply(c));
    actions.continue_title = if busy { "Setting Up…" } else { "Continue" }.into();
    actions.disabled = system.is_none() || busy;
    actions.on_skip = Some(Rc::new(skip::<S>));
    let preview = system_preview::<S>(
        c.default_on || c.trying,
        system.is_some_and(|s| s.in_dock) || (c.dock && system.is_none_or(|s| s.dock_available)),
        c.login,
    );
    let mut layout = StepLayout::new(
        format!("Make {APP} your default?"),
        body,
        actions.build(),
        preview,
    );
    layout.subtitle = Some("Links from everywhere open here.".into());
    layout.page_key = Some("default".into());
    layout.build(cx)
}

/// `LinksQuestion` (HomeStep.tsx:109-130).
fn links_question<S: Host>(cx: &mut Cx<S>) -> El {
    let little = with_home(|h| h.link).unwrap_or_else(link_draft);
    let list = choice_list::<S>(
        "home-links",
        &link_choices(),
        Some(usize::from(!little)),
        |_, i| with_home(|h| h.link = Some(i == 0)),
    );
    let settings = screen_settings(|s| s.open_links_in_little_ardia = little);
    let preview = mock_panel(cx, "onboarding-links-mock", &settings, mock_focus(), None);
    let mut actions = StepActions::<S>::new(move |s: &mut S| {
        let line = if little {
            "Links from other apps open in Little Ardia"
        } else {
            "Links from other apps open in a tab"
        };
        with_home(|h| {
            h.recorded.retain(|(q, _)| *q != "links");
            h.recorded.push(("links", vec![line.to_owned()]));
        });
        next(s);
    });
    actions.on_skip = Some(Rc::new(skip::<S>));
    let mut layout = StepLayout::new(
        "Where do links from other apps open?",
        list,
        actions.build(),
        preview,
    );
    layout.subtitle = Some(format!(
        "From {} and the rest.",
        PLATFORM_TERMS.link_source_apps
    ));
    layout.page_key = Some("links".into());
    layout.build(cx)
}

/// A status chip of `SystemPreview` (HomeStep.tsx:134-149), dimmed while its option is off.
fn chip<S: 'static>(on: bool, icon: &str, label: &str) -> El {
    let c = colors();
    ChoiceCard::new(capsule(CHIP_HEIGHT))
        .build(row())
        .center_y()
        .gap(space::M)
        .h(CHIP_HEIGHT)
        .pl(space::L)
        .pr(space::ML)
        .opacity(if on { 1.0 } else { 0.45 })
        .child(el().size(16.0, 16.0).center().child(symbol(
            icon,
            13.0,
            WeightName::Regular,
            c.title,
        )))
        .child(
            Text::new(label)
                .size(TypeSize::Small)
                .weight(WeightName::Medium)
                .color(c.title)
                .build(),
        )
        .child(
            Checkbox::new(on)
                .look(CheckLook::Ring)
                .size(CheckSize::S)
                .build(&use_theme(), None::<fn(&mut S, bool, ClickModifiers)>),
        )
}

/// The points of a circle in a 100-unit box.
fn disc(cx: f32, cy: f32, r: f32) -> Vec<[f32; 2]> {
    (0..32)
        .map(|i| {
            let a = i as f32 / 32.0 * TAU;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

/// The app mark (`assets/app-icon.png`): a cream tile, the sun and two hills.
fn app_mark() -> El {
    let tile = MARK * 0.8;
    let back: [[f32; 2]; 9] = [
        [0.0, 58.0],
        [10.0, 49.0],
        [22.0, 45.0],
        [34.0, 47.0],
        [46.0, 54.0],
        [62.0, 62.0],
        [62.0, 100.0],
        [0.0, 100.0],
        [0.0, 80.0],
    ];
    let front: [[f32; 2]; 9] = [
        [0.0, 90.0],
        [20.0, 78.0],
        [42.0, 66.0],
        [62.0, 56.0],
        [78.0, 51.0],
        [92.0, 53.0],
        [100.0, 58.0],
        [100.0, 100.0],
        [0.0, 100.0],
    ];
    let art = Shape::new()
        .view_box(100.0, 100.0)
        .fill(disc(62.0, 33.0, 13.0), hx("#f2b92b"))
        .fill(back.to_vec(), hx("#7e9c4e"))
        .fill(front.to_vec(), hx("#245c3e"));
    el().size(MARK, MARK).center().inert().child(
        el().size(tile, tile)
            .radius(tile * 0.225)
            .continuous_corners()
            .clip_rounded(tile * 0.225)
            .fill(hx("#f8f3e4"))
            .child(canvas(art).size(tile, tile)),
    )
}

/// `SystemPreview` (HomeStep.tsx:131-160): the app mark over the default browser, Dock and login chips.
fn system_preview<S: 'static>(is_default: bool, dock: bool, login: bool) -> El {
    col()
        .items_center()
        .gap(space::XXXL)
        .child(app_mark())
        .child(
            col()
                .items_center()
                .gap(space::M)
                .child(chip::<S>(is_default, "globe", "Default browser"))
                .children(PLATFORM_FEATURES.dock.then(|| {
                    chip::<S>(
                        dock,
                        DOCK_SYMBOL,
                        &format!("In your {}", PLATFORM_TERMS.dock),
                    )
                }))
                .child(chip::<S>(login, "power", "Opens at login")),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_operation_records_only_a_successful_choice_or_trial() {
        let system = system_status();
        let (picked, trial) = default_result(system, true, false, true);
        assert_eq!(picked, vec!["Ria is your default browser".to_owned()]);
        assert!(!trial);
        assert_eq!(
            default_result(system, false, true, true),
            (vec!["A week as your default browser".to_owned()], true)
        );
        assert_eq!(
            default_result(system, true, false, false),
            (vec![], false),
            "a failed call records nothing"
        );
        assert_eq!(
            default_result(system, false, false, true),
            (vec![], false),
            "nothing chosen"
        );
        let already = SystemStatus {
            is_default: true,
            ..system
        };
        assert_eq!(
            default_result(already, true, false, true),
            (vec![], false),
            "already the default"
        );
    }

    #[test]
    fn a_cleared_default_offers_the_trial_and_login_follows_the_probe_until_chosen() {
        let cleared = Extras {
            set_default: Some(false),
            trial: Some(true),
            ..Extras::default()
        };
        let c = choices(cleared, Some(system_status()), false);
        assert!(!c.default_on && c.trying);
        assert!(
            !choices(cleared, Some(system_status()), true).trying,
            "no trial in a redo"
        );
        let on = SystemStatus {
            login_enabled: true,
            ..system_status()
        };
        assert!(choices(Extras::default(), Some(on), false).login);
        let off = Extras {
            login: Some(false),
            ..Extras::default()
        };
        assert!(!choices(off, Some(on), false).login);
    }
}
