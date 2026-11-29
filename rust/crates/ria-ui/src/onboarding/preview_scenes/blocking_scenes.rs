// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/BlockingScenes.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The blocking scenes: ads and a cookie banner arriving on a page, then leaving with a count of three blocked
//! (A-255), or staying.

use rune::{El, el, row};

use super::scene_parts::{Sampler, Std, layer, std_window, tracker};
use crate::onboarding::preview_kit::content::NOTES;
use crate::onboarding::preview_kit::geometry::{Geo, HAIRLINE, TOOLBAR_H, at, side_card};
use crate::onboarding::preview_kit::kit::{glyph, label, mock_surface, size_of};
use crate::onboarding::preview_kit::look::{Look, pick};
use crate::onboarding::preview_kit::mock_pages::page;
use crate::onboarding::preview_kit::scene::{SceneOpts, SceneProps};
use crate::onboarding::preview_kit::tokens::{hx, mock_ink, mock_shadow, scene_ms};
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, space};

/// `AdBox` (BlockingScenes.tsx:13-22): an ad plate `h` design points tall, marked "AD". `e` sizes and places it.
fn ad_box(g: Geo, look: &Look, e: El, h: f32) -> El {
    e.h(h * g.s)
        .radius(radius(RadiusName::Tile) * g.s)
        .fill(hx(pick(look, mock_ink::AD_FILL)))
        .border(HAIRLINE, hx(pick(look, mock_ink::AD_BORDER)))
        .items_center()
        .justify_center()
        .child(
            label(
                g,
                size_of(TypeSize::Tiny),
                hx(pick(look, mock_ink::AD_LABEL)),
                "AD",
            )
            .weight(WeightName::Semibold)
            .build(),
        )
}

/// The ad motion of `block` from `ms`: in, and with blocking on, out again at `gone`.
fn ad(t: &Sampler, on: bool, e: El, ms: f32, gone: f32) -> El {
    if on {
        e.opacity(t.v(&[
            (ms, 0.0),
            (ms + 200.0, 1.0),
            (gone, 1.0),
            (gone + 220.0, 0.0),
        ]))
        .scale(t.v(&[
            (ms, 0.94),
            (ms + 260.0, 1.0),
            (gone, 1.0),
            (gone + 260.0, 0.86),
        ]))
    } else {
        e.opacity(t.fade_in(ms, 200.0))
            .scale(t.v(&[(ms, 0.94), (ms + 260.0, 1.0)]))
    }
}

/// `block(on)` (BlockingScenes.tsx:24-84).
fn block(sp: &SceneProps, on: bool) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::BLOCK);
    let c = side_card(g);
    let toolbar_opts = SceneOpts {
        address_in_sidebar: false,
        ..sp.opts.clone()
    };
    let banner = mock_surface(
        g,
        look,
        row()
            .h(52.0 * g.s)
            .items_center()
            .px(space::XL * g.s)
            .gap(space::L * g.s),
        radius(RadiusName::Panel),
        &mock_shadow::BANNER,
        None,
        None,
    )
    .child(
        el().grow(1.0).child(
            label(
                g,
                size_of(TypeSize::Small),
                look.t.text_primary,
                "We use cookies to personalise ads and measure traffic.",
            )
            .build(),
        ),
    )
    .child(
        el().h(28.0 * g.s)
            .px(space::L * g.s)
            .radius(radius(RadiusName::Tile) * g.s)
            .fill(look.t.go_button)
            .justify_center()
            .child(
                label(g, size_of(TypeSize::Small), look.t.on_primary, "Accept all")
                    .weight(WeightName::Semibold)
                    .build(),
            ),
    );
    let banner = el()
        .pin(Some(20.0 * g.s), None, Some(20.0 * g.s), Some(18.0 * g.s))
        .child(banner);
    let banner = if on {
        banner
            .opacity(t.v(&[(280.0, 0.0), (420.0, 1.0), (980.0, 1.0), (1220.0, 0.0)]))
            .offset(
                0.0,
                t.v(&[
                    (280.0, 40.0 * g.s),
                    (580.0, 0.0),
                    (980.0, 0.0),
                    (1220.0, 40.0 * g.s),
                ]),
            )
    } else {
        banner
            .opacity(t.fade_in(280.0, 160.0))
            .offset(0.0, t.v(&[(280.0, 40.0 * g.s), (580.0, 0.0)]))
    };
    let mut card = vec![
        ad(
            &t,
            on,
            ad_box(
                g,
                look,
                at(g, el(), c.w - 150.0, TOOLBAR_H + 80.0, 130.0, 150.0),
                150.0,
            ),
            120.0,
            820.0,
        ),
        banner,
    ];
    if on {
        card.push(
            at(g, row(), c.w - 64.0, 8.0, 52.0, 26.0)
                .items_center()
                .justify_end()
                .gap(space::XS * g.s)
                .child(glyph(
                    g,
                    "checkmark.shield.fill",
                    14.0,
                    look.t.accent,
                    WeightName::Medium,
                    Some(18.0),
                ))
                .child(
                    label(g, size_of(TypeSize::Caption), look.t.text_secondary, "3")
                        .weight(WeightName::Semibold)
                        .build(),
                )
                .opacity(t.fade_in(700.0, 200.0))
                .scale(t.v(&[(700.0, 0.6), (960.0, 1.0)])),
        );
    }
    layer(std_window(
        g,
        look,
        &toolbar_opts,
        Std {
            page: Some(vec![page(
                g,
                look,
                &NOTES,
                TOOLBAR_H,
                c.w,
                vec![ad(&t, on, ad_box(g, look, el(), 64.0), 200.0, 900.0)],
            )]),
            card,
            ..Std::default()
        },
    ))
}

/// `block(true)`: the ads and the banner leave.
pub fn block_on(sp: &SceneProps) -> El {
    block(sp, true)
}

/// `block(false)`: the ads and the banner stay.
pub fn block_off(sp: &SceneProps) -> El {
    block(sp, false)
}
