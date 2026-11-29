// Ported from ardia apps/browser/src/components/ui/toolbarColors.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The toolbar ink over a site colour, and the eased colour of the toolbar band.
//!
//! Changes from Ardia:
//! - `useEasedColor` is a React hook on `Animated.Value`. Ria has no hook here, so [`EasedColor`] is the state
//!   of one eased colour: set the target, read the colour at a time. A toolbar keeps one in its view state and
//!   redraws while it runs. Ardia interpolates an `rgba()` string, channel by channel; this does the same in
//!   sRGB channels.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::Color;

use super::theme::Theme;
use super::tokens::{SiteToolbarRoles, ink, is_light, site_toolbar_roles, srgb};

/// The colours of the toolbar (toolbarColors.ts:9-19).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarPalette {
    /// The site colour as an opaque `#rrggbb`, or `None` when the bar takes the window's theme.
    pub background: Option<Color>,
    pub text: Color,
    pub secondary: Color,
    pub icon: Color,
    pub icon_disabled: Color,
    pub hover: Color,
    pub pressed: Color,
    pub pill: Color,
    pub divider: Color,
}

impl SiteToolbarRoles {
    fn palette(self, background: Color) -> ToolbarPalette {
        ToolbarPalette {
            background: Some(background),
            text: self.text,
            secondary: self.secondary,
            icon: self.icon,
            icon_disabled: self.icon_disabled,
            hover: self.hover,
            pressed: self.pressed,
            pill: self.pill,
            divider: self.divider,
        }
    }
}

/// The palettes of one theme, by the address of the theme and the bits of the site colour.
type PaletteKey = (usize, [u32; 4]);

// shortcut: like the theme caches (see `theme.rs`), these never release an entry, so a long session that shows
// many site colours grows them by one small entry per colour and theme; clear them when the theme cache can drop.
thread_local! {
    static PALETTES: RefCell<HashMap<PaletteKey, Rc<ToolbarPalette>>> = RefCell::new(HashMap::new());
    static SITE_THEMES: RefCell<HashMap<(usize, usize), Rc<Theme>>> = RefCell::new(HashMap::new());
}

fn color_key(color: Option<Color>) -> [u32; 4] {
    color.map_or([u32::MAX; 4], |c| {
        [c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()]
    })
}

/// `toolbarColors.ts:24-48` `toolbarPalette`: the plain roles of the theme when the site has no colour, else the
/// site toolbar roles by the lightness of the site colour.
pub fn toolbar_palette(theme: &Rc<Theme>, website_color: Option<Color>) -> Rc<ToolbarPalette> {
    let key = (Rc::as_ptr(theme) as usize, color_key(website_color));
    if let Some(hit) = PALETTES.with(|p| p.borrow().get(&key).cloned()) {
        return hit;
    }
    let palette = match website_color {
        None => ToolbarPalette {
            background: None,
            text: theme.text_primary,
            secondary: theme.text_secondary,
            icon: theme.icon,
            icon_disabled: theme.icon_disabled,
            hover: theme.toolbar_hover,
            pressed: theme.toolbar_pressed,
            pill: theme.url_pill,
            divider: theme.divider,
        },
        // Ardia keeps the first seven characters (`#rrggbb`) of a hex colour: the colour without its alpha.
        Some(color) => {
            let mut opaque = color;
            opaque.a = 1.0;
            if is_light(opaque) {
                site_toolbar_roles::ON_LIGHT.palette(opaque)
            } else {
                site_toolbar_roles::ON_DARK.palette(opaque)
            }
        }
    };
    let palette = Rc::new(palette);
    PALETTES.with(|p| p.borrow_mut().insert(key, Rc::clone(&palette)));
    palette
}

/// `toolbarColors.ts:52-75` `siteScopedTheme`: the window theme with the ink of the site toolbar. The theme
/// itself when the site has no colour.
pub fn site_scoped_theme(theme: &Rc<Theme>, palette: &ToolbarPalette) -> Rc<Theme> {
    let Some(background) = palette.background else {
        return Rc::clone(theme);
    };
    let key = (Rc::as_ptr(theme) as usize, palette as *const _ as usize);
    if let Some(hit) = SITE_THEMES.with(|s| s.borrow().get(&key).cloned()) {
        return hit;
    }
    let light = is_light(background);
    let roles = theme.palettes.roles(!light);
    let scoped = Rc::new(Theme {
        roles: super::roles::ColorRoles {
            dark: !light,
            favicon_tile: roles.favicon_tile,
            text_primary: palette.text,
            text_tab: palette.text,
            text_secondary: palette.secondary,
            text_tertiary: palette.secondary,
            icon: palette.icon,
            icon_disabled: palette.icon_disabled,
            toolbar_hover: palette.hover,
            toolbar_pressed: palette.pressed,
            divider: palette.divider,
            ..theme.roles
        },
        ..theme.as_ref().clone()
    });
    SITE_THEMES.with(|s| s.borrow_mut().insert(key, Rc::clone(&scoped)));
    scoped
}

/// The duration of the fade: `components/ui/motion.ts:49` `duration.base`, in seconds.
const EASE_DURATION: f64 = 0.150;

/// `curve.enter`: an out-cubic (`motion.ts:8` `Easing.out(Easing.cubic)`), `1 - (1 - t)^3`.
fn curve_enter(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// The state of `useEasedColor` (toolbarColors.ts:77-92; rust/ANIMATIONS.md A-025, A-051): the colour eases to a
/// new target in [`EASE_DURATION`] on [`curve_enter`]; a cleared colour fades to transparent. A toolbar keeps one
/// in its view state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EasedColor {
    from: Color,
    to: Color,
    started: Option<f64>,
}

impl EasedColor {
    /// A new eased colour at `color`, as the hook starts at progress 1.
    pub fn new(color: Option<Color>) -> EasedColor {
        EasedColor {
            from: color.unwrap_or(ink::CLEAR),
            to: color.unwrap_or(ink::CLEAR),
            started: None,
        }
    }

    /// `useEasedColor(color, 150 ms)`, to call on each build: the colour to draw at `now` (seconds). A colour
    /// eases in without its alpha; `None` fades the last colour to transparent.
    pub fn use_eased_color(&mut self, color: Option<Color>, now: f64) -> Color {
        let target = match color {
            Some(color) => Color { a: 1.0, ..color },
            None => Color { a: 0.0, ..self.to },
        };
        if target != self.to {
            self.from = self.to;
            self.to = target;
            self.started = Some(now);
        }
        let Some(started) = self.started else {
            return self.to;
        };
        let t = ((now - started) / EASE_DURATION) as f32;
        if t >= 1.0 {
            return self.to;
        }
        let e = curve_enter(t);
        let (a, b) = (srgb(self.from), srgb(self.to));
        super::tokens::from_srgb(
            [
                a[0] + (b[0] - a[0]) * e,
                a[1] + (b[1] - a[1]) * e,
                a[2] + (b[2] - a[2]) * e,
            ],
            self.from.a + (self.to.a - self.from.a) * e,
        )
    }

    /// `true` while the ease runs at `now`; the toolbar redraws until it ends.
    pub fn running(&self, now: f64) -> bool {
        self.started
            .is_some_and(|started| now < started + EASE_DURATION)
    }
}

#[cfg(test)]
mod tests {
    use super::super::theme::{LookSource, profile_theme, theme_for};
    use super::super::tokens::{BasePalette, hex};
    use super::*;

    fn c(s: &str) -> Color {
        let h = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap() as f32;
        super::super::tokens::from_srgb([h(1), h(3), h(5)], 1.0)
    }

    #[test]
    fn a_base_palette_gives_its_own_toolbar_palette() {
        let own = theme_for("plum:dark", None);
        let other = theme_for(
            "plum:dark",
            Some(&BasePalette {
                revision: 1,
                ..BasePalette::OWN
            }),
        );
        assert!(!Rc::ptr_eq(
            &toolbar_palette(&other, None),
            &toolbar_palette(&own, None)
        ));
    }

    #[test]
    fn with_no_website_colour_the_bar_keeps_the_window_theme() {
        let dark = profile_theme(None, true, LookSource::Own, None, true);
        let palette = toolbar_palette(&dark, None);
        assert_eq!(palette.background, None);
        assert_eq!(palette.text, dark.text_primary);
        assert!(Rc::ptr_eq(&site_scoped_theme(&dark, &palette), &dark));
        assert!(
            Rc::ptr_eq(&toolbar_palette(&dark, None), &palette),
            "the same site colour gives the same palette"
        );
    }

    #[test]
    fn a_light_site_in_a_dark_theme_gets_the_light_ink() {
        let dark = profile_theme(None, true, LookSource::Own, None, true);
        let palette = toolbar_palette(&dark, Some(c("#F3EEE4")));
        let scoped = site_scoped_theme(&dark, &palette);
        assert!(!scoped.dark);
        assert_eq!(scoped.text_tab, site_toolbar_roles::ON_LIGHT.text);
        assert_eq!(scoped.text_tertiary, site_toolbar_roles::ON_LIGHT.secondary);
        assert_eq!(scoped.icon, palette.icon);
        assert_eq!(scoped.toolbar_hover, palette.hover);
        assert_eq!(scoped.toolbar_pressed, palette.pressed);
        assert_eq!(scoped.divider, palette.divider);
        assert_eq!(
            scoped.favicon_tile,
            super::super::roles::LIGHT_ROLES.favicon_tile
        );
        assert_eq!(scoped.accent, dark.accent);
        assert_eq!(hex(palette.background.unwrap()), "#F3EEE4");
        // Ardia keeps the first seven characters of a colour: its alpha is dropped.
        let translucent = toolbar_palette(
            &dark,
            Some(Color {
                a: 0.4,
                ..c("#F3EEE4")
            }),
        );
        assert_eq!(hex(translucent.background.unwrap()), "#F3EEE4");
        assert!(
            !Rc::ptr_eq(&translucent, &palette),
            "the cache keys the colour it was given"
        );
    }

    #[test]
    fn a_dark_site_in_a_light_theme_gets_the_dark_ink() {
        let light = profile_theme(None, false, LookSource::Own, None, true);
        let scoped = site_scoped_theme(&light, &toolbar_palette(&light, Some(c("#1F1F1F"))));
        assert!(scoped.dark);
        assert_eq!(scoped.text_tab, site_toolbar_roles::ON_DARK.text);
        assert_eq!(scoped.icon, site_toolbar_roles::ON_DARK.icon);
        assert_eq!(
            scoped.favicon_tile,
            super::super::roles::DARK_ROLES.favicon_tile
        );
    }

    #[test]
    fn the_same_site_colour_gives_the_same_theme_object() {
        let dark = profile_theme(None, true, LookSource::Own, None, true);
        let a = site_scoped_theme(&dark, &toolbar_palette(&dark, Some(c("#1F1F1F"))));
        let b = site_scoped_theme(&dark, &toolbar_palette(&dark, Some(c("#1F1F1F"))));
        assert!(Rc::ptr_eq(&a, &b));
    }

    #[test]
    fn an_eased_colour_eases_in_150_ms_on_an_out_cubic_and_fades_out_when_cleared() {
        let target = c("#CC3300");
        let mut eased = EasedColor::new(Some(c("#336699")));
        assert_eq!(
            hex(eased.use_eased_color(Some(c("#336699")), 10.0)),
            "#336699"
        );
        // A new target starts from the old one.
        assert_eq!(hex(eased.use_eased_color(Some(target), 10.0)), "#336699");
        assert!(eased.running(10.07));
        // Half way, an out-cubic has covered seven eighths.
        let got = srgb(eased.use_eased_color(Some(target), 10.075)).map(|v| v.round());
        let want = [
            51.0 + (204.0 - 51.0) * 0.875,
            102.0 + (51.0 - 102.0) * 0.875,
            153.0 * 0.125,
        ];
        for (got, want) in got.into_iter().zip(want) {
            assert!((got - want).abs() <= 1.0, "{got:?} vs {want:?}");
        }
        assert_eq!(hex(eased.use_eased_color(Some(target), 10.150)), "#CC3300");
        assert!(!eased.running(10.150));
        // A colour eases in without its alpha; the current target does not restart the ease.
        eased.use_eased_color(Some(Color { a: 0.4, ..target }), 20.0);
        assert!(!eased.running(20.0));
        assert_eq!(hex(eased.use_eased_color(Some(target), 20.0)), "#CC3300");
        // A cleared colour fades the last colour to transparent.
        assert_eq!(hex(eased.use_eased_color(None, 30.0)), "#CC3300");
        assert_eq!(hex(eased.use_eased_color(None, 30.150)), "#CC330000");
        assert_eq!(
            EasedColor::new(None).use_eased_color(None, 40.0),
            ink::CLEAR
        );
    }
}
