// Ria original, no Ardia source.

//! The screen of `Route::SitePrompts`: one fixture page with a pill per prompt and device chooser state, the
//! prompts that the pills raise, and the log of each answer.
//!
//! The prompts stack on the page as they do on one Ardia tab: the site prompts at the leading edge under the
//! address field, the password, card, address and code prompts at the trailing edge under the key icon, and the
//! blocked pop-ups prompt under its toolbar button. `RIA_PROMPT_SCENE` raises scenes at launch, comma separated,
//! by [`Scene::name`].

use rune::{Cx, El, col, el, row};

use crate::host::Host;
use crate::ui::controls::Pill;
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};
use fixture::{Scene, SitePrompts};

pub mod autofill;
pub mod device_chooser;
pub mod engine;
pub mod fixture;
pub mod parts;
pub mod prompts;

/// The page's size, and the room between its edges and a prompt.
const PAGE: (f32, f32) = (900.0, 620.0);
const EDGE: f32 = space::M;
/// The top of a prompt: under the drawn toolbar row of the page.
const PROMPT_TOP: f32 = 44.0;

/// The fixture page: the scene pills over the page, then the answer log.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let p = fixture::with(|p| p.clone());
    el().key("site-prompts")
        .w_full()
        .h_full()
        .padding(space::L)
        .on_window_focus(|_: &mut S, focused, _| parts::window_focus(focused))
        .child(
            col()
                .w_full()
                .gap(space::M)
                .child(scenes::<S>("Prompts", &Scene::PROMPTS))
                .child(scenes::<S>("Device chooser", &Scene::DEVICES))
                .child(page::<S>(&p))
                .child(log(&p)),
        )
}

/// A labelled row of scene pills; a press raises that scene as a new request.
fn scenes<S: 'static>(label: &str, all: &[Scene]) -> El {
    let theme = use_theme();
    all.iter().fold(
        row()
            .w_full()
            .gap(space::S)
            .flex_wrap()
            .items_center()
            .child(
                Text::new(label)
                    .size(TypeSize::Small)
                    .tone(|r| r.text_secondary)
                    .build(),
            ),
        |r, &scene| {
            r.child(Pill::chip(scene.title()).build(&theme, move |_: &mut S| {
                fixture::with(|p| p.raise_next(scene))
            }))
        },
    )
}

/// The drawn page: its URL and toolbar row, the card networks, and every raised prompt.
fn page<S: 'static>(p: &SitePrompts) -> El {
    let theme = use_theme();
    let mut bar = row()
        .w_full()
        .h(PROMPT_TOP)
        .px(EDGE)
        .gap(space::S)
        .items_center()
        .child(
            Text::new(p.url.clone())
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        );
    if !p.popups.is_empty() {
        bar = bar.child(el().grow(1.0)).child(
            Pill::chip(format!("Pop-ups Blocked ({})", p.popups.len()))
                .icon("macwindow.badge.plus")
                .build(&theme, |_: &mut S| fixture::with(|p| p.popups_open = true)),
        );
    }
    let networks = col()
        .absolute(EDGE, PAGE.1 - 64.0)
        .gap(space::XS)
        .child(
            Text::new("Card networks")
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        )
        .child(autofill::badges());
    let (left, right, top) = (EDGE, EDGE, PROMPT_TOP);
    el().size(PAGE.0, PAGE.1)
        .fill(theme.card)
        .radius(space::S)
        .clip_rounded(space::S)
        .child(bar)
        .child(networks)
        .children(prompts::permission::<S>(p, left, top))
        .children(prompts::external_app::<S>(p, left, top))
        .children(engine::engine_offer::<S>(p, left, top))
        .children(device_chooser::device_chooser::<S>(p, left, top))
        .children(prompts::blocked_popups::<S>(p, right, top))
        .children(prompts::password::<S>(p, right, top))
        .children(prompts::autofill::<S>(p, right, top))
        .children(prompts::verification_code::<S>(p, right, top))
}

/// The newest answers first, as the stores would get them.
fn log(p: &SitePrompts) -> El {
    let mut lines = col().gap(space::XXS).child(
        Text::new("Answers")
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .build(),
    );
    lines = lines.children(p.results.iter().rev().take(6).map(|line| {
        Text::new(line.clone())
            .size(TypeSize::Small)
            .lines(1)
            .build()
    }));
    lines
}
