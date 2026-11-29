// Ported from ardia apps/browser/src/components/sidebar/profileSurfaces.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profile surfaces of the sidebar rows: the sidebar fill, the selected row, the ghost of a dragged row, and
//! the pane tones of a split row (`profileSurfaces.ts`). A pane tone steps the row fill in Oklab towards the hue
//! of the profile, and keeps the pane title readable.
//!
//! Changes from Ardia:
//! - The maths stays on hex strings, as in Ardia: `parseColor`, `over`, `toHex`, `luminance` and
//!   `colorDistance` (`lib/color.ts`) are in `ria-state`, `oklab` and `fromOklab` (`lib/profileLook.ts`) are in
//!   `ria-core`. A [`ProfileSurfaces`] holds the results as Rune [`Color`] values.
//! - Ardia caches the surfaces in a `WeakMap` keyed by the theme object. Here a per-thread map keys them by the
//!   `Rc` pointer of the theme and holds a `Weak` to it, so a freed theme does not give its surfaces to a new one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use ria_core::identity::theme::{Lab, from_oklab, oklab};
use ria_state::shared::color::{color_distance, luminance, over, parse_color, to_hex};
use ria_state::shared::profile_look::hex_color;
use rune::Color;

use crate::ui::theme::Theme;
use crate::ui::theme::tokens::{from_srgb, hex};

/// The fills of a pane in a split row (`PaneTones`, `profileSurfaces.ts:8`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneTones {
    pub rest: Color,
    pub hover: Color,
    pub pressed: Color,
    pub selected: Color,
}

/// The surfaces that the rows of a profile paint with (`ProfileSurfaces`, `profileSurfaces.ts:10-18`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfileSurfaces {
    pub sidebar: Color,
    pub selected_row: Color,
    pub ghost: Color,
    pub ghost_text: Color,
    pub active_panes: PaneTones,
    pub idle_panes: PaneTones,
    pub empty_slot: Color,
}

/// The Oklab lightness steps of the pane tones (`profileSurfaces.ts:20-23`).
pub struct PaneSteps {
    pub rest: f64,
    pub hover: f64,
    pub pressed: f64,
    pub selected: f64,
}

/// `PANE_STEPS` (`profileSurfaces.ts:20-23`): the dark steps, then the light steps.
pub const PANE_STEPS: [PaneSteps; 2] = [
    PaneSteps {
        rest: 0.06,
        hover: 0.09,
        pressed: 0.12,
        selected: 0.14,
    },
    PaneSteps {
        rest: -0.04,
        hover: -0.06,
        pressed: -0.08,
        selected: 0.05,
    },
];

/// `GHOST_STEP` (`profileSurfaces.ts:25`): the step of the ghost under light ink, then under dark ink.
pub struct GhostStep {
    pub deeper: f64,
    pub lighter: f64,
}

pub const GHOST_STEP: GhostStep = GhostStep {
    deeper: 0.07,
    lighter: 0.015,
};
pub const ACCENT_SHARE: f64 = 0.32;
pub const ACCENT_MIN_CHROMA: f64 = 0.02;
pub const PANE_CHROMA_MAX: f64 = 0.07;
pub const PANE_CHROMA_PER_LIGHTNESS: f64 = 0.3;
pub const MIN_PANE_TEXT_CONTRAST: f64 = 4.5;
pub const MIN_SHOWN_PANE_DISTANCE: f64 = 0.04;
/// `PANE_REACH` (`profileSurfaces.ts:71`): the multiples of the rest step that a pane tries until its title reads.
pub const PANE_REACH: [f64; 5] = [1.0, 1.5, 2.0, 3.0, 4.0];

fn lab_of(color: &str) -> Lab {
    oklab(&hex_color(color))
}

fn in_gamut(lab: Lab) -> bool {
    from_oklab(lab)
        .iter()
        .all(|&v| (-1e-4..=1.0 + 1e-4).contains(&v))
}

fn hex_of(lab: Lab) -> String {
    to_hex(&from_oklab(lab).map(|v| v.clamp(0.0, 1.0) * 255.0))
}

fn decode(color: &str) -> Color {
    let [r, g, b, a] = parse_color(color);
    from_srgb([r as f32, g as f32, b as f32], a as f32)
}

/// `toneStep` (`profileSurfaces.ts:41-58`): `surface` moved by `lightness` in Oklab, with the hue of `accent` when
/// the accent has colour, and its chroma cut back into the sRGB gamut.
pub fn tone_step(surface: &str, accent: &str, lightness: f64) -> String {
    let [l, a, b] = lab_of(surface);
    let [_, pa, pb] = lab_of(accent);
    let accent_chroma = pa.hypot(pb);
    let target = (l + lightness).clamp(0.0, 1.0);
    let own = a.hypot(b);
    let tinted = accent_chroma >= ACCENT_MIN_CHROMA;
    let wanted = if tinted {
        PANE_CHROMA_MAX
            .min(target * PANE_CHROMA_PER_LIGHTNESS)
            .min(own.max(accent_chroma * ACCENT_SHARE))
    } else {
        own
    };
    let (ua, ub) = if tinted {
        (pa / accent_chroma, pb / accent_chroma)
    } else if own > 1e-6 {
        (a / own, b / own)
    } else {
        (0.0, 0.0)
    };
    let at = |chroma: f64| [target, ua * chroma, ub * chroma];
    if in_gamut(at(wanted)) {
        return hex_of(at(wanted));
    }
    let (mut inside, mut outside) = (0.0, wanted);
    for _ in 0..16 {
        let mid = (inside + outside) / 2.0;
        if in_gamut(at(mid)) {
            inside = mid;
        } else {
            outside = mid;
        }
    }
    hex_of(at(inside))
}

/// `contrastRatio` (`profileSurfaces.ts:112-116`): the contrast of `text`, composited over `fill`, on `fill`.
pub fn contrast_ratio(text: &str, fill: &str) -> f64 {
    let shown = over(text, fill);
    let (x, y) = (luminance(&shown), luminance(fill));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `lightInk` (`profileSurfaces.ts:60`).
fn light_ink(text: &str) -> bool {
    contrast_ratio(text, "#000000") > contrast_ratio(text, "#FFFFFF")
}

/// `shownPane` (`profileSurfaces.ts:64-69`): the first step that keeps `ink` readable and stands apart from
/// `rest`, else the step with the best contrast.
fn shown_pane(surface: &str, accent: &str, step: f64, ink: &str, rest: &str) -> String {
    let candidates = [step, -step, -2.2 * step].map(|s| tone_step(surface, accent, s));
    let fits = |fill: &String| {
        contrast_ratio(ink, fill) >= MIN_PANE_TEXT_CONTRAST
            && color_distance(fill, rest) >= MIN_SHOWN_PANE_DISTANCE
    };
    if let Some(fill) = candidates.iter().find(|f| fits(f)) {
        return fill.clone();
    }
    let [first, rest @ ..] = candidates;
    rest.into_iter().fold(first, |best, fill| {
        if contrast_ratio(ink, &fill) > contrast_ratio(ink, &best) {
            fill
        } else {
            best
        }
    })
}

/// `panesOn` (`profileSurfaces.ts:73-86`).
fn panes_on(surface: &str, accent: &str, dark: bool, ink: &str, selected_ink: &str) -> PaneTones {
    let steps = &PANE_STEPS[usize::from(!dark)];
    let readable = |step: f64| contrast_ratio(ink, &tone_step(surface, accent, step));
    let sign = if readable(steps.rest) >= MIN_PANE_TEXT_CONTRAST
        || readable(steps.rest) >= readable(-steps.rest)
    {
        1.0
    } else {
        -1.0
    };
    let reach = PANE_REACH
        .into_iter()
        .find(|k| readable(sign * k * steps.rest) >= MIN_PANE_TEXT_CONTRAST)
        .unwrap_or(PANE_REACH[PANE_REACH.len() - 1]);
    let at = |step: f64| tone_step(surface, accent, sign * (step + (reach - 1.0) * steps.rest));
    let rest = at(steps.rest);
    PaneTones {
        rest: decode(&rest),
        hover: decode(&at(steps.hover)),
        pressed: decode(&at(steps.pressed)),
        selected: decode(&shown_pane(
            surface,
            accent,
            steps.selected,
            selected_ink,
            &rest,
        )),
    }
}

fn build(theme: &Theme) -> ProfileSurfaces {
    let [top, bottom] = theme.window_tint.map(hex);
    let sidebar = if theme.custom.is_some() {
        top
    } else {
        let (t, b) = (parse_color(&top), parse_color(&bottom));
        to_hex(&[0, 1, 2].map(|i| (t[i] + b[i]) / 2.0))
    };
    let selected_row = over(&hex(theme.tab_selected), &sidebar);
    let hovered_row = over(&hex(theme.tab_hover), &sidebar);
    let accent = if theme.custom.is_some() {
        sidebar.clone()
    } else {
        hex(theme.backdrop.tint_color)
    };
    let (text_tab, selected_text) = (hex(theme.text_tab), hex(theme.row_selected_text));
    let active_panes = panes_on(
        &selected_row,
        &accent,
        theme.dark,
        &text_tab,
        &selected_text,
    );
    let ghost_step = if light_ink(&selected_text) {
        -GHOST_STEP.deeper
    } else {
        GHOST_STEP.lighter
    };
    ProfileSurfaces {
        sidebar: decode(&sidebar),
        selected_row: decode(&selected_row),
        ghost: decode(&tone_step(&selected_row, &accent, ghost_step)),
        ghost_text: theme.row_selected_text,
        active_panes,
        idle_panes: panes_on(&hovered_row, &accent, theme.dark, &text_tab, &selected_text),
        empty_slot: active_panes.hover,
    }
}

type SurfaceCache = RefCell<HashMap<usize, (Weak<Theme>, Rc<ProfileSurfaces>)>>;

thread_local! {
    // shortcut: an entry of a freed theme stays until its address comes back; prune it if themes churn.
    static SURFACES: SurfaceCache = RefCell::new(HashMap::new());
}

/// `profileSurfaces` (`profileSurfaces.ts:88-110`): the surfaces of `theme`, worked out once per theme object.
pub fn profile_surfaces(theme: &Rc<Theme>) -> Rc<ProfileSurfaces> {
    let key = Rc::as_ptr(theme) as usize;
    SURFACES.with(|cache| {
        // The `Weak` keeps the allocation, so a live entry at this address is this theme.
        if let Some((held, surfaces)) = cache.borrow().get(&key)
            && held.strong_count() > 0
        {
            return Rc::clone(surfaces);
        }
        let surfaces = Rc::new(build(theme));
        cache
            .borrow_mut()
            .insert(key, (Rc::downgrade(theme), Rc::clone(&surfaces)));
        surfaces
    })
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use ria_core::identity::theme::{
        ThemeLookSource, opaque_theme_tint, shown_look, starting_theme, theme_accent, theme_palette,
    };

    use super::*;
    use crate::ui::theme::theme::{CustomLook, LookSource, ProfileLook, profile_theme};
    use crate::ui::theme::tokens::{PROFILE_COLORS, ProfileColor};
    use crate::ui::theme::{theme_for, tint_theme};

    fn chroma(color: &str) -> f64 {
        let [_, a, b] = lab_of(color);
        a.hypot(b)
    }

    fn hue(color: &str) -> f64 {
        let [_, a, b] = lab_of(color);
        b.atan2(a)
    }

    fn hue_gap(a: &str, b: &str) -> f64 {
        let d = (hue(a) - hue(b)).abs() % (2.0 * PI);
        d.min(2.0 * PI - d)
    }

    fn theme(key: &str) -> Rc<Theme> {
        theme_for(key, None)
    }

    /// `profileTheme({ color: "green", theme: startingTheme(swatch) }, dark)`: the window tint and accent come
    /// from the gradient of the starting theme, as Ardia's `customTheme` reads them.
    fn custom(swatch: &str, dark: bool) -> Rc<Theme> {
        let shown = shown_look(&starting_theme(swatch), dark, ThemeLookSource::Own);
        let look = &shown.look.look;
        let profile = ProfileLook {
            color: ProfileColor::Green,
            custom: Some(Rc::new(CustomLook {
                accent: decode(&theme_accent(look)),
                palette: theme_palette(look).iter().map(|c| decode(c)).collect(),
                window_tint: opaque_theme_tint(look, shown.dark).map(|c| decode(&c)),
                dark: shown.dark,
            })),
        };
        profile_theme(Some(&profile), dark, LookSource::Own, None, true)
    }

    fn themes() -> Vec<(String, Rc<Theme>)> {
        let mut out = Vec::new();
        for mode in ["dark", "light"] {
            for color in PROFILE_COLORS {
                let key = format!("{}:{mode}", color.key());
                out.push((key.clone(), tint_theme(&theme(&key))));
            }
        }
        out.push(("incognito".into(), theme("incognito")));
        for dark in [true, false] {
            for swatch in ["#2E8C9A", "#1B1F3B", "#F2C14E"] {
                let name = format!("custom {swatch} {}", if dark { "dark" } else { "light" });
                out.push((name, tint_theme(&custom(swatch, dark))));
            }
        }
        out
    }

    #[test]
    fn the_neutral_profiles_ghost_stays_the_near_black_and_white_solid_it_was() {
        let dark = hex(profile_surfaces(&theme("neutral:dark")).ghost);
        let light = hex(profile_surfaces(&theme("neutral:light")).ghost);
        assert!(
            color_distance(&dark, "#0F0F14") < 0.04 && chroma(&dark) < 0.01,
            "{dark}"
        );
        assert!(
            color_distance(&light, "#FFFFFF") < 0.02 && chroma(&light) < 0.01,
            "{light}"
        );
    }

    #[test]
    fn a_coloured_profiles_ghost_and_panes_carry_its_hue_and_more_colour_than_neutral() {
        for mode in ["dark", "light"] {
            let neutral = profile_surfaces(&theme(&format!("neutral:{mode}")));
            for color in PROFILE_COLORS
                .into_iter()
                .filter(|c| *c != ProfileColor::Neutral)
            {
                let t = theme(&format!("{}:{mode}", color.key()));
                let s = profile_surfaces(&t);
                let tint = hex(t.backdrop.tint_color);
                for (part, fill) in [
                    ("ghost", s.ghost),
                    ("pane", s.active_panes.rest),
                    ("selected pane", s.active_panes.selected),
                ] {
                    let fill = hex(fill);
                    if chroma(&fill) < 0.004 {
                        continue;
                    }
                    assert!(
                        hue_gap(&fill, &tint) < 0.35,
                        "{}:{mode} {part} {fill} keeps the profile hue",
                        color.key()
                    );
                }
                assert!(
                    chroma(&hex(s.active_panes.rest))
                        > chroma(&hex(neutral.active_panes.rest)) + 0.005,
                    "{}:{mode} panes are tinted",
                    color.key()
                );
            }
        }
    }

    #[test]
    fn the_ghosts_text_reads_at_least_as_well_as_the_selected_rows_in_every_profile() {
        for (name, t) in themes() {
            let s = profile_surfaces(&t);
            let (ghost_text, ghost) = (hex(s.ghost_text), hex(s.ghost));
            assert!(
                contrast_ratio(&ghost_text, &ghost)
                    >= contrast_ratio(&hex(t.row_selected_text), &hex(s.selected_row)) - 1e-9,
                "{name}: {ghost_text} on {ghost}"
            );
        }
    }

    #[test]
    fn split_panes_stand_apart_and_the_shown_panes_title_stays_readable() {
        for (name, t) in themes() {
            let s = profile_surfaces(&t);
            let p = s.active_panes;
            let [row, rest, hover, selected] =
                [s.selected_row, p.rest, p.hover, p.selected].map(hex);
            assert!(
                color_distance(&rest, &row) > 0.02,
                "{name}: pane {rest} on row {row}"
            );
            assert!(
                color_distance(&selected, &rest) > 0.04,
                "{name}: shown pane {selected} against {rest}"
            );
            assert!(
                color_distance(&hover, &rest) > 0.01,
                "{name}: hover {hover} against {rest}"
            );
            assert!(
                contrast_ratio(&hex(t.row_selected_text), &selected) >= MIN_PANE_TEXT_CONTRAST,
                "{name}: shown title on {selected}"
            );
            assert!(
                contrast_ratio(&hex(t.text_tab), &rest) >= MIN_PANE_TEXT_CONTRAST,
                "{name}: title on {rest}"
            );
        }
    }

    #[test]
    fn a_pane_on_a_light_custom_backdrop_steps_away_from_white_titles() {
        let t = tint_theme(&custom("#2E8C9A", true));
        let s = profile_surfaces(&t);
        let (text, row, rest) = (
            hex(t.text_tab),
            hex(s.selected_row),
            hex(s.active_panes.rest),
        );
        let on_row = contrast_ratio(&text, &row);
        assert!(
            contrast_ratio(&text, &rest) >= on_row,
            "{rest} on {row}: {on_row}"
        );
    }

    #[test]
    fn a_tone_near_white_keeps_its_hue_instead_of_clipping_to_another_one() {
        let blue = tone_step("#F5F7FA", "#DCE5ED", 0.03);
        assert!(
            chroma(&blue) < 0.03 && (chroma(&blue) < 0.004 || hue_gap(&blue, "#DCE5ED") < 0.35),
            "{blue}"
        );
        assert_eq!(tone_step("#808080", "#808080", 0.0), "#808080");
    }

    #[test]
    fn the_palette_is_worked_out_once_per_theme() {
        let t = theme("blue:dark");
        assert!(Rc::ptr_eq(&profile_surfaces(&t), &profile_surfaces(&t)));
    }
}
