// Ported from ardia apps/browser/src/components/onboarding/previews/look.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The look of a preview: the theme of a mode and a profile accent, its window tint, the opaque card, the mock
//! page ink and the plain and site-tinted toolbar palettes. Looks are cached by mode and accent; a new base
//! palette revision drops the cache.
//!
//! Changes from Ardia:
//! - The cache is per thread, as Rune draws a window on one thread.
//! - [`sample_look`] is the placeholder input of issue #229: plum and the built-in palette. Later it reads the
//!   profile accent from `state/profiles` and the base palette from `state/config`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::Color;

use super::content::SITE;
use super::tokens::{MOCK_PAGE, Pair, hx};
use crate::ui::theme::theme::{backdrop_tint, opaque_tint, tint_for_hue};
use crate::ui::theme::tokens::profile_color_spec;
use crate::ui::theme::{
    BasePalette, PROFILE_COLORS, ProfileColor, Theme, ToolbarPalette, hex, nearest_preset,
    opaque_card, theme_for, toolbar_palette,
};

/// The colours a preview draws with (`Look`, look.ts:10-21).
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub t: Rc<Theme>,
    pub tint: [Color; 2],
    pub card: Color,
    pub page: Color,
    pub ink: Color,
    pub ink_dim: Color,
    pub ink_faint: Color,
    pub site: Rc<ToolbarPalette>,
    pub plain: Rc<ToolbarPalette>,
}

struct Cache {
    revision: u32,
    looks: HashMap<(bool, String), Rc<Look>>,
}

thread_local! {
    static LOOKS: RefCell<Cache> = RefCell::new(Cache { revision: 0, looks: HashMap::new() });
}

/// `lookFor` (look.ts:26-50): the look of `dark` and the profile `accent` over `palette`.
pub fn look_for(dark: bool, accent: Color, palette: Option<&BasePalette>) -> Rc<Look> {
    let revision = palette.map_or(0, |p| p.revision);
    let key = (dark, hex(accent).to_lowercase());
    LOOKS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.revision != revision {
            cache.looks.clear();
            cache.revision = revision;
        }
        Rc::clone(
            cache
                .looks
                .entry(key)
                .or_insert_with(|| Rc::new(build(dark, accent, palette))),
        )
    })
}

fn build(dark: bool, accent: Color, palette: Option<&BasePalette>) -> Look {
    let mode = if dark { "dark" } else { "light" };
    let exact = PROFILE_COLORS
        .iter()
        .copied()
        .find(|c| hex(profile_color_spec(*c).swatch).eq_ignore_ascii_case(&hex(accent)));
    let color = exact.unwrap_or_else(|| nearest_preset(accent));
    let t = theme_for(&format!("{}:{mode}", color.key()), palette);
    let tint = if exact.is_some() {
        t.window_tint
    } else {
        opaque_tint(&backdrop_tint(tint_for_hue(accent, false), false), dark)
    };
    let card = opaque_card(&Theme {
        window_tint: tint,
        ..(*t).clone()
    });
    let page = MOCK_PAGE[dark as usize];
    Look {
        dark,
        tint,
        card,
        page: hx(page.page),
        ink: hx(page.ink),
        ink_dim: page.ink_dim.color(),
        ink_faint: page.ink_faint.color(),
        site: toolbar_palette(&t, Some(hx(SITE[dark as usize]))),
        plain: toolbar_palette(&t, None),
        t,
    }
}

/// `pick` (look.ts:52): the light or the dark value of `pair`.
pub fn pick<T: Copy>(look: &Look, pair: Pair<T>) -> T {
    pair[look.dark as usize]
}

/// The placeholder look of the previews: plum, the built-in palette, and `dark`.
pub fn sample_look(dark: bool) -> Rc<Look> {
    look_for(dark, profile_color_spec(ProfileColor::Plum).swatch, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{DARK_ROLES, LIGHT_ROLES};

    #[test]
    fn a_profile_swatch_takes_its_preset_theme_and_tint() {
        let blue = profile_color_spec(ProfileColor::Blue).swatch;
        let look = look_for(true, blue, None);
        assert_eq!(look.t.profile_color, Some(ProfileColor::Blue));
        assert!(look.t.dark);
        assert_eq!(look.tint, look.t.window_tint);
        assert_eq!(look.page, hx("#161718"));
        assert!(Rc::ptr_eq(&look, &look_for(true, blue, None)));
    }

    #[test]
    fn another_accent_takes_the_nearest_preset_and_a_hue_tint() {
        let look = look_for(false, hx("#3A7BEA"), None);
        assert!(!look.t.dark);
        assert_ne!(look.tint, look.t.window_tint);
        assert_eq!(look.page, hx("#FFFFFF"));
    }

    #[test]
    fn a_new_palette_revision_drops_the_cached_looks() {
        let plum = profile_color_spec(ProfileColor::Plum).swatch;
        let first = look_for(true, plum, None);
        let palette = BasePalette {
            revision: 7,
            dark: DARK_ROLES,
            light: LIGHT_ROLES,
        };
        let second = look_for(true, plum, Some(&palette));
        assert!(!Rc::ptr_eq(&first, &second));
        assert!(Rc::ptr_eq(&second, &look_for(true, plum, Some(&palette))));
    }

    #[test]
    fn pick_takes_the_dark_value_in_dark() {
        assert_eq!(pick(&sample_look(true), ["light", "dark"]), "dark");
        assert_eq!(pick(&sample_look(false), ["light", "dark"]), "light");
    }
}
