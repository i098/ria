// Ported from ardia apps/browser/src/components/onboarding/previews/StylePreview.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The style stage: a 420 × 380 window over a scenic backdrop, with tiles, an address field and controls drawn
//! with glass or classic faces. The onboarding style step and `StyleScenes` share it.
//!
//! Changes from Ardia:
//! - The sun is a Rune slide loop: `nativeLoop` of the two 6500 ms `curve.pulse` legs is baked into the piecewise
//!   curve of one 13 s period, so the renderer moves it without a rebuild.
//! - [`style_preview`] takes the window corner radius from its caller, as `windowCornerRadius()` asks the host.

use std::sync::LazyLock;

use rune::{Color, Easing, El, LoopSpec, el, row};

use super::content::tab;
use super::geometry::{Geo, HAIRLINE, fill};
use super::kit::{favicon, glyph, label, lights, size_of, window_frame};
use super::look::{Look, look_for, pick};
use super::tokens::{STYLE_SCENE, SUN_LEG_MS, hx, mock_ink, style_stage};
use crate::ui::floating::{GlassFill, GlassLook, glass_look, set_glass_look};
use crate::ui::motion::curve;
use crate::ui::motion::motion::{LoopLeg, native_loop};
use crate::ui::theme::{BasePalette, TypeSize, WeightName, capsule, mix, space, theme_override};
use ria_state::settings::{Settings, SettingsAppearance, SettingsInterfaceStyle};

/// `STAGE` (StylePreview.tsx:18).
pub const STAGE: (f32, f32) = (420.0, 380.0);
/// `NATIVE` (StylePreview.tsx:19): the stage draws at its own size.
const NATIVE: Geo = Geo {
    s: 1.0,
    w: STAGE.0,
    h: STAGE.1,
};
const PAD: f32 = 22.0;
const INNER_W: f32 = STAGE.0 - PAD * 2.0;
const TILE_W: f32 = (INNER_W - style_stage::tiles::GAP * (style_stage::tiles::COUNT - 1) as f32)
    / style_stage::tiles::COUNT as f32;
/// `SUN` (StylePreview.tsx:24): its size, and the left edges it travels between.
const SUN_SIZE: f32 = 72.0;
const SUN_FROM: f32 = -90.0;
const SUN_TO: f32 = STAGE.0 + 18.0;
const SUN_TOP: f32 = style_stage::tiles::TOP + (style_stage::tiles::H - SUN_SIZE) / 2.0;
const PILL_X: f32 = PAD + 3.0 * (style_stage::buttons::SIZE + style_stage::buttons::GAP);
/// `ICONS` (StylePreview.tsx:27).
mod icons {
    pub const FAVICON: f32 = 20.0;
    pub const BUTTON: f32 = 17.0;
    pub const BUTTON_BOX: f32 = 22.0;
    pub const PLUS: f32 = 15.0;
    pub const PLUS_BOX: f32 = 20.0;
}
const SKY_BANDS: usize = 12;
/// `HILLS` (StylePreview.tsx:29): left, top and size of each hill disc.
const HILL_FAR: (f32, f32, f32) = (150.0, 196.0, 560.0);
const HILL_NEAR: (f32, f32, f32) = (-240.0, 262.0, 520.0);
const SEA_H: f32 = 62.0;
const GLINT_H: f32 = 3.0;
/// `GLINTS` (StylePreview.tsx:32-36): x, y and width of each glint on the sea.
const GLINTS: [(f32, f32, f32); 3] = [
    (40.0, 18.0, 90.0),
    (190.0, 34.0, 140.0),
    (300.0, 12.0, 70.0),
];
/// The stops of the baked sun curve.
const SUN_STOPS: usize = 65;

/// The look of the stage's controls (`StyleChoice`, StylePreview.tsx:38): glass or classic, and the share of the
/// profile tint in the glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StyleChoice {
    pub glass: bool,
    pub tint: f32,
}

/// `styleChoiceOf` (StylePreview.tsx:40-44): the hovered style, else the setting; the tint only when glass takes
/// the theme colour.
pub fn style_choice_of(
    settings: &Settings,
    hovered: Option<SettingsInterfaceStyle>,
) -> StyleChoice {
    let style = hovered.unwrap_or(settings.interface_style);
    StyleChoice {
        glass: style == SettingsInterfaceStyle::Glass,
        tint: if settings.glass_tint_with_theme {
            settings.glass_tint_amount.0 as f32
        } else {
            0.0
        },
    }
}

/// The travel of the sun over one period (`useSunTravel`, StylePreview.tsx:46-58): out on one pulse leg and back
/// on the other, as piecewise stops.
fn sun_curve() -> Easing {
    static STOPS: LazyLock<Vec<[f32; 2]>> = LazyLock::new(|| {
        let legs = [
            LoopLeg {
                to: 1.0,
                ms: SUN_LEG_MS,
                easing: curve::PULSE,
            },
            LoopLeg {
                to: 0.0,
                ms: SUN_LEG_MS,
                easing: curve::PULSE,
            },
        ];
        let travel = native_loop(&legs, -1);
        let period = SUN_LEG_MS * 2.0;
        (0..SUN_STOPS)
            .map(|k| {
                let x = k as f32 / (SUN_STOPS - 1) as f32;
                [
                    x,
                    if k == SUN_STOPS - 1 {
                        0.0
                    } else {
                        travel.value_at(x * period)
                    },
                ]
            })
            .collect()
    });
    Easing::Piecewise(STOPS.as_slice())
}

/// The sun, travelling from [`SUN_FROM`] to [`SUN_TO`] and back.
fn sun(color: Color) -> El {
    let spec = LoopSpec::slide(
        f64::from(SUN_LEG_MS * 2.0) / 1000.0,
        [SUN_FROM / SUN_SIZE, 0.0],
        [SUN_TO / SUN_SIZE, 0.0],
    )
    .easing(sun_curve());
    el().absolute(0.0, SUN_TOP)
        .size(SUN_SIZE, SUN_SIZE)
        .radius(SUN_SIZE / 2.0)
        .fill(color)
        .looping(spec)
}

/// `Scene` (StylePreview.tsx:60-91): the sky in twelve bands, the sun, two hills and the sea with its glints.
fn scene(dark: bool) -> El {
    let ink = STYLE_SCENE[dark as usize];
    let (top, bottom) = (hx(ink.sky_top), hx(ink.sky_bottom));
    let sky = (0..SKY_BANDS - 1).map(move |i| {
        el().pin(
            Some(0.0),
            Some((i + 1) as f32 / SKY_BANDS as f32 * (STAGE.1 - SEA_H)),
            Some(0.0),
            Some(0.0),
        )
        .fill(mix(top, bottom, (i + 1) as f32 / (SKY_BANDS - 1) as f32))
    });
    let hill = |color: &str, (left, t, size): (f32, f32, f32)| {
        el().absolute(left, t)
            .size(size, size)
            .radius(size / 2.0)
            .fill(hx(color))
    };
    let sea = el()
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(SEA_H)
        .fill(hx(ink.sea))
        .children(GLINTS.iter().map(|&(x, y, w)| {
            el().absolute(x, y)
                .size(w, GLINT_H)
                .radius(capsule(GLINT_H))
                .fill(hx(ink.glint))
        }));
    fill(el().inert())
        .fill(top)
        .children(sky)
        .child(sun(hx(ink.sun)))
        .child(hill(ink.far, HILL_FAR))
        .child(hill(ink.near, HILL_NEAR))
        .child(sea)
}

/// `Face` (StylePreview.tsx:93-106): the face of a stage control holding `children`, glass or classic.
fn face(choice: StyleChoice, look: &Look, radius: f32, children: Vec<El>) -> El {
    let t = &look.t;
    let plate = if choice.glass {
        GlassFill::new(radius).build(t)
    } else {
        fill(el().inert()).radius(radius).fill(look.card).child(
            fill(el())
                .radius(radius)
                .border(HAIRLINE, t.pinned_resting_stroke)
                .fill(t.pinned_resting),
        )
    };
    fill(row())
        .radius(radius)
        .items_center()
        .justify_center()
        .gap(space::S)
        .child(plate)
        .children(children)
}

/// An out-of-flow box on the stage (StylePreview.tsx:108).
fn at(left: f32, top: f32, w: f32, h: f32) -> El {
    el().absolute(left, top).size(w, h)
}

/// `Surfaces` (StylePreview.tsx:110-155): window buttons, three tiles, the address field, three round buttons and
/// the New Tab pill.
fn surfaces(look: &Look, choice: StyleChoice) -> Vec<El> {
    use style_stage::{buttons, field, tiles};
    let t = &look.t;
    let mut out = vec![lights(NATIVE, PAD + 7.0, 24.0)];
    out.extend((0..tiles::COUNT).map(|i| {
        at(
            PAD + i as f32 * (TILE_W + tiles::GAP),
            tiles::TOP,
            TILE_W,
            tiles::H,
        )
        .child(face(
            choice,
            look,
            tiles::RADIUS,
            vec![favicon(NATIVE, &tab(i + 1), tiles::ICON)],
        ))
    }));
    let address = row()
        .grow(1.0)
        .items_center()
        .gap(space::M)
        .px(space::L)
        .child(favicon(NATIVE, &tab(0), icons::FAVICON))
        .child(
            label(
                NATIVE,
                size_of(TypeSize::Large),
                t.text_primary,
                tab(0).host,
            )
            .weight(WeightName::Semibold)
            .build(),
        );
    out.push(at(PAD, field::TOP, INNER_W, field::H).child(face(
        choice,
        look,
        field::RADIUS,
        vec![address],
    )));
    out.extend(
        ["chevron.left", "chevron.right", "arrow.clockwise"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                at(
                    PAD + i as f32 * (buttons::SIZE + buttons::GAP),
                    buttons::TOP,
                    buttons::SIZE,
                    buttons::SIZE,
                )
                .child(face(
                    choice,
                    look,
                    capsule(buttons::SIZE),
                    vec![glyph(
                        NATIVE,
                        name,
                        icons::BUTTON,
                        t.text_primary,
                        WeightName::Semibold,
                        Some(icons::BUTTON_BOX),
                    )],
                ))
            }),
    );
    out.push(
        at(PILL_X, buttons::TOP, STAGE.0 - PAD - PILL_X, buttons::SIZE).child(face(
            choice,
            look,
            capsule(buttons::SIZE),
            vec![
                glyph(
                    NATIVE,
                    "plus",
                    icons::PLUS,
                    t.text_primary,
                    WeightName::Semibold,
                    Some(icons::PLUS_BOX),
                ),
                label(NATIVE, size_of(TypeSize::Large), t.text_primary, "New Tab")
                    .weight(WeightName::Semibold)
                    .build(),
            ],
        )),
    );
    out
}

/// `StyleStage` (StylePreview.tsx:157-171): the scene and the controls of `choice` in the theme of `look`. The
/// glass look of `choice` holds while the stage builds, as Ardia's `GlassLookContext.Provider` scopes it.
pub fn style_stage(look: &Look, choice: StyleChoice) -> El {
    let outer = glass_look();
    set_glass_look(GlassLook {
        controls: choice.glass,
        panes: choice.glass,
        tint: choice.tint,
    });
    let stage = theme_override(look.t.clone(), || {
        el().size(STAGE.0, STAGE.1)
            .clip_rounded(0.0)
            .child(scene(look.dark))
            .children(surfaces(look, choice))
    });
    set_glass_look(outer);
    stage
}

/// `StylePreview` (StylePreview.tsx:173-182): the stage in a window frame, light or dark by the appearance
/// setting and `system_dark`, in the profile `accent` over `palette`, with corners of `corner_radius`.
pub fn style_preview(
    settings: &Settings,
    accent: Color,
    palette: Option<&BasePalette>,
    hovered: Option<SettingsInterfaceStyle>,
    system_dark: bool,
    corner_radius: f32,
) -> El {
    let dark = match settings.appearance {
        SettingsAppearance::Dark => true,
        SettingsAppearance::Light => false,
        SettingsAppearance::Auto => system_dark,
    };
    let look = look_for(dark, accent, palette);
    window_frame(
        NATIVE,
        &look,
        el().size(STAGE.0, STAGE.1),
        hx(pick(&look, mock_ink::WINDOW_EDGE)),
        corner_radius,
        vec![style_stage(&look, style_choice_of(settings, hovered))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_curve_goes_out_and_back_on_pulse_legs() {
        let Easing::Piecewise(stops) = sun_curve() else {
            panic!("the sun curve is piecewise");
        };
        assert_eq!(stops.len(), SUN_STOPS);
        assert_eq!(stops[0], [0.0, 0.0]);
        assert_eq!(stops[SUN_STOPS / 2][1], 1.0);
        assert_eq!(stops[SUN_STOPS - 1], [1.0, 0.0]);
        // A quarter of the way, the sine pulse is halfway out.
        assert!((stops[SUN_STOPS / 4][1] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn the_choice_takes_the_hovered_style_and_the_tint_only_with_the_theme() {
        let mut settings = Settings::default();
        assert!(style_choice_of(&settings, None).glass);
        assert!(!style_choice_of(&settings, Some(SettingsInterfaceStyle::Classic)).glass);
        settings.glass_tint_with_theme = false;
        assert_eq!(style_choice_of(&settings, None).tint, 0.0);
    }
}
