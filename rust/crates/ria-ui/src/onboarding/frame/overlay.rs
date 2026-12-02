// Ported from ardia apps/browser/src/components/onboarding/OnboardingOverlay.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `OnboardingOverlay`: the backdrop over the window, the card that holds each step after `intro`, the intro
//! outside it, the tour, the plugin consent sheet and the debug reset button.
//!
//! Changes from Ardia:
//! - The overlay is the `Route::Onboarding` overlay of a browser window: a utility window or the small window does
//!   not draw it, as only the flow's window does in Ardia.
//! - The fade in, the card's spring and the exit are Rune transitions of keyed elements: the overlay fades in on
//!   insertion and out when the route is dismissed, so the route leaves the stack at once and the removal plays
//!   (A-220). Rune transitions run on springs, so the 250 ms and 400 ms tweens are springs of those lengths.
//! - `fullScreenUI` is the `Popover` system material, the backdrop material Rune has.
//! - `RIA_ONBOARDING_FIXTURE=frame` draws the frame's fixture step in place of each step's own view, so the frame
//!   can be checked before the step issues land.

use std::sync::LazyLock;

use ria_state::onboarding::OnboardingStep;
use ria_state::settings::SettingsTabLayout;
use rune::{Cx, El, Spring, SpringPair, SystemMaterial, Transition, col, el};

use super::choice_list::{ChoiceOption, choice_list, mock_focus};
use super::dev_reset::dev_reset;
use super::option_card::{Control, OptionCard};
use super::parts::{
    CardSize, RowOption, close, colors, mount, onboarding_card, option_row, section_label,
    with_card,
};
use super::screen::{mock_panel, screen_settings};
use super::step_layout::{StepActions, StepLayout};
use super::tokens::{self, onboarding_motion};
use super::with_flow;
use crate::host::Host;
use crate::onboarding::preview_window::exports::PreviewId;
use crate::plugins::consent::fixture::ConsentOwner;
use crate::plugins::consent::{sheet, with_consent};
use crate::ui::floating::Panel;
use crate::ui::motion::springs;
use crate::ui::theme::space;
use crate::windows::WindowKind;

/// `FLOATING_MIN_HEIGHT` (OnboardingOverlay.tsx:23): the card floats with its inset from this window height.
const FLOATING_MIN_HEIGHT: f32 = 620.0;

static FIXTURE: LazyLock<bool> =
    LazyLock::new(|| std::env::var("RIA_ONBOARDING_FIXTURE").as_deref() == Ok("frame"));

fn everywhere(e: El) -> El {
    e.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// `OnboardingOverlay` (OnboardingOverlay.tsx:25-35).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let (session, step) = with_flow(|f| (f.session(), f.step()));
    mount(session, &format!("{step:?}"));
    let active = state.ui().kind == WindowKind::Browser;
    let mut layer = everywhere(el());
    if active {
        layer = layer.child(overlay(state, cx, session, step));
    }
    layer
        .child(crate::onboarding::tour::view(state, cx))
        .children(dev_reset::<S>())
}

/// A spring that settles in about `ms` milliseconds.
fn timed(ms: f32) -> Spring {
    Spring::smooth(ms / 1000.0, 0.0)
}

/// `Overlay` (OnboardingOverlay.tsx:37-113), remounted per session by its key.
fn overlay<S: Host>(state: &S, cx: &mut Cx<S>, session: u32, step: OnboardingStep) -> El {
    let c = colors();
    let key = format!("onboarding-{session}");
    let [w, h] = cx.layout_size(&key).unwrap_or([0.0, 0.0]);
    let floating =
        w >= onboarding_card::WIDTH + onboarding_card::INSET * 2.0 && h >= FLOATING_MIN_HEIGHT;
    let inset = if floating {
        onboarding_card::INSET
    } else {
        0.0
    };
    let width = onboarding_card::WIDTH.min((w - inset * 2.0).max(0.0));
    let height = onboarding_card::HEIGHT.min((h - inset * 2.0).max(0.0));
    let drag_strip = onboarding_card::TITLE_BAR_CLEARANCE - inset;

    let presence = Transition::opacity().springs(SpringPair::new(
        timed(onboarding_motion::OVERLAY_IN),
        timed(onboarding_motion::OVERLAY_OUT),
    ));
    let mut root = everywhere(el())
        .key(key)
        .transition(presence)
        .child(
            everywhere(el())
                .system_material(SystemMaterial::Popover)
                .inert(),
        )
        .child(everywhere(el()).fill(c.overlay).inert())
        .child(everywhere(el()).window_drag());

    if step != OnboardingStep::Intro && width > 0.0 {
        let size = CardSize {
            width,
            height,
            inset,
            crowded: false,
        };
        let body = with_card(size, || {
            el().key(format!("onboarding-step-{step:?}"))
                .w_full()
                .h_full()
                .child(step_view(state, cx, step))
        });
        let r = tokens::onboarding_card::radius();
        let mut panel = Panel::new(r)
            .fill(c.card)
            .border(floating.then_some(c.card_border));
        if floating {
            panel = panel.shadow(tokens::onboarding_card::SHADOW);
        }
        let motion = Transition::asymmetric(
            Transition::offset(0.0, 24.0).combined(Transition::scale(0.97)),
            Transition::scale(1.03),
        )
        .springs(SpringPair::new(
            springs::SMOOTH.rune(),
            timed(onboarding_motion::OVERLAY_OUT),
        ));
        let card = el()
            .key("onboarding-card")
            .size(width, height)
            .no_window_drag()
            .transition(motion)
            .child(panel.build().w_full().h_full().clip_rounded(r).child(body))
            .children((drag_strip > 0.0).then(|| {
                el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(drag_strip)
                    .window_drag()
            }));
        root = root.child(everywhere(el()).center().child(card));
    }
    if step == OnboardingStep::Intro {
        root = root.child(crate::onboarding::intro::view(state, cx));
    }
    root.child(consent_sheet::<S>())
}

/// `OnboardingConsentSheet` (OnboardingOverlay.tsx:112): the sheet of a plugin request that onboarding owns; a request
/// of Settings stays with Settings.
fn consent_sheet<S: Host>() -> El {
    let request = with_consent(|c| {
        (c.fixture.owner == ConsentOwner::Onboarding)
            .then(|| c.fixture.consent.clone())
            .flatten()
    });
    request.map_or_else(el, |r| sheet::view::<S>(&r, ConsentOwner::Onboarding))
}

/// The body of `step` inside the card (OnboardingOverlay.tsx:94-109).
fn step_view<S: Host>(state: &S, cx: &mut Cx<S>, step: OnboardingStep) -> El {
    if *FIXTURE {
        return fixture_step(cx, step);
    }
    use crate::onboarding as o;
    match step {
        OnboardingStep::Source => o::source::view(state, cx),
        OnboardingStep::Layout | OnboardingStep::Tabs => o::layout::view(state, cx),
        OnboardingStep::Look => o::look::view(state, cx),
        OnboardingStep::SearchPrivacy => o::privacy::view(state, cx),
        OnboardingStep::Pins => o::pins::view(state, cx),
        OnboardingStep::Home => o::home::view(state, cx),
        OnboardingStep::Plugins => o::plugins::view(state, cx),
        OnboardingStep::Outro => o::outro::view(state, cx),
        OnboardingStep::Intro => el(),
    }
}

/// The question numbers the fixture keeps its row and check answers under, past any real question.
const ROW_QUESTION: usize = 100;
const CHECK_QUESTION: usize = 200;
const CHECKS: [(&str, &str, &str); 4] = [
    (
        "Close old tabs",
        "Archive tabs you have not opened in a day",
        "archivebox",
    ),
    (
        "Restore tabs",
        "Open the tabs of your last session at launch",
        "arrow.clockwise",
    ),
    (
        "Separate windows",
        "Give each window its own tabs",
        "macwindow.on.rectangle",
    ),
    (
        "New tabs at the bottom",
        "Open new tabs below the others",
        "arrow.down.to.line",
    ),
];

/// The frame's fixture step: every widget of the frame in one long step, on the placeholder flow.
fn fixture_step<S: Host>(cx: &mut Cx<S>, step: OnboardingStep) -> El {
    let (sub, picked, row) = with_flow(|f| {
        (
            f.sub(),
            f.picked(step, f.sub()),
            f.picked(step, ROW_QUESTION).unwrap_or(0),
        )
    });
    let options = [
        ChoiceOption {
            preview: PreviewId::TabsSidebar,
            title: "Sidebar".into(),
            subtitle: "Tabs run down the side of the window".into(),
        },
        ChoiceOption {
            preview: PreviewId::TabsTop,
            title: "Top".into(),
            subtitle: "Tabs sit in a row above the page".into(),
        },
    ];
    let list = choice_list::<S>("fixture-choice", &options, picked, move |_, i| {
        with_flow(|f| f.pick(step, sub, i))
    });
    let address = option_row::<S>(
        "fixture-row",
        "Address bar",
        row,
        vec![
            RowOption {
                title: "Toolbar".into(),
                image: None,
            },
            RowOption {
                title: "Sidebar".into(),
                image: None,
            },
        ],
        move |_, i| with_flow(|f| f.pick(step, ROW_QUESTION, i)),
    );
    let checks = CHECKS
        .iter()
        .enumerate()
        .map(|(i, (title, subtitle, icon))| {
            let q = CHECK_QUESTION + i;
            let on = with_flow(|f| f.picked(step, q)) == Some(1);
            let mut card =
                OptionCard::<S>::new(format!("fixture-check-{i}"), *title, Control::Check);
            card.subtitle = Some((*subtitle).into());
            card.icon = Some((*icon).into());
            card.selected = on;
            card.disabled = i == CHECKS.len() - 1;
            card.build(move |_, _| with_flow(|f| f.pick(step, q, usize::from(!on))))
        });
    let body = col()
        .gap(space::M)
        .child(list)
        .child(address)
        .child(section_label("Extras", None))
        .children(checks);
    let settings = screen_settings(|s| {
        s.tab_layout = if picked == Some(1) {
            SettingsTabLayout::Top
        } else {
            SettingsTabLayout::Sidebar
        }
    });
    let preview = mock_panel(cx, "onboarding-fixture-mock", &settings, mock_focus(), None);
    let mut actions = StepActions::<S>::new(|s: &mut S| {
        if !with_flow(|f| f.next()) {
            close(s);
        }
    });
    actions.disabled = picked.is_none();
    actions.on_skip = Some(std::rc::Rc::new(|s: &mut S| {
        if !with_flow(|f| f.skip()) {
            close(s);
        }
    }));
    let mut layout = StepLayout::new(format!("{step:?} step"), body, actions.build(), preview);
    layout.subtitle = Some("Pick how your tabs sit. You can change it later in Settings.".into());
    layout.tag = Some("Your Mix".into());
    layout.page_key = Some(format!("fixture-{step:?}-{sub}"));
    layout.build(cx)
}
