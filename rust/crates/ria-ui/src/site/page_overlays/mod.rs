// Ported from ardia apps/browser/src/components/site/HiddenElements.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The screen of `Route::SitePageOverlays`: one fixture page with both overlay triggers, the hidden-elements
//! panel and the selection search bar (also `SelectionPopover.tsx`).
//!
//! Changes from Ardia:
//! - The page is a drawn fixture: the selection is a tinted rectangle at the zoom-scaled selection bounds.
//! - The trigger row opens the panel as "Hidden Elements on This Site…" (⇧⌘U) does, and its scene pills select
//!   the states that need a page change in Ardia: nothing hidden, a selection at the top edge, search turned off.
//!   Each scene is a change of the placeholder state only.

use rune::{Cx, El, col, el, row};

use crate::host::Host;
use crate::ui::controls::Pill;
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};
use fixture::{PageOverlays, site_page_overlays_fixture};

pub mod fixture;
pub mod hidden_elements;
pub mod selection;

/// The room between the page's top right corner and the panel.
const PANEL_TOP: f32 = space::S;
const PANEL_RIGHT: f32 = space::M;

/// A state of the fixture page that a scene pill selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Seed,
    NothingHidden,
    SelectionAtTop,
    SearchOff,
}

impl Scene {
    const ALL: [Scene; 4] = [
        Scene::Seed,
        Scene::NothingHidden,
        Scene::SelectionAtTop,
        Scene::SearchOff,
    ];

    fn title(self) -> &'static str {
        match self {
            Scene::Seed => "Seed",
            Scene::NothingHidden => "Nothing Hidden",
            Scene::SelectionAtTop => "Selection at Top",
            Scene::SearchOff => "Selection Search Off",
        }
    }
}

/// Put the placeholder in `scene`, from the seed state.
pub fn select_scene(scene: Scene) {
    fixture::with(|o| {
        *o = site_page_overlays_fixture();
        match scene {
            Scene::Seed => {}
            Scene::NothingHidden => o.elements.clear(),
            Scene::SelectionAtTop => {
                if let Some(s) = o.selection.as_mut() {
                    s.rect.y = 4.0;
                }
            }
            Scene::SearchOff => o.selection_search = false,
        }
    });
}

/// The fixture page: the trigger row over the page area, the selection, the bar and the panel.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    if let Some(open) = state.tabs().into_iter().find(|t| t.active) {
        fixture::load_open_page(&open.url);
    }
    let o = fixture::with(|o| o.clone());
    let dark = cx.system_dark();
    el().key("site-page-overlays")
        .w_full()
        .h_full()
        .padding(space::L)
        .child(
            col()
                .gap(space::M)
                .child(triggers::<S>())
                .child(page::<S>(&o, dark)),
        )
}

fn triggers<S: 'static>() -> El {
    let theme = use_theme();
    let open = Pill::prompt("Hidden Elements on This Site… ⇧⌘U")
        .build(&theme, |_: &mut S| fixture::with(|o| o.panel_open = true));
    Scene::ALL
        .into_iter()
        .fold(row().gap(space::S).child(open), |r, scene| {
            r.child(Pill::chip(scene.title()).build(&theme, move |_: &mut S| select_scene(scene)))
        })
}

fn page<S: 'static>(o: &PageOverlays, dark: bool) -> El {
    let theme = use_theme();
    let (w, h) = o.viewport;
    let mut page = el()
        .size(w, h)
        .fill(theme.card)
        .radius(space::S)
        .clip_rounded(space::S)
        .child(
            el().absolute(space::XL, space::XL).child(
                Text::new(format!("{} · zoom {:.0}%", o.url, o.zoom * 100.0))
                    .size(TypeSize::Small)
                    .build(),
            ),
        );
    if let Some(s) = &o.selection {
        let r = s.rect;
        page = page.child(
            el().absolute(r.x * o.zoom, r.y * o.zoom)
                .size(r.width * o.zoom, r.height * o.zoom)
                .fill(theme.selection),
        );
    }
    page = page.children(selection::bar::<S>(o));
    if o.panel_open {
        page = page.child(hidden_elements::panel::<S>(o, PANEL_TOP, PANEL_RIGHT, dark));
    }
    page
}
