// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/LookScenes.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The look scenes: the window fading from one appearance to the other with its pill (A-253), and the toolbar
//! taking the site colour or staying plain (A-254).

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::El;
use rune::el;

use super::scene_parts::{Std, layer, std_window, tracker};
use crate::onboarding::preview_kit::content::tab;
use crate::onboarding::preview_kit::floating::{pill, pill_place};
use crate::onboarding::preview_kit::geometry::{TOOLBAR_H, fill, side_card};
use crate::onboarding::preview_kit::kit::{glyph, label, size_of, toolbar_default};
use crate::onboarding::preview_kit::look::look_for;
use crate::onboarding::preview_kit::mock_pages::page;
use crate::onboarding::preview_kit::scene::{SceneOpts, SceneProps};
use crate::onboarding::preview_kit::tokens::{hx, mock_ink, scene_ms};
use crate::ui::theme::{TypeSize, WeightName};

/// The appearance a scene ends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Light,
    Dark,
    Auto,
}

/// `appearance(mode)` (LookScenes.tsx:15-42).
fn appearance(sp: &SceneProps, mode: Mode) -> El {
    let (g, opts) = (sp.g, &sp.opts);
    let t = tracker(sp.p, scene_ms::APPEARANCE);
    let to_dark = match mode {
        Mode::Auto => opts.system_dark,
        Mode::Dark => true,
        Mode::Light => false,
    };
    let from = look_for(!to_dark, opts.accent, opts.palette.as_ref());
    let to = look_for(to_dark, opts.accent, opts.palette.as_ref());
    let (icon, ink) = if to_dark {
        ("moon.fill", mock_ink::MOON)
    } else {
        ("sun.max.fill", mock_ink::SUN)
    };
    let name = if to_dark { "Dark" } else { "Light" };
    let text = if mode == Mode::Auto {
        format!("Auto · {name} like your {}", PLATFORM_TERMS.computer)
    } else {
        name.to_owned()
    };
    layer(vec![
        layer(std_window(g, &from, opts, Std::default())),
        layer(std_window(g, &to, opts, Std::default())).opacity(t.fade_in(200.0, 420.0)),
        pill(
            g,
            &to,
            pill_place(g),
            vec![
                glyph(g, icon, 14.0, hx(ink), WeightName::Medium, Some(18.0))
                    .rotate(t.rad(&[(460.0, -90.0), (900.0, 0.0)])),
                label(g, size_of(TypeSize::Body), to.t.text_primary, text)
                    .weight_value(500.0)
                    .build(),
            ],
        )
        .opacity(t.fade_in(420.0, 220.0))
        .offset(0.0, t.v(&[(420.0, 6.0 * g.s), (700.0, 0.0)])),
    ])
}

/// `appearance("auto")`.
pub fn appearance_auto(sp: &SceneProps) -> El {
    appearance(sp, Mode::Auto)
}

/// `appearance("light")`.
pub fn appearance_light(sp: &SceneProps) -> El {
    appearance(sp, Mode::Light)
}

/// `appearance("dark")`.
pub fn appearance_dark(sp: &SceneProps) -> El {
    appearance(sp, Mode::Dark)
}

/// `siteColor(on)` (LookScenes.tsx:44-66).
fn site_color(sp: &SceneProps, on: bool) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::SITE_COLOR);
    let c = side_card(g);
    let toolbar_opts = SceneOpts {
        address_in_sidebar: false,
        ..sp.opts.clone()
    };
    let card = if on {
        vec![toolbar_default(g, look, c.w, &tab(0), true).opacity(t.fade_in(560.0, 380.0))]
    } else {
        Vec::new()
    };
    layer(std_window(
        g,
        look,
        &toolbar_opts,
        Std {
            page: Some(vec![
                fill(el())
                    .pin(Some(0.0), Some(TOOLBAR_H * g.s), Some(0.0), Some(0.0))
                    .fill(look.page),
                layer(vec![page(
                    g,
                    look,
                    &crate::onboarding::preview_kit::content::NOTES,
                    TOOLBAR_H,
                    c.w,
                    Vec::new(),
                )])
                .opacity(t.fade_in(80.0, 320.0))
                .offset(0.0, t.v(&[(80.0, 6.0 * g.s), (420.0, 0.0)])),
            ]),
            card,
            ..Std::default()
        },
    ))
}

/// `siteColor(true)`.
pub fn site_color_on(sp: &SceneProps) -> El {
    site_color(sp, true)
}

/// `siteColor(false)`.
pub fn site_color_off(sp: &SceneProps) -> El {
    site_color(sp, false)
}
