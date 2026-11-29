// Ported from ardia apps/browser/src/components/ui/theme.ts and opaqueCard.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of those files, with changes.

//! The theme of a scope: the colour roles of one profile colour and mode, with the ink choices, the window tint
//! and the backdrop of the window. `lib/windowTint.ts` comes along, because `themeFor` reads it.
//!
//! Changes from Ardia:
//! - Ardia caches themes in `WeakMap`s keyed by the base palette and the profile theme object, and spreads the
//!   roles into each theme. A theme here owns its [`ColorRoles`] and dereferences to them, and the caches key a
//!   base palette by its revision and a custom look by its `Rc` identity. The constructors return an `Rc<Theme>`,
//!   so one key gives one theme object, as in Ardia.
//! - `layout.row_height`, `row_gap`, `pinned_height` and `card_radius` are functions of the active look, because a
//!   Rust constant cannot read a global.
//! - A custom profile theme is a [`CustomLook`]: one accent, a power-up palette, the window tint and the mode.
//!   Ardia computes these from the stops of the gradient theme (`@ardia/core` `theme.ts`); that port is not here
//!   yet, so the profile store gives them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::Color;

use super::look;
use super::roles::ColorRoles;
use super::tokens::{
    self, BasePalette, PROFILE_COLORS, ProfileColor, ShadowLevel, arc_selected_fill,
    high_contrast_ink, ink, mix, over, profile_color_spec, with_alpha,
};

/// The glow of the selected tab (`theme.ts:237-241`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GlowLevel {
    Full,
    Soft,
    Off,
}

/// Where the window takes its appearance from: the theme's own mode, the app's, or the app's for a utility window
/// (`lib/profileLook.ts` `LookSource`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LookSource {
    #[default]
    Own,
    App,
    Utility,
}

/// The look of a profile: its colour, and a custom theme when it has one (`lib/profileLook.ts`
/// `ProfileLookFields`).
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileLook {
    pub color: ProfileColor,
    pub custom: Option<Rc<CustomLook>>,
}

impl ProfileLook {
    pub const PLUM: ProfileLook = ProfileLook {
        color: ProfileColor::Plum,
        custom: None,
    };
}

/// A custom profile theme as the theme needs it: the accent, the power-up palette, the window tint and the mode.
/// A later port of the gradient theme (`@ardia/core` `theme.ts`) fills it from its stops.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomLook {
    pub accent: Color,
    /// The colours of the power-up; one colour gives a palette of one.
    pub palette: Vec<Color>,
    pub window_tint: [Color; 2],
    /// The mode that the window shows (`shownLook`).
    pub dark: bool,
}

/// The textures of the backdrop layer (`@ardia/core` `THEME_TEXTURES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeTexture {
    Grain,
    Sand,
    Denim,
    Tweed,
}

/// The appearance of the backdrop layer (`@ardia/core` `ThemeMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Auto,
    Light,
    Dark,
}

/// `@ardia/core` `DEFAULT_THEME_ANGLE`.
const DEFAULT_THEME_ANGLE: f32 = 135.0;

/// The backdrop of the window (`theme.ts:20` `backdrop`): the tint of `lib/windowTint.ts` `BackdropTint` and the
/// layer of a gradient theme (`@ardia/core` `ThemeBackdropProps`).
#[derive(Clone, Debug, PartialEq)]
pub struct Backdrop {
    pub tint_color: Color,
    pub tint_alpha: f32,
    pub tint_lightness: f32,
    /// The stops of the gradient theme as flat `r, g, b, a` of 0 to 1 (`flatColors`); empty for a preset.
    pub colors: Vec<f32>,
    pub opacity: f32,
    pub base_alpha: f32,
    pub grain: f32,
    pub texture: ThemeTexture,
    pub appearance: ThemeMode,
    pub angle: f32,
}

/// `lib/profileLook.ts:60-68` `PRESET_BACKDROP`: a preset theme has no gradient layer and no grain. Its tint
/// fields are empty here; [`backdrop_tint`] fills them.
pub const PRESET_BACKDROP: Backdrop = Backdrop {
    tint_color: ink::CLEAR,
    tint_alpha: 0.0,
    tint_lightness: 0.0,
    colors: Vec::new(),
    opacity: 1.0,
    base_alpha: 0.0,
    grain: 0.0,
    texture: ThemeTexture::Grain,
    appearance: ThemeMode::Auto,
    angle: DEFAULT_THEME_ANGLE,
};

/// The theme of a scope (`theme.ts:15-27`). The roles are the fields of [`ColorRoles`].
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub roles: ColorRoles,
    pub row_selected_text: Color,
    pub pinned_divider: Color,
    pub adaptive_ink: bool,
    pub high_contrast_text: bool,
    /// The profile colour of the theme; `None` for incognito.
    pub profile_color: Option<ProfileColor>,
    /// The tint of the window and the layer of a gradient theme.
    pub backdrop: Backdrop,
    /// The window tint: the opaque top and bottom colours.
    pub window_tint: [Color; 2],
    pub power_up_color: Option<Color>,
    pub power_up_palette: Option<Vec<Color>>,
    pub custom: Option<Rc<CustomLook>>,
    /// Both role tables, for a theme that changes mode (`tint_theme`).
    pub palettes: BasePalette,
    /// The window theme under a tint or contrast theme (`surface_theme`); `None` for a window theme.
    pub window: Option<Rc<Theme>>,
}

impl std::ops::Deref for Theme {
    type Target = ColorRoles;

    fn deref(&self) -> &ColorRoles {
        &self.roles
    }
}

/// The sRGB channels of a colour string of Ardia: whole channels of 0 to 255.
fn channels(color: Color) -> [f32; 3] {
    tokens::srgb(color).map(|v| v.round())
}

/// `opaqueCard.ts:4-9`: the card composited over the mean of the window tint.
pub fn opaque_card(theme: &Theme) -> Color {
    // Ardia reads the card and the tint from colour strings, so it composites whole channels.
    let [r, g, b] = channels(theme.card);
    let a = theme.card.a;
    let [top, bottom] = theme.window_tint.map(channels);
    let mean = |i: usize| (top[i] + bottom[i]) / 2.0;
    tokens::from_srgb(
        std::array::from_fn(|i| (a * [r, g, b][i] + (1.0 - a) * mean(i)).round()),
        1.0,
    )
}

/// `theme.ts:51-55` `profileNameColor`.
pub fn profile_name_color(profile: &ProfileLook, dark: bool) -> Color {
    let spec = profile_color_spec(profile.color);
    let base = match &profile.custom {
        Some(custom) => custom.accent,
        None => spec.action.unwrap_or(spec.swatch),
    };
    if dark {
        mix(base, ink::WHITE, 0.6)
    } else {
        mix(base, ink::BLACK, 0.4)
    }
}

const MIN_INK_CONTRAST: f32 = 3.0;

fn contrast(text: Color, row: Color) -> f32 {
    let (a, b) = (tokens::luminance(text), tokens::luminance(row));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `theme.ts:57-68` `inkOn`: white or black ink, the one that reads on every row at 3:1 or better, else the one
/// that reads better on the worst row.
pub fn ink_on(rows: &[Color], dark: bool) -> Color {
    let worst = |text: Color| {
        rows.iter()
            .map(|row| contrast(text, *row))
            .fold(f32::INFINITY, f32::min)
    };
    let (own, other) = if dark {
        (ink::WHITE, ink::BLACK)
    } else {
        (ink::BLACK, ink::WHITE)
    };
    if worst(own) >= MIN_INK_CONTRAST || worst(other) <= worst(own) {
        own
    } else {
        other
    }
}

/// `lib/selectionContrast.ts:15-17`: the Oklab lightness of a colour.
fn oklab_lightness(color: Color) -> f32 {
    let [r, g, b] = tokens::srgb(color).map(|v| v / 255.0);
    let decode = |v: f32| {
        if v.abs() <= 0.040_45 {
            v / 12.92
        } else {
            ((v.abs() + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = [r, g, b].map(decode);
    let l = (0.412_22 * r + 0.536_33 * g + 0.051_44 * b).cbrt();
    let m = (0.211_90 * r + 0.680_70 * g + 0.107_40 * b).cbrt();
    let s = (0.088_30 * r + 0.281_72 * g + 0.629_98 * b).cbrt();
    0.210_45 * l + 0.793_62 * m - 0.004_07 * s
}

pub use selection::MIN_SELECTION_LIGHTNESS;

/// `lib/selectionContrast.ts`.
pub mod selection {
    use super::{oklab_lightness, over, tokens};
    use rune::Color;

    pub const MIN_SELECTION_LIGHTNESS: f32 = 0.06;
    const ALPHA_STEP: f32 = 0.01;
    const MAX_FALLBACK_ALPHA: f32 = 0.5;
    const MAX_LINE_ALPHA: f32 = 0.3;

    /// The smallest lightness change that the fill makes on any backdrop.
    pub fn selection_lightness_delta(fill: Color, backdrops: &[Color]) -> f32 {
        backdrops
            .iter()
            .map(|b| (oklab_lightness(over(fill, *b)) - oklab_lightness(*b)).abs())
            .fold(f32::INFINITY, f32::min)
    }

    fn overlay_at(color: Color, alpha: f32) -> Color {
        let [r, g, b] = tokens::srgb(color);
        tokens::from_srgb([r, g, b], (alpha * 100.0).round() * 2.55 / 255.0)
    }

    fn lifted(fill: Color, fallback: Color, backdrops: &[Color], cap: f32) -> Color {
        let passes =
            |color: Color| selection_lightness_delta(color, backdrops) >= MIN_SELECTION_LIGHTNESS;
        if backdrops.is_empty() || passes(fill) {
            return fill;
        }
        let mut alpha = ALPHA_STEP;
        while alpha <= cap + 1e-9 {
            let shown = overlay_at(fallback, alpha);
            if passes(shown) {
                return shown;
            }
            alpha += ALPHA_STEP;
        }
        overlay_at(fallback, cap)
    }

    pub fn visible_selection(fill: Color, fallback: Color, backdrops: &[Color]) -> Color {
        lifted(fill, fallback, backdrops, MAX_FALLBACK_ALPHA)
    }

    pub fn visible_line(line: Color, ink: Color, backdrops: &[Color]) -> Color {
        lifted(line, ink, backdrops, MAX_LINE_ALPHA)
    }
}

/// `theme.ts:70-79` `arcSelectionRoles`.
fn arc_selection_roles(
    base: &ColorRoles,
    window_tint: &[Color; 2],
    adaptive_ink: bool,
) -> (Color, Color, Color, Color) {
    let tab_selected = if base.dark {
        arc_selected_fill::DARK
    } else {
        selection::visible_selection(arc_selected_fill::LIGHT, ink::BLACK, window_tint)
    };
    let ink_over = |fill: Color| {
        if adaptive_ink {
            ink_on(&window_tint.map(|tint| over(fill, tint)), base.dark)
        } else {
            base.tab_selected_text
        }
    };
    (
        tab_selected,
        selection::visible_selection(
            base.pinned_selected_fill,
            if base.dark { ink::WHITE } else { ink::BLACK },
            window_tint,
        ),
        ink_over(tab_selected),
        ink_over(base.card),
    )
}

/// The key of a preset theme: its colour (`None` is incognito), its mode and the revision of the base palette.
type PresetKey = (Option<ProfileColor>, bool, u32);

/// The tint or the contrast theme of one theme, by its address.
type ThemeCache = RefCell<HashMap<usize, Rc<Theme>>>;

/// The custom themes of one look (by its address), by colour, look source, adaptive ink and palette revision.
type CustomKey = (usize, ProfileColor, LookSource, bool, u32);

thread_local! {
    static TINTS: ThemeCache = RefCell::new(HashMap::new());
    static CONTRASTS: ThemeCache = RefCell::new(HashMap::new());
    static THEMES: RefCell<HashMap<PresetKey, Rc<Theme>>> = RefCell::new(HashMap::new());
    // shortcut: the caches never release a theme, so a custom look that changes while the app runs grows this
    // map; clear it when the profile store can change a look.
    static CUSTOM: RefCell<HashMap<CustomKey, Rc<Theme>>> = RefCell::new(HashMap::new());
}

fn cached(
    map: &'static std::thread::LocalKey<ThemeCache>,
    theme: &Rc<Theme>,
    make: impl FnOnce() -> Rc<Theme>,
) -> Rc<Theme> {
    let key = Rc::as_ptr(theme) as usize;
    if let Some(hit) = map.with(|m| m.borrow().get(&key).cloned()) {
        return hit;
    }
    let made = make();
    map.with(|m| m.borrow_mut().insert(key, Rc::clone(&made)));
    made
}

/// `theme.ts:84-95` `tintTheme`: when the window ink does not read on the tint, the roles of the other mode, with
/// the selection roles of this one.
pub fn tint_theme(theme: &Rc<Theme>) -> Rc<Theme> {
    if !theme.adaptive_ink {
        return Rc::clone(theme);
    }
    cached(&TINTS, theme, || {
        let own = if theme.dark { ink::WHITE } else { ink::BLACK };
        let keeps_own_ink = ink_on(&theme.window_tint, theme.dark) == own;
        if keeps_own_ink {
            return Rc::clone(theme);
        }
        let other = if theme.dark {
            theme.palettes.light
        } else {
            theme.palettes.dark
        };
        Rc::new(Theme {
            roles: ColorRoles {
                tab_selected: theme.tab_selected,
                pinned_selected_fill: theme.pinned_selected_fill,
                ..other
            },
            row_selected_text: theme.row_selected_text,
            window: Some(Rc::clone(theme)),
            ..theme.as_ref().clone()
        })
    })
}

/// `theme.ts:99-117` `contrastTheme`: the text alphas of the high-contrast setting.
pub fn contrast_theme(theme: &Rc<Theme>) -> Rc<Theme> {
    if theme.high_contrast_text {
        return Rc::clone(theme);
    }
    cached(&CONTRASTS, theme, || {
        let ink_at = |alpha: f32| with_alpha(theme.text_primary, alpha);
        let window = theme.window.clone().or_else(|| Some(Rc::clone(theme)));
        Rc::new(Theme {
            roles: ColorRoles {
                text_tab: ink_at(high_contrast_ink::TAB),
                text_secondary: ink_at(high_contrast_ink::SECONDARY),
                text_tertiary: ink_at(high_contrast_ink::TERTIARY),
                placeholder: ink_at(high_contrast_ink::PLACEHOLDER),
                icon: with_alpha(theme.icon, high_contrast_ink::ICON),
                ..theme.roles
            },
            high_contrast_text: true,
            window,
            ..theme.as_ref().clone()
        })
    })
}

/// `theme.ts:119-121` `surfaceTheme`.
pub fn surface_theme(theme: &Rc<Theme>) -> Rc<Theme> {
    theme.window.clone().unwrap_or_else(|| Rc::clone(theme))
}

/// `theme.ts:123-149` `themeFor`: the theme of `"<color>:<dark|light>"` or `"incognito"`. A colour that is not
/// a profile colour gives plum.
pub fn theme_for(key: &str, palette: Option<&BasePalette>) -> Rc<Theme> {
    let (color, mode) = key.split_once(':').unwrap_or((key, ""));
    let color = (color != "incognito").then(|| {
        PROFILE_COLORS
            .iter()
            .copied()
            .find(|c| c.key() == color)
            .unwrap_or(ProfileColor::Plum)
    });
    preset_theme(color, mode == "dark", palette)
}

/// The preset theme of a profile colour and a mode; `None` is incognito, which is always dark.
fn preset_theme(
    color: Option<ProfileColor>,
    dark: bool,
    palette: Option<&BasePalette>,
) -> Rc<Theme> {
    let dark = dark || color.is_none();
    let own = BasePalette::OWN;
    let palette = palette.unwrap_or(&own);
    let cache_key = (color, dark, palette.revision);
    if let Some(hit) = THEMES.with(|t| t.borrow().get(&cache_key).cloned()) {
        return hit;
    }
    let base = if dark { palette.dark } else { palette.light };
    let spec = color.map(profile_color_spec);
    let power_up_color = match &spec {
        None => None,
        Some(spec) if spec.palette.is_some() => Some(spec.power_up.unwrap_or(spec.swatch)),
        Some(_) => Some(ink::NEUTRAL_GREY),
    };
    let (tint_color, neutral) = match &spec {
        Some(spec) => (
            spec.tint
                .unwrap_or_else(|| tint_for_hue(spec.swatch, spec.palette.is_none())),
            spec.palette.is_none(),
        ),
        None => (tokens::INCOGNITO_TINT, true),
    };
    let backdrop = backdrop_tint(tint_color, neutral);
    let window_tint = opaque_tint(&backdrop, base.dark);
    let theme = Rc::new(Theme {
        roles: base,
        row_selected_text: base.tab_selected_text,
        pinned_divider: base.divider,
        adaptive_ink: false,
        high_contrast_text: false,
        profile_color: color,
        backdrop,
        window_tint,
        power_up_color,
        power_up_palette: power_up_color.map(|c| vec![c]),
        custom: None,
        palettes: *palette,
        window: None,
    });
    THEMES.with(|t| t.borrow_mut().insert(cache_key, Rc::clone(&theme)));
    theme
}

/// `lib/windowTint.ts:15` `INACTIVE_FILL`: the fill of a window without a theme colour, by mode.
const INACTIVE_FILL: [[f32; 3]; 2] = [[40.7, 33.1, 31.8], [235.0, 231.0, 230.0]];

/// `lib/windowTint.ts:9` `LIGHTNESS`: the bottom stop of a tint is this much lighter than the top.
const TINT_LIGHTNESS: f32 = 0.25;

/// `lib/windowTint.ts:11-13` `backdropTint`: the tint of a colour. A neutral colour tints at a third of the
/// alpha of a coloured one.
pub fn backdrop_tint(color: Color, neutral: bool) -> Backdrop {
    Backdrop {
        tint_color: color,
        tint_alpha: if neutral { 0.12 } else { 0.36 },
        tint_lightness: TINT_LIGHTNESS,
        ..PRESET_BACKDROP
    }
}

/// `lib/windowTint.ts:17-24` `opaqueTint`: the opaque colours of the top and the bottom of the window: the tint
/// over the fill of an inactive window.
pub fn opaque_tint(backdrop: &Backdrop, dark: bool) -> [Color; 2] {
    let a = backdrop.tint_alpha * if dark { 0.5 } else { 0.75 };
    let under = |i: usize| {
        if dark {
            0.6 * INACTIVE_FILL[0][i]
        } else {
            0.8 * 255.0 + 0.2 * INACTIVE_FILL[1][i]
        }
    };
    let top = tokens::srgb(backdrop.tint_color);
    let bottom = lighten(top, backdrop.tint_lightness);
    let tinted = |c: [f32; 3]| {
        tokens::from_srgb(
            std::array::from_fn(|i| (a * c[i] + (1.0 - a) * under(i)).round()),
            1.0,
        )
    };
    [tinted(top), tinted(bottom)]
}

/// `lib/windowTint.ts:34-37` `lighten`: the colour this much lighter, as channels of 0 to 255.
fn lighten(c: [f32; 3], delta: f32) -> [f32; 3] {
    let [h, s, l] = rgb_to_hsl(c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    hsl_to_rgb(h, s, (l + delta).clamp(0.0, 1.0)).map(|v| v * 255.0)
}

/// `lib/color.ts` `rgbToHsl`.
fn rgb_to_hsl(r: f32, g: f32, b: f32) -> [f32; 3] {
    let (max, min) = (r.max(g.max(b)), r.min(g.min(b)));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d == 0.0 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, s, l]
}

/// `lib/color.ts` `hslToRgb`.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s == 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |mut t: f32| {
        t = if t < 0.0 {
            t + 1.0
        } else if t > 1.0 {
            t - 1.0
        } else {
            t
        };
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 1.0 / 2.0 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0)]
}

/// `lib/windowTint.ts:26-29` `tintForHue`: the hue of the swatch at the palette's saturation and lightness, or a
/// grey of that lightness.
pub fn tint_for_hue(swatch: Color, grey: bool) -> Color {
    let [r, g, b] = tokens::srgb(swatch);
    let [h, _, _] = rgb_to_hsl(r / 255.0, g / 255.0, b / 255.0);
    tokens::from_srgb(
        hsl_to_rgb(h, if grey { 0.0 } else { 0.36 }, 0.527).map(|v| (v * 255.0).round()),
        1.0,
    )
}

/// `theme.ts:151-167` `nearestPreset`: the profile colour nearest in hue.
pub fn nearest_preset(hex_color: Color) -> ProfileColor {
    let hue = |color: Color| {
        let [r, g, b] = tokens::srgb(color);
        rgb_to_hsl(r / 255.0, g / 255.0, b / 255.0)
    };
    let (h, s) = {
        let [h, s, _] = hue(hex_color);
        (h, s)
    };
    if s < 0.12 {
        return ProfileColor::Neutral;
    }
    let mut best = ProfileColor::Plum;
    let mut distance = f32::INFINITY;
    for name in PROFILE_COLORS {
        if name == ProfileColor::Neutral {
            continue;
        }
        let [sh, _, _] = hue(profile_color_spec(name).swatch);
        let d = (sh - h).abs().min(1.0 - (sh - h).abs());
        if d < distance {
            best = name;
            distance = d;
        }
    }
    best
}

/// `theme.ts:169-200` `customTheme`.
fn custom_theme(
    custom: &Rc<CustomLook>,
    color: ProfileColor,
    source: LookSource,
    palette: Option<&BasePalette>,
    adaptive_ink: bool,
) -> Rc<Theme> {
    let dark = custom.dark;
    // The key of Ardia, which has the look source because its `shownLook` reads it, and the layer of the palette.
    let key = (
        Rc::as_ptr(custom) as usize,
        color,
        source,
        adaptive_ink,
        palette.map_or(0, |p| p.revision),
    );
    if let Some(hit) = CUSTOM.with(|c| c.borrow().get(&key).cloned()) {
        return hit;
    }
    let preset = preset_theme(Some(color), dark, palette);
    let (tab_selected, pinned_selected_fill, row_selected_text, tab_selected_text) =
        arc_selection_roles(
            &preset.palettes.roles(dark),
            &custom.window_tint,
            adaptive_ink,
        );
    let theme = Rc::new(Theme {
        roles: ColorRoles {
            tab_selected,
            pinned_selected_fill,
            tab_selected_text,
            ..preset.roles
        },
        row_selected_text,
        pinned_divider: selection::visible_line(
            preset.divider,
            ink_on(&custom.window_tint, dark),
            &custom.window_tint,
        ),
        adaptive_ink,
        profile_color: Some(nearest_preset(custom.accent)),
        // shortcut: the tint over the layer of a preset, with the appearance `auto`; the gradient layer and the
        // appearance rule of `shownLook` come with the port of `@ardia/core` `theme.ts`.
        backdrop: backdrop_tint(custom.accent, false),
        window_tint: custom.window_tint,
        power_up_color: Some(custom.accent),
        power_up_palette: Some(if custom.palette.len() > 1 {
            custom.palette.clone()
        } else {
            vec![custom.palette.first().copied().unwrap_or(custom.accent)]
        }),
        custom: Some(Rc::clone(custom)),
        ..(*preset).clone()
    });
    CUSTOM.with(|c| c.borrow_mut().insert(key, Rc::clone(&theme)));
    theme
}

/// `theme.ts:202-206` `profileTheme`.
pub fn profile_theme(
    profile: Option<&ProfileLook>,
    app_dark: bool,
    source: LookSource,
    palette: Option<&BasePalette>,
    adapt_text_to_color: bool,
) -> Rc<Theme> {
    let plum = ProfileLook::PLUM;
    let profile = profile.unwrap_or(&plum);
    match &profile.custom {
        Some(custom) => custom_theme(custom, profile.color, source, palette, adapt_text_to_color),
        None => preset_theme(Some(profile.color), app_dark, palette),
    }
}

/// `theme.ts:208-211` `profileAccent`.
pub fn profile_accent(profile: Option<&ProfileLook>) -> Color {
    match profile.and_then(|p| p.custom.as_ref()) {
        Some(custom) => custom.accent,
        None => profile_color_spec(profile.map(|p| p.color).unwrap_or(ProfileColor::Plum)).swatch,
    }
}

/// `theme.ts:213-215` `scopedTheme`.
pub fn scoped_theme(
    incognito: bool,
    profile: Option<&ProfileLook>,
    app_dark: bool,
    source: LookSource,
    palette: Option<&BasePalette>,
    adapt_text_to_color: bool,
) -> Rc<Theme> {
    if incognito {
        theme_for("incognito", palette)
    } else {
        profile_theme(profile, app_dark, source, palette, adapt_text_to_color)
    }
}

/// `theme.ts:217-221` `shadowOpacityOf`.
pub fn shadow_opacity_of(level: &ShadowLevel, theme: &Theme) -> f32 {
    match (level.opacity, level.panel_share) {
        (_, Some(share)) => theme.panel_shadow_opacity * share,
        (Some((dark, light)), None) => {
            if theme.dark {
                dark
            } else {
                light
            }
        }
        (None, None) => 0.0,
    }
}

/// The shadow of the selected tab for a glow setting (`theme.ts:235-246`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectedTabGlow {
    pub shadow_color: Color,
    pub shadow_opacity: f32,
    pub shadow_radius: f32,
}

/// `theme.ts:235-246` `selectedTabGlow`.
pub fn selected_tab_glow(theme: &Theme, setting: GlowLevel) -> SelectedTabGlow {
    let (opacity, spread) = match setting {
        GlowLevel::Full => (1.0, 1.0),
        GlowLevel::Soft => (0.45, 0.6),
        GlowLevel::Off => (0.0, 1.0),
    };
    SelectedTabGlow {
        shadow_color: theme.tab_selected_shadow,
        shadow_opacity: opacity,
        shadow_radius: theme.tab_selected_shadow_radius * spread,
    }
}

impl BasePalette {
    /// The roles of a mode.
    pub fn roles(&self, dark: bool) -> ColorRoles {
        if dark { self.dark } else { self.light }
    }
}

impl ProfileColor {
    /// The name of the colour in a theme key.
    pub fn key(self) -> &'static str {
        match self {
            ProfileColor::Plum => "plum",
            ProfileColor::Blue => "blue",
            ProfileColor::Purple => "purple",
            ProfileColor::Pink => "pink",
            ProfileColor::Red => "red",
            ProfileColor::Orange => "orange",
            ProfileColor::Yellow => "yellow",
            ProfileColor::Green => "green",
            ProfileColor::Neutral => "neutral",
        }
    }
}

/// The layout constants of the window (`theme.ts:250-273`).
pub mod layout {
    use super::look;

    pub const SIDEBAR_WIDTH: f32 = 190.0;
    pub const SIDEBAR_HEADER: f32 = 46.0;
    pub const SIDEBAR_INSET: f32 = 9.0;
    pub const PINNED_TOP: f32 = 54.0;
    pub const TOOLBAR_BUTTON: f32 = 30.0;
    pub const TOOLBAR_ICON_CENTERS: [f32; 4] = [21.0, 56.0, 92.0, 127.0];
    pub const BREADCRUMB_X: f32 = 153.0;
    /// `lib/windowButtonLayout.ts:11` `TRAFFIC_LIGHTS_WIDTH`.
    pub const TRAFFIC_LIGHTS_WIDTH: f32 = 78.0;

    /// `layout.rowHeight`: the row height of the active look.
    pub fn row_height() -> f32 {
        look::active_look().metrics.row_height
    }

    /// `layout.rowGap`.
    pub fn row_gap() -> f32 {
        look::active_look().metrics.row_gap
    }

    /// `layout.pinnedHeight`.
    pub fn pinned_height() -> f32 {
        look::active_look().metrics.pinned_height
    }

    /// `layout.cardRadius`: `radius.chrome`.
    pub fn card_radius() -> f32 {
        look::radius(look::RadiusName::Chrome)
    }

    /// `layout.sidebarWidth`: the look's own width, else the default.
    pub fn sidebar_width() -> f32 {
        look::active_look().sidebar_width.unwrap_or(SIDEBAR_WIDTH)
    }
}

#[cfg(test)]
mod tests {
    use super::super::toolbar_colors::{site_scoped_theme, toolbar_palette};
    use super::tokens::{color_roles, hex, shadow};
    use super::*;

    fn parse_hex(s: &str) -> Color {
        let channel = |i: usize| u8::from_str_radix(&s[2 * i + 1..2 * i + 3], 16).unwrap() as f32;
        tokens::from_srgb([channel(0), channel(1), channel(2)], 1.0)
    }

    fn hex_(c: Color) -> String {
        hex(c)
    }

    #[test]
    fn a_preset_theme_keeps_the_roles_of_its_mode() {
        let dark = theme_for("plum:dark", None);
        let light = theme_for("plum:light", None);
        assert_eq!(hex_(dark.accent), "#4A77D4");
        assert_eq!(hex_(light.accent), "#6395FC");
        assert_eq!(hex_(dark.text_primary), "#FFFFFF");
        assert_eq!(hex_(light.text_primary), "#000000");
        assert_eq!(dark.row_selected_text, dark.tab_selected_text);
        assert_eq!(dark.pinned_divider, dark.divider);
        assert!(!dark.adaptive_ink);
        assert_eq!(dark.profile_color, Some(ProfileColor::Plum));
        let incognito = theme_for("incognito", None);
        assert!(incognito.dark);
        assert_eq!(incognito.profile_color, None);
        assert_eq!(incognito.power_up_color, None);
        assert_eq!(hex_(dark.power_up_color.unwrap()), "#B5556B");
        assert_eq!(
            hex_(theme_for("blue:dark", None).power_up_color.unwrap()),
            "#4691C3"
        );
        assert_eq!(
            hex_(theme_for("neutral:dark", None).power_up_color.unwrap()),
            "#808080A6"
        );
    }

    #[test]
    fn one_key_gives_one_theme_object() {
        assert!(Rc::ptr_eq(
            &theme_for("blue:light", None),
            &theme_for("blue:light", None)
        ));
    }

    #[test]
    fn a_base_palette_replaces_the_roles_under_every_profile_colour() {
        let mut nord = BasePalette::OWN;
        nord.revision = 1;
        nord.dark.accent = parse_hex("#88C0D0");
        nord.dark.favicon_tile = parse_hex("#111111");
        nord.light.panel = parse_hex("#ECEFF4");
        nord.light.favicon_tile = parse_hex("#EEEEEE");
        assert_eq!(hex_(theme_for("plum:dark", Some(&nord)).accent), "#88C0D0");
        assert_eq!(hex_(theme_for("plum:light", Some(&nord)).panel), "#ECEFF4");
        assert_eq!(hex_(theme_for("incognito", Some(&nord)).accent), "#88C0D0");
        assert_eq!(
            theme_for("blue:dark", Some(&nord)).window_tint,
            theme_for("blue:dark", None).window_tint
        );
        assert!(!Rc::ptr_eq(
            &theme_for("plum:dark", Some(&nord)),
            &theme_for("plum:dark", None)
        ));
        let mut other = nord;
        other.revision = 2;
        other.dark.accent = parse_hex("#123456");
        assert_eq!(hex_(theme_for("plum:dark", Some(&other)).accent), "#123456");
        assert_eq!(hex_(theme_for("plum:dark", Some(&nord)).accent), "#88C0D0");
        // The roles of the file are the base under a custom theme too, and incognito takes the dark ones.
        assert_eq!(
            hex_(
                profile_theme(
                    Some(&look([ink::WHITE; 2], true)),
                    true,
                    LookSource::Own,
                    Some(&nord),
                    true
                )
                .accent
            ),
            "#88C0D0"
        );
        assert_eq!(
            theme_for("plum:dark", None).accent,
            color_roles(true).accent
        );
        assert_eq!(
            scoped_theme(true, None, false, LookSource::Own, Some(&nord), true).panel,
            color_roles(true).panel
        );
        assert!(
            Rc::ptr_eq(
                &theme_for("plum:dark", Some(&nord)),
                &theme_for("plum:dark", Some(&nord))
            ),
            "a palette gives one theme object"
        );
        // Every cache that is built from the roles depends on the palette.
        let themed = theme_for("plum:dark", Some(&nord));
        assert!(!Rc::ptr_eq(
            &toolbar_palette(&themed, None),
            &toolbar_palette(&theme_for("plum:dark", None), None)
        ));
        let site = site_scoped_theme(&themed, &toolbar_palette(&themed, Some(ink::WHITE)));
        assert_eq!(
            hex_(site.favicon_tile),
            "#EEEEEE",
            "a light site toolbar takes the light role of the file"
        );
    }

    /// A custom look with one solid accent on a window tint (the test gives the tint; a later port of
    /// `lib/profileLook.ts` computes it from the gradient).
    fn look(tint: [Color; 2], dark: bool) -> ProfileLook {
        ProfileLook {
            color: ProfileColor::Neutral,
            custom: Some(Rc::new(CustomLook {
                accent: tint[0],
                palette: vec![tint[0]],
                window_tint: tint,
                dark,
            })),
        }
    }

    fn custom(tint: [Color; 2], dark: bool, app_dark: bool) -> Rc<Theme> {
        profile_theme(
            Some(&look(tint, dark)),
            app_dark,
            LookSource::Own,
            None,
            true,
        )
    }

    fn grey(v: f32) -> Color {
        tokens::from_srgb([v * 255.0; 3], 1.0)
    }

    #[test]
    fn the_presets_keep_the_selected_tab_fill_and_their_pinned_fill() {
        for dark in [true, false] {
            for color in PROFILE_COLORS {
                let theme = theme_for(
                    &format!("{}:{}", color.key(), if dark { "dark" } else { "light" }),
                    None,
                );
                let base = color_roles(dark);
                assert_eq!(theme.tab_selected, base.tab_selected, "{color:?} {dark}");
                assert_eq!(
                    theme.pinned_selected_fill, base.pinned_selected_fill,
                    "{color:?} {dark} pinned"
                );
                assert_eq!(theme.row_selected_text, base.tab_selected_text);
                assert_eq!(theme.tab_selected_text, base.tab_selected_text);
                assert_eq!(theme.pinned_divider, base.divider);
                assert_eq!(
                    theme.text_primary, base.tab_selected_text,
                    "an emphasised title can use textPrimary"
                );
                assert!(
                    Rc::ptr_eq(&tint_theme(&theme), &theme),
                    "the sidebar and the strip keep their palette"
                );
            }
        }
        let incognito = theme_for("incognito", None);
        assert!(
            Rc::ptr_eq(&tint_theme(&incognito), &incognito),
            "incognito keeps its palette too"
        );
    }

    #[test]
    fn ink_keeps_the_mode_colour_until_it_drops_below_three_to_one() {
        let h = |s: &str| parse_hex(s);
        assert_eq!(ink_on(&[h("#9B837E")], true), ink::WHITE);
        assert_eq!(ink_on(&[h("#805C5B")], true), ink::WHITE);
        assert_eq!(ink_on(&[h("#C4C4C4")], true), ink::BLACK);
        assert_eq!(ink_on(&[h("#080808")], true), ink::WHITE);
        assert_eq!(ink_on(&[h("#EEEEEE")], false), ink::BLACK);
        assert_eq!(ink_on(&[h("#4A4A4A")], false), ink::WHITE);
    }

    #[test]
    fn a_dark_custom_colour_gets_the_white_selected_tab_and_its_ink_follows_the_tint() {
        for v in [0.0, 0.02, 0.05, 0.1, 0.2, 0.3] {
            let theme = custom([grey(v); 2], true, true);
            assert!(theme.dark);
            assert_eq!(theme.tab_selected, arc_selected_fill::DARK, "grey {v}");
            assert!(
                tokens::luminance(over(theme.tab_selected, theme.window_tint[0]))
                    > tokens::luminance(theme.window_tint[0])
            );
            assert_eq!(theme.row_selected_text, ink::WHITE, "grey {v}");
            assert!(
                Rc::ptr_eq(&tint_theme(&theme), &theme),
                "a dark tint keeps its white sidebar text"
            );
            assert_eq!(theme.tab_selected_text, color_roles(true).tab_selected_text);
        }
        let white = custom([grey(0.88); 2], true, true);
        assert!(white.dark);
        assert_eq!(
            white.tab_selected_text,
            ink::WHITE,
            "a chip on the card keeps the mode's ink"
        );
        assert_eq!(
            white.row_selected_text,
            ink::BLACK,
            "the selected row takes the ink that reads on it"
        );
        let sidebar = tint_theme(&white);
        assert!(
            !sidebar.dark,
            "a light custom colour in dark mode draws its sidebar in the light palette"
        );
        // SIDEBAR_INK: the sidebar's text, glyphs and hover take the light palette's roles.
        for (name, role, want) in [
            (
                "textPrimary",
                sidebar.text_primary,
                color_roles(false).text_primary,
            ),
            ("textTab", sidebar.text_tab, color_roles(false).text_tab),
            (
                "textSecondary",
                sidebar.text_secondary,
                color_roles(false).text_secondary,
            ),
            (
                "textTertiary",
                sidebar.text_tertiary,
                color_roles(false).text_tertiary,
            ),
            ("icon", sidebar.icon, color_roles(false).icon),
            (
                "iconDisabled",
                sidebar.icon_disabled,
                color_roles(false).icon_disabled,
            ),
            ("mark", sidebar.mark, color_roles(false).mark),
            (
                "placeholder",
                sidebar.placeholder,
                color_roles(false).placeholder,
            ),
            ("tabHover", sidebar.tab_hover, color_roles(false).tab_hover),
            (
                "tabPressed",
                sidebar.tab_pressed,
                color_roles(false).tab_pressed,
            ),
            (
                "pinnedResting",
                sidebar.pinned_resting,
                color_roles(false).pinned_resting,
            ),
            ("divider", sidebar.divider, color_roles(false).divider),
        ] {
            assert_eq!(role, want, "{name}");
        }
        assert_eq!(sidebar.tab_selected, white.tab_selected);
        assert_eq!(sidebar.pinned_selected_fill, white.pinned_selected_fill);
        assert_eq!(sidebar.row_selected_text, ink::BLACK);
        assert_eq!(sidebar.window_tint, white.window_tint);
        assert_eq!(
            white.text_tab,
            color_roles(true).text_tab,
            "the window theme keeps the mode's ink"
        );
    }

    #[test]
    fn a_light_custom_colour_shows_its_selected_tab_against_the_sidebar() {
        let rgb =
            |r: f32, g: f32, b: f32| tokens::from_srgb([r * 255.0, g * 255.0, b * 255.0], 1.0);
        let pink = rgb(0.95, 0.62, 0.78);
        for colour in [
            grey(0.65),
            grey(0.8),
            grey(0.9),
            grey(0.95),
            grey(0.98),
            ink::WHITE,
            rgb(1.0, 0.98, 0.92),
            rgb(0.9, 1.0, 0.95),
            pink,
        ] {
            let theme = custom([colour; 2], false, false);
            assert!(
                selection::selection_lightness_delta(theme.tab_selected, &theme.window_tint)
                    >= selection::MIN_SELECTION_LIGHTNESS - 1e-6,
                "{colour:?} tab"
            );
            assert!(
                selection::selection_lightness_delta(
                    theme.pinned_selected_fill,
                    &theme.window_tint
                ) >= selection::MIN_SELECTION_LIGHTNESS - 1e-6,
                "{colour:?} pinned"
            );
        }
        let light = custom([pink; 2], false, false);
        assert_eq!(
            light.tab_selected,
            arc_selected_fill::LIGHT,
            "a light custom colour gets Arc's white selected tab"
        );
        assert_eq!(light.tab_selected_text, ink::BLACK);
        assert_eq!(light.row_selected_text, ink::BLACK);
        let near_white = custom([ink::WHITE; 2], false, false);
        assert!(
            tokens::luminance(near_white.tab_selected)
                < tokens::luminance(near_white.window_tint[0]),
            "a near-white profile gets a darker selected tab"
        );
        assert_eq!(
            selection::visible_selection(
                arc_selected_fill::DARK,
                ink::BLACK,
                &[parse_hex("#342123")]
            ),
            arc_selected_fill::DARK,
            "a fill that already shows is returned as is"
        );
    }

    #[test]
    fn the_sidebar_text_of_every_custom_colour_reads_on_its_tint_or_takes_the_ink_that_reads_better()
     {
        let rgb =
            |r: f32, g: f32, b: f32| tokens::from_srgb([r * 255.0, g * 255.0, b * 255.0], 1.0);
        let greys = [
            0.0, 0.02, 0.05, 0.1, 0.2, 0.35, 0.5, 0.65, 0.8, 0.9, 0.95, 0.98, 1.0,
        ];
        let tinted = [
            rgb(0.02, 0.03, 0.1),
            rgb(0.1, 0.01, 0.03),
            rgb(1.0, 0.98, 0.92),
            rgb(0.9, 1.0, 0.95),
            rgb(0.05, 0.1, 0.06),
        ];
        for colour in greys.map(grey).into_iter().chain(tinted) {
            for dark in [true, false] {
                let theme = custom([colour; 2], dark, dark);
                let text = tint_theme(&theme).text_primary;
                let other = if theme.dark { ink::BLACK } else { ink::WHITE };
                let worst = |ink: Color| {
                    theme
                        .window_tint
                        .iter()
                        .map(|row| contrast(ink, *row))
                        .fold(f32::INFINITY, f32::min)
                };
                assert!(
                    worst(text) >= MIN_INK_CONTRAST || worst(text) >= worst(other),
                    "{colour:?} {dark}: {text:?} on {:?}",
                    theme.window_tint
                );
            }
        }
    }

    #[test]
    fn the_pinned_divider_reaches_the_selection_floor_on_a_custom_colour() {
        for (tint, dark) in [
            ([grey(0.0); 2], true),
            ([grey(0.88); 2], true),
            ([ink::WHITE; 2], false),
            ([grey(0.5); 2], false),
        ] {
            let theme = custom(tint, dark, dark);
            assert!(
                selection::selection_lightness_delta(theme.pinned_divider, &theme.window_tint)
                    >= selection::MIN_SELECTION_LIGHTNESS - 1e-6,
                "{tint:?}"
            );
            if selection::selection_lightness_delta(theme.divider, &theme.window_tint)
                >= selection::MIN_SELECTION_LIGHTNESS
            {
                assert_eq!(
                    theme.pinned_divider, theme.divider,
                    "{tint:?} already shows"
                );
            }
        }
    }

    #[test]
    fn whatever_is_drawn_on_its_own_surface_inside_a_flipped_tint_gets_the_window_theme_back() {
        let theme = custom([grey(0.88); 2], true, true);
        let tint = tint_theme(&theme);
        assert!(Rc::ptr_eq(&surface_theme(&tint), &theme));
        assert!(Rc::ptr_eq(&surface_theme(&theme), &theme));
        let plum = theme_for("plum:dark", None);
        assert!(Rc::ptr_eq(&surface_theme(&tint_theme(&plum)), &plum));
    }

    #[test]
    fn the_contrast_theme_raises_the_text_alphas_and_keeps_the_window_theme() {
        let theme = theme_for("plum:dark", None);
        let strong = contrast_theme(&theme);
        assert!(strong.high_contrast_text);
        assert_eq!(
            strong.text_tab,
            with_alpha(theme.text_primary, high_contrast_ink::TAB)
        );
        assert_eq!(
            strong.text_secondary,
            with_alpha(theme.text_primary, high_contrast_ink::SECONDARY)
        );
        assert_eq!(
            strong.text_tertiary,
            with_alpha(theme.text_primary, high_contrast_ink::TERTIARY)
        );
        assert_eq!(
            strong.placeholder,
            with_alpha(theme.text_primary, high_contrast_ink::PLACEHOLDER)
        );
        assert_eq!(strong.icon, with_alpha(theme.icon, high_contrast_ink::ICON));
        assert!(Rc::ptr_eq(&contrast_theme(&strong), &strong));
        assert!(Rc::ptr_eq(&surface_theme(&strong), &theme));
        let theme = custom([grey(0.88); 2], true, true);
        let both = contrast_theme(&tint_theme(&theme));
        assert!(Rc::ptr_eq(&surface_theme(&both), &theme));
    }

    #[test]
    fn the_selected_tab_glow_scales_with_its_setting_and_the_shadow_opacity_with_the_mode() {
        let dark = theme_for("plum:dark", None);
        let light = theme_for("plum:light", None);
        let full = selected_tab_glow(&dark, GlowLevel::Full);
        assert_eq!(
            (full.shadow_color, full.shadow_opacity, full.shadow_radius),
            (dark.tab_selected_shadow, 1.0, 15.0)
        );
        assert_eq!(
            selected_tab_glow(&dark, GlowLevel::Soft).shadow_opacity,
            0.45
        );
        assert_eq!(selected_tab_glow(&dark, GlowLevel::Soft).shadow_radius, 9.0);
        assert_eq!(
            (
                selected_tab_glow(&light, GlowLevel::Off).shadow_opacity,
                selected_tab_glow(&light, GlowLevel::Off).shadow_radius
            ),
            (0.0, 12.5)
        );
        assert_eq!(shadow_opacity_of(&shadow::POPOVER, &dark), 0.45);
        assert_eq!(shadow_opacity_of(&shadow::POPOVER, &light), 0.16);
        assert_eq!(shadow_opacity_of(&shadow::DIALOG, &dark), 0.5);
        assert_eq!(shadow_opacity_of(&shadow::CARD, &light), 0.18 * 0.8);
    }

    #[test]
    fn the_nearest_preset_is_the_nearest_hue_and_neutral_below_a_twelfth_saturation() {
        assert_eq!(
            nearest_preset(profile_color_spec(ProfileColor::Blue).swatch),
            ProfileColor::Blue
        );
        assert_eq!(
            nearest_preset(profile_color_spec(ProfileColor::Yellow).swatch),
            ProfileColor::Yellow
        );
        assert_eq!(nearest_preset(grey(0.5)), ProfileColor::Neutral);
        assert_eq!(nearest_preset(parse_hex("#E58A3A")), ProfileColor::Orange);
        assert_eq!(nearest_preset(parse_hex("#B25B6B")), ProfileColor::Pink);
    }

    #[test]
    fn the_profile_name_colour_mixes_the_accent_toward_the_mode_ink() {
        assert_eq!(
            hex_(profile_name_color(&ProfileLook::PLUM, true)),
            "#F1D0D7"
        );
        assert_eq!(
            hex_(profile_name_color(&ProfileLook::PLUM, false)),
            "#85525D"
        );
        let blue = ProfileLook {
            color: ProfileColor::Blue,
            custom: None,
        };
        assert_eq!(
            profile_accent(Some(&blue)),
            profile_color_spec(ProfileColor::Blue).swatch
        );
        assert_eq!(hex_(profile_name_color(&blue, false)), "#2A5775");
        assert_eq!(
            profile_accent(None),
            profile_color_spec(ProfileColor::Plum).swatch
        );
    }

    #[test]
    fn incognito_wins_over_the_profile_and_the_opaque_card_composites_over_the_tint() {
        let green = ProfileLook {
            color: ProfileColor::Green,
            custom: None,
        };
        assert_eq!(
            scoped_theme(true, Some(&green), false, LookSource::Own, None, true).profile_color,
            None
        );
        assert_eq!(
            scoped_theme(false, Some(&green), false, LookSource::Own, None, true).profile_color,
            Some(ProfileColor::Green)
        );
        assert_eq!(
            scoped_theme(false, None, false, LookSource::Own, None, true).profile_color,
            Some(ProfileColor::Plum)
        );
        let dark = theme_for("plum:dark", None);
        // `opaqueCard` of Ardia for the dark and the light plum theme and the dark neutral theme.
        assert_eq!(hex_(opaque_card(&dark)), "#251D1E");
        assert_eq!(hex_(opaque_card(&theme_for("plum:light", None))), "#F9F4F5");
        assert_eq!(
            hex_(opaque_card(&theme_for("neutral:dark", None))),
            "#1A1817"
        );
        assert_eq!(layout::card_radius(), 10.0);
        assert_eq!(
            (
                layout::SIDEBAR_WIDTH,
                layout::SIDEBAR_HEADER,
                layout::SIDEBAR_INSET,
                layout::PINNED_TOP,
                layout::TOOLBAR_BUTTON,
                layout::BREADCRUMB_X,
                layout::TRAFFIC_LIGHTS_WIDTH
            ),
            (190.0, 46.0, 9.0, 54.0, 30.0, 153.0, 78.0)
        );
        assert_eq!(
            (
                layout::row_height(),
                layout::row_gap(),
                layout::pinned_height()
            ),
            (34.0, 3.0, 41.0)
        );
        assert_eq!(layout::TOOLBAR_ICON_CENTERS, [21.0, 56.0, 92.0, 127.0]);
    }

    #[test]
    fn every_preset_tints_the_window_as_ardia_does() {
        // `themeFor` then `opaqueTint`, run on the sources of Ardia.
        let tints =
            |theme: &Theme| [hex_(theme.window_tint[0]), hex_(theme.window_tint[1])].join(" ");
        for (color, dark, light) in [
            ("plum", "#342123 #3B3031", "#E7CFD3 #F2E7E9"),
            ("blue", "#242A30 #343537", "#D0DDE7 #E7EDF2"),
            ("purple", "#262130 #353037", "#D2CFE7 #E8E7F2"),
            ("pink", "#342123 #3B3031", "#E7CFD3 #F2E7E9"),
            ("red", "#342121 #3B3030", "#E7CFD0 #F2E7E7"),
            ("orange", "#342520 #3B3230", "#E7D6CF #F2EAE6"),
            ("yellow", "#342B20 #3B3530", "#E7DFCF #F2EEE6"),
            ("green", "#24302A #343834", "#D0E7DE #E7F2ED"),
            ("neutral", "#1F1B1A #231F1E", "#F0F0F0 #F6F5F5"),
        ] {
            assert_eq!(
                tints(&theme_for(&format!("{color}:dark"), None)),
                dark,
                "{color} dark"
            );
            assert_eq!(
                tints(&theme_for(&format!("{color}:light"), None)),
                light,
                "{color} light"
            );
        }
        assert_eq!(tints(&theme_for("incognito", None)), "#1A1616 #1E1A19");
    }

    #[test]
    fn the_tint_of_a_hue_and_the_backdrop_keep_the_ardia_values() {
        for (color, tint) in [
            ("plum", "#B25B80"),
            ("blue", "#5B8FB2"),
            ("purple", "#625BB2"),
            ("pink", "#B25B6B"),
            ("red", "#B25B5F"),
            ("orange", "#B2745B"),
            ("yellow", "#B2965B"),
            ("green", "#5BB292"),
            ("neutral", "#868686"),
        ] {
            let spec = profile_color_spec(
                PROFILE_COLORS
                    .iter()
                    .copied()
                    .find(|c| c.key() == color)
                    .unwrap(),
            );
            assert_eq!(
                hex_(tint_for_hue(spec.swatch, spec.palette.is_none())),
                tint,
                "{color}"
            );
        }
        let plum = theme_for("plum:dark", None);
        assert_eq!(
            hex_(plum.backdrop.tint_color),
            "#B25B6B",
            "plum names its own tint colour"
        );
        assert_eq!(
            plum.backdrop,
            Backdrop {
                tint_color: plum.backdrop.tint_color,
                tint_alpha: 0.36,
                tint_lightness: 0.25,
                ..PRESET_BACKDROP
            }
        );
        assert_eq!(
            (
                PRESET_BACKDROP.opacity,
                PRESET_BACKDROP.base_alpha,
                PRESET_BACKDROP.grain,
                PRESET_BACKDROP.angle
            ),
            (1.0, 0.0, 0.0, 135.0)
        );
        assert_eq!(
            (
                PRESET_BACKDROP.colors.len(),
                PRESET_BACKDROP.texture,
                PRESET_BACKDROP.appearance
            ),
            (0, ThemeTexture::Grain, ThemeMode::Auto)
        );
        // A neutral colour tints at a third of the alpha of a coloured one.
        assert_eq!(
            (
                theme_for("neutral:light", None).backdrop.tint_alpha,
                theme_for("incognito", None).backdrop.tint_alpha
            ),
            (0.12, 0.12)
        );
        let custom = custom([ink::WHITE; 2], true, true);
        assert_eq!(
            (
                custom.backdrop.tint_color,
                custom.backdrop.tint_alpha,
                custom.backdrop.colors.len()
            ),
            (ink::WHITE, 0.36, 0),
            "a custom theme draws the preset layer"
        );
    }
}
