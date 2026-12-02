// Ported from ardia apps/browser/src/components/ui/look.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports lib/themeLook.ts.

//! The look: the type scale, the line heights, the weights, the radii and the font families that a profile theme
//! can change (`lib/themeLook.ts` `ThemeLook`), and the values derived from it (`look.ts`).
//!
//! Changes from Ardia:
//! - Ardia's `font`, `lineHeight`, `radius` and `weight` are getters on the *active* look, a module global that
//!   `activeLook()` reads. Ria has no look store yet, so [`active_look`] reads [`super::source::ThemeSource::look`]
//!   through the placeholder source, and every getter here is a function.
//! - `perLook(make)` caches a value per look object (`WeakMap` semantics on identity). A Rust look is a value, so
//!   [`PerLook`] caches per equal look and rebuilds when the look's fields change.
//! - Ardia text with no family draws in the system font, but Rune's default family is its embedded Inter. So a
//!   look with no family sets [`SYSTEM_FAMILY`] where Ardia sets nothing.

use rune::{Family, TextStyle};
use std::cell::RefCell;
use std::rc::Rc;

use super::source;

/// The type sizes of the default look (`lib/themeLook.ts:5`).
pub mod type_sizes {
    pub const BADGE: f32 = 9.0;
    pub const TINY: f32 = 10.0;
    pub const CAPTION: f32 = 11.0;
    pub const SMALL: f32 = 12.0;
    pub const BODY: f32 = 13.0;
    pub const TITLE: f32 = 15.0;
    pub const LARGE: f32 = 17.0;
}

/// The line height of each type size (`look.ts:5`). `display` is not a type size; its line height scales with the
/// body size (`look.ts:29`).
pub mod line_heights {
    pub const BADGE: f32 = 11.0;
    pub const TINY: f32 = 13.0;
    pub const CAPTION: f32 = 14.0;
    pub const SMALL: f32 = 15.0;
    pub const BODY: f32 = 16.0;
    pub const TITLE: f32 = 20.0;
    pub const LARGE: f32 = 22.0;
    pub const DISPLAY: f32 = 32.0;
}

/// The line heights of prose (`look.ts:6`).
pub mod prose_line_heights {
    pub const SMALL: f32 = 17.0;
    pub const BODY: f32 = 18.0;
}

/// A type size name (`lib/themeLook.ts:19` `TypeSizeName`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeSize {
    Badge,
    Tiny,
    Caption,
    Small,
    Body,
    Title,
    Large,
}

impl TypeSize {
    pub const ALL: [TypeSize; 7] = [
        TypeSize::Badge,
        TypeSize::Tiny,
        TypeSize::Caption,
        TypeSize::Small,
        TypeSize::Body,
        TypeSize::Title,
        TypeSize::Large,
    ];

    /// The size of the default look (`TYPE_SIZES`).
    pub const fn default(self) -> f32 {
        match self {
            TypeSize::Badge => type_sizes::BADGE,
            TypeSize::Tiny => type_sizes::TINY,
            TypeSize::Caption => type_sizes::CAPTION,
            TypeSize::Small => type_sizes::SMALL,
            TypeSize::Body => type_sizes::BODY,
            TypeSize::Title => type_sizes::TITLE,
            TypeSize::Large => type_sizes::LARGE,
        }
    }
}

/// A weight name (`lib/themeLook.ts:20` `WeightName`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeightName {
    Regular,
    Medium,
    Semibold,
    Bold,
}

/// A radius name (`lib/themeLook.ts:22` `RadiusName`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RadiusName {
    None,
    Hair,
    Control,
    Tile,
    Panel,
    Sheet,
    Hero,
    Chrome,
    Toolbar,
    Pinned,
}

/// The row metrics of the sidebar (`lib/themeLook.ts:8` `RowMetrics`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMetrics {
    pub row_height: f32,
    pub row_gap: f32,
    pub pinned_height: f32,
}

/// A radius for every radius name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    pub none: f32,
    pub hair: f32,
    pub control: f32,
    pub tile: f32,
    pub panel: f32,
    pub sheet: f32,
    pub hero: f32,
    pub chrome: f32,
    pub toolbar: f32,
    pub pinned: f32,
}

/// A weight for every weight name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    pub regular: f32,
    pub medium: f32,
    pub semibold: f32,
    pub bold: f32,
}

/// A size for every type size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub badge: f32,
    pub tiny: f32,
    pub caption: f32,
    pub small: f32,
    pub body: f32,
    pub title: f32,
    pub large: f32,
}

/// A theme look (`lib/themeLook.ts:30-42`). Ardia's look also places the chrome parts and maps the icons; Ria has
/// no chrome layout or icon theme yet, so those fields are not here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeLook {
    /// The font family of the UI, or `None` for the sans slot of the app.
    pub family: Option<Family>,
    pub mono: Family,
    pub sizes: Sizes,
    pub weights: Weights,
    pub metrics: RowMetrics,
    /// The width of the sidebar, or `None` for [`super::theme::layout::SIDEBAR_WIDTH`].
    pub sidebar_width: Option<f32>,
    pub sidebar_scale: f32,
    pub radii: Radii,
}

/// `lib/themeLook.ts:4` `WEIGHTS`.
pub const WEIGHTS: Weights = Weights {
    regular: 400.0,
    medium: 500.0,
    semibold: 600.0,
    bold: 700.0,
};

/// `lib/themeLook.ts:6` `RADII`.
pub const RADII: Radii = Radii {
    none: 0.0,
    hair: 2.0,
    control: 4.0,
    tile: 8.0,
    panel: 12.0,
    sheet: 16.0,
    hero: 20.0,
    chrome: 10.0,
    toolbar: 7.0,
    pinned: 10.0,
};

/// `lib/themeLook.ts:7` `ROW_METRICS`.
pub const ROW_METRICS: RowMetrics = RowMetrics {
    row_height: 34.0,
    row_gap: 3.0,
    pinned_height: 41.0,
};

/// `lib/themeLook.ts:8` `MONO_FAMILY`.
pub const MONO_FAMILY: Family = Family::Named("Menlo");

/// The system UI font: SF Pro on macOS (Rune loads Core Text's system font for this name). Where the platform has
/// no such family, Rune draws the sans slot.
pub const SYSTEM_FAMILY: Family = Family::Named("System Font");

/// `lib/themeLook.ts:239` `DEFAULT_LOOK`.
pub const DEFAULT_LOOK: ThemeLook = ThemeLook {
    family: None,
    mono: MONO_FAMILY,
    sizes: Sizes {
        badge: type_sizes::BADGE,
        tiny: type_sizes::TINY,
        caption: type_sizes::CAPTION,
        small: type_sizes::SMALL,
        body: type_sizes::BODY,
        title: type_sizes::TITLE,
        large: type_sizes::LARGE,
    },
    weights: WEIGHTS,
    metrics: ROW_METRICS,
    sidebar_width: None,
    sidebar_scale: 1.0,
    radii: RADII,
};

impl Default for ThemeLook {
    fn default() -> ThemeLook {
        DEFAULT_LOOK
    }
}

impl Sizes {
    pub fn get(self, size: TypeSize) -> f32 {
        match size {
            TypeSize::Badge => self.badge,
            TypeSize::Tiny => self.tiny,
            TypeSize::Caption => self.caption,
            TypeSize::Small => self.small,
            TypeSize::Body => self.body,
            TypeSize::Title => self.title,
            TypeSize::Large => self.large,
        }
    }
}

impl Weights {
    pub fn get(self, weight: WeightName) -> f32 {
        match weight {
            WeightName::Regular => self.regular,
            WeightName::Medium => self.medium,
            WeightName::Semibold => self.semibold,
            WeightName::Bold => self.bold,
        }
    }
}

/// A line height for each type size and for `display`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineHeights {
    pub badge: f32,
    pub tiny: f32,
    pub caption: f32,
    pub small: f32,
    pub body: f32,
    pub title: f32,
    pub large: f32,
    pub display: f32,
}

impl LineHeights {
    pub fn get(self, size: TypeSize) -> f32 {
        match size {
            TypeSize::Badge => self.badge,
            TypeSize::Tiny => self.tiny,
            TypeSize::Caption => self.caption,
            TypeSize::Small => self.small,
            TypeSize::Body => self.body,
            TypeSize::Title => self.title,
            TypeSize::Large => self.large,
        }
    }
}

/// The values that `look.ts` derives from one look.
#[derive(Clone, Debug, PartialEq)]
pub struct Derived {
    /// `font[size]`: the size and the family of each type size.
    pub font: [TextStyle; 7],
    pub line_height: LineHeights,
    /// `sidebarFont[size]`.
    pub sidebar_font: [TextStyle; 7],
    pub sidebar_line_height: LineHeights,
    pub prose_small: f32,
    pub prose_body: f32,
    face: Option<Family>,
    mono: Family,
}

/// `look.ts:23-43` `derive`.
pub fn derive(look: &ThemeLook) -> Derived {
    let face = look.family;
    let ratio = |size: TypeSize| look.sizes.get(size) / size.default();
    let scaled = |value: f32, size: TypeSize| {
        if *look == DEFAULT_LOOK {
            value
        } else {
            (value * ratio(size)).round()
        }
    };
    let style = |points: f32| TextStyle::new(points, 400.0).family(face.unwrap_or(SYSTEM_FAMILY));
    let fonts = TypeSize::ALL.map(|size| style(look.sizes.get(size)));
    let heights = TypeSize::ALL.map(|size| scaled(line_height_of(size), size));
    let line_height = LineHeights {
        badge: heights[0],
        tiny: heights[1],
        caption: heights[2],
        small: heights[3],
        body: heights[4],
        title: heights[5],
        large: heights[6],
        display: scaled(line_heights::DISPLAY, TypeSize::Body),
    };
    let sidebar = |value: f32| (value * look.sidebar_scale).round();
    let sidebar_font = if look.sidebar_scale == 1.0 {
        fonts
    } else {
        TypeSize::ALL.map(|size| style(sidebar(look.sizes.get(size))))
    };
    let sidebar_line_height = if look.sidebar_scale == 1.0 {
        line_height
    } else {
        LineHeights {
            badge: sidebar(line_height.badge),
            tiny: sidebar(line_height.tiny),
            caption: sidebar(line_height.caption),
            small: sidebar(line_height.small),
            body: sidebar(line_height.body),
            title: sidebar(line_height.title),
            large: sidebar(line_height.large),
            display: sidebar(line_height.display),
        }
    };
    Derived {
        font: fonts,
        line_height,
        sidebar_font,
        sidebar_line_height,
        prose_small: scaled(prose_line_heights::SMALL, TypeSize::Small),
        prose_body: scaled(prose_line_heights::BODY, TypeSize::Body),
        face,
        mono: look.mono,
    }
}

fn line_height_of(size: TypeSize) -> f32 {
    match size {
        TypeSize::Badge => line_heights::BADGE,
        TypeSize::Tiny => line_heights::TINY,
        TypeSize::Caption => line_heights::CAPTION,
        TypeSize::Small => line_heights::SMALL,
        TypeSize::Body => line_heights::BODY,
        TypeSize::Title => line_heights::TITLE,
        TypeSize::Large => line_heights::LARGE,
    }
}

impl Derived {
    fn styled(&self, style: TextStyle) -> TextStyle {
        TextStyle {
            family: self.face.unwrap_or(SYSTEM_FAMILY),
            ..style
        }
    }

    fn mono_styled(&self, style: TextStyle) -> TextStyle {
        TextStyle {
            family: self.mono,
            ..style
        }
    }
}

/// The active look, from the theme source.
pub fn active_look() -> ThemeLook {
    source::theme_source().look()
}

thread_local! {
    /// The derived values of the last look that was read, as Ardia's `current()` keeps them.
    static DERIVED: RefCell<(ThemeLook, Rc<Derived>)> = RefCell::new((DEFAULT_LOOK, Rc::new(derive(&DEFAULT_LOOK))));
}

fn derived() -> Rc<Derived> {
    let look = active_look();
    DERIVED.with(|cell| {
        let mut last = cell.borrow_mut();
        if last.0 != look {
            *last = (look, Rc::new(derive(&look)));
        }
        Rc::clone(&last.1)
    })
}

/// `look.ts:47-54` `font`.
pub fn font(size: TypeSize) -> TextStyle {
    derived().font[TypeSize::ALL.iter().position(|s| *s == size).unwrap()]
}

/// `look.ts:56-65` `lineHeight`.
pub fn line_height(size: TypeSize) -> f32 {
    derived().line_height.get(size)
}

/// The line height of the display sizes (`lineHeight.display`).
pub fn display_line_height() -> f32 {
    derived().line_height.display
}

/// `look.ts:67-75` `sidebarFont`.
pub fn sidebar_font(size: TypeSize) -> TextStyle {
    derived().sidebar_font[TypeSize::ALL.iter().position(|s| *s == size).unwrap()]
}

/// `look.ts:77-86` `sidebarLineHeight`.
pub fn sidebar_line_height(size: TypeSize) -> f32 {
    derived().sidebar_line_height.get(size)
}

/// The display line height of the sidebar (`sidebarLineHeight.display`).
pub fn sidebar_display_line_height() -> f32 {
    derived().sidebar_line_height.display
}

/// `look.ts:88-90` `sidebarPoints`.
pub fn sidebar_points(value: f32) -> f32 {
    let scale = active_look().sidebar_scale;
    if scale == 1.0 {
        value
    } else {
        (value * scale).round()
    }
}

/// `look.ts:92-95` `sidebarIconSize`: the size in whole pixels.
pub fn sidebar_icon_size(value: f32) -> f32 {
    let scale = active_look().sidebar_scale;
    if scale == 1.0 {
        value
    } else {
        ((value * scale) / 2.0).round() * 2.0
    }
}

/// `look.ts:97-100` `proseLineHeight`.
pub mod prose_line_height {
    use super::derived;

    pub fn small() -> f32 {
        derived().prose_small
    }

    pub fn body() -> f32 {
        derived().prose_body
    }
}

/// `look.ts:102-107` `weight`.
pub fn weight(name: WeightName) -> f32 {
    active_look().weights.get(name)
}

/// `look.ts:109-120` `radius`.
pub fn radius(name: RadiusName) -> f32 {
    let r = active_look().radii;
    match name {
        RadiusName::None => r.none,
        RadiusName::Hair => r.hair,
        RadiusName::Control => r.control,
        RadiusName::Tile => r.tile,
        RadiusName::Panel => r.panel,
        RadiusName::Sheet => r.sheet,
        RadiusName::Hero => r.hero,
        RadiusName::Chrome => r.chrome,
        RadiusName::Toolbar => r.toolbar,
        RadiusName::Pinned => r.pinned,
    }
}

/// `look.ts:122` `typeFace`.
pub fn type_face() -> Option<Family> {
    derived().face
}

/// A cache that rebuilds its value when the active look changes (`look.ts:124-134` `perLook`).
pub struct PerLook<T> {
    make: fn() -> T,
    made_for: RefCell<Option<ThemeLook>>,
    value: RefCell<Option<Rc<T>>>,
}

impl<T> PerLook<T> {
    pub const fn new(make: fn() -> T) -> PerLook<T> {
        PerLook {
            make,
            made_for: RefCell::new(None),
            value: RefCell::new(None),
        }
    }

    pub fn get(&self) -> Rc<T> {
        let look = active_look();
        let mut made_for = self.made_for.borrow_mut();
        if *made_for != Some(look) {
            *self.value.borrow_mut() = Some(Rc::new((self.make)()));
            *made_for = Some(look);
        }
        Rc::clone(self.value.borrow().as_ref().unwrap())
    }
}

/// `look.ts:136` `monoFace`.
pub fn mono_face() -> Family {
    derived().mono
}

/// `look.ts:138-143` `withFace`: the style with the look's family, or the system font when the look has none.
pub fn with_face(style: TextStyle) -> TextStyle {
    derived().styled(style)
}

/// `look.ts:145-149` `withMono`.
pub fn with_mono(style: TextStyle) -> TextStyle {
    derived().mono_styled(style)
}

/// A text style with the line height of its size: `font(size)` with `lineHeight[size]`, which every Ardia text
/// sets together.
pub fn text_style(size: TypeSize) -> TextStyle {
    font(size).lh(line_height(size))
}

/// The type sizes above the scale (`tokens.ts:315-321`). `title` and `large` take the look's family, `code` its
/// mono family; `wordmark` takes no look family, so it draws in the system font. They live here, not in `tokens`,
/// because two of them read the look.
pub mod display {
    use super::super::tokens::tracking;
    use super::{with_face, with_mono};
    use rune::{TextStyle, tok};

    pub fn title() -> TextStyle {
        with_face(tok::TextStyle::new(22.0, 400.0))
    }

    pub fn large() -> TextStyle {
        with_face(tok::TextStyle::new(26.0, 400.0).tracking(tracking::TIGHT))
    }

    pub fn code() -> TextStyle {
        with_mono(tok::TextStyle::new(26.0, 400.0).tracking(3.0))
    }

    pub const WORDMARK: TextStyle = TextStyle::new(64.0, 400.0)
        .tracking(-1.5)
        .family(super::SYSTEM_FAMILY);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    use rune::tok;

    fn look(sizes: Sizes, sidebar_scale: f32) -> ThemeLook {
        ThemeLook {
            sizes,
            sidebar_scale,
            ..DEFAULT_LOOK
        }
    }

    #[test]
    fn the_default_look_has_ardia_sizes_line_heights_and_radii() {
        assert_eq!(font(TypeSize::Badge).size, 9.0);
        assert_eq!(font(TypeSize::Tiny).size, 10.0);
        assert_eq!(font(TypeSize::Caption).size, 11.0);
        assert_eq!(font(TypeSize::Small).size, 12.0);
        assert_eq!(font(TypeSize::Body).size, 13.0);
        assert_eq!(font(TypeSize::Title).size, 15.0);
        assert_eq!(font(TypeSize::Large).size, 17.0);
        assert_eq!(line_height(TypeSize::Badge), 11.0);
        assert_eq!(line_height(TypeSize::Tiny), 13.0);
        assert_eq!(line_height(TypeSize::Caption), 14.0);
        assert_eq!(line_height(TypeSize::Small), 15.0);
        assert_eq!(line_height(TypeSize::Body), 16.0);
        assert_eq!(line_height(TypeSize::Title), 20.0);
        assert_eq!(line_height(TypeSize::Large), 22.0);
        assert_eq!(display_line_height(), 32.0);
        assert_eq!(prose_line_height::small(), 17.0);
        assert_eq!(prose_line_height::body(), 18.0);
        assert_eq!(
            (
                radius(RadiusName::None),
                radius(RadiusName::Hair),
                radius(RadiusName::Control),
                radius(RadiusName::Tile),
                radius(RadiusName::Panel),
                radius(RadiusName::Sheet),
                radius(RadiusName::Hero),
                radius(RadiusName::Chrome),
                radius(RadiusName::Toolbar),
                radius(RadiusName::Pinned)
            ),
            (0.0, 2.0, 4.0, 8.0, 12.0, 16.0, 20.0, 10.0, 7.0, 10.0)
        );
        assert_eq!(weight(WeightName::Regular), 400.0);
        assert_eq!(weight(WeightName::Medium), 500.0);
        assert_eq!(weight(WeightName::Semibold), 600.0);
        assert_eq!(weight(WeightName::Bold), 700.0);
        assert_eq!(type_face(), None);
        assert_eq!(mono_face(), MONO_FAMILY);
        assert_eq!(
            with_face(tok::TextStyle::new(22.0, 400.0)),
            tok::TextStyle::new(22.0, 400.0).family(SYSTEM_FAMILY)
        );
        assert_eq!(font(TypeSize::Body).family, SYSTEM_FAMILY);
        assert_eq!(
            with_mono(tok::TextStyle::new(26.0, 400.0)).family,
            MONO_FAMILY
        );
        assert_eq!(display::WORDMARK.size, 64.0);
        assert_eq!(display::WORDMARK.tracking, -1.5);
        assert_eq!(
            (
                display::title().size,
                display::large().size,
                display::large().tracking,
                display::code().size,
                display::code().tracking
            ),
            (22.0, 26.0, -0.4, 26.0, 3.0)
        );
        assert_eq!(display::code().family, MONO_FAMILY);
    }

    #[test]
    fn a_non_default_look_scales_line_heights_by_size_ratio() {
        let sizes = Sizes {
            badge: 10.0,
            tiny: 11.0,
            caption: 12.0,
            small: 13.0,
            body: 14.0,
            title: 16.0,
            large: 18.0,
        };
        let d = derive(&look(sizes, 1.0));
        // badge 11 * 10/9 = 12.2 -> 12; tiny 13 * 11/10 = 14.3 -> 14; caption 14 * 12/11 = 15.27 -> 15
        assert_eq!(d.line_height.badge, 12.0);
        assert_eq!(d.line_height.tiny, 14.0);
        assert_eq!(d.line_height.caption, 15.0);
        assert_eq!(d.line_height.body, 17.0); // 16 * 14/13 = 17.23
        assert_eq!(d.line_height.display, 34.0); // 32 * 14/13 = 34.46
        assert_eq!(d.prose_small, 18.0); // 17 * 13/12 = 18.42
        assert_eq!(d.prose_body, 19.0); // 18 * 14/13 = 19.38
    }

    #[test]
    fn the_sidebar_scale_scales_its_sizes_and_line_heights() {
        let d = derive(&ThemeLook {
            sidebar_scale: 15.0 / 13.0,
            ..DEFAULT_LOOK
        });
        assert_eq!(d.sidebar_font[0].size, 10.0); // 9 * 15/13 = 10.38
        assert_eq!(d.sidebar_font[4].size, 15.0); // 13 * 15/13
        assert_eq!(d.sidebar_font[6].size, 20.0); // 17 * 15/13 = 19.6
        assert_eq!(d.sidebar_line_height.body, 18.0); // 16 * 15/13 = 18.46
        let d = derive(&DEFAULT_LOOK);
        assert_eq!(d.sidebar_font, d.font);
        assert_eq!(d.sidebar_line_height, d.line_height);
    }

    #[test]
    fn sidebar_points_and_icon_sizes_round_as_ardia_does() {
        source::set_theme_source(Rc::new(source::TestThemeSource {
            look: ThemeLook {
                sidebar_scale: 15.0 / 13.0,
                ..DEFAULT_LOOK
            },
            ..Default::default()
        }));
        assert_eq!(sidebar_points(10.0), 12.0); // 11.54
        assert_eq!(sidebar_icon_size(10.0), 12.0); // 11.54 / 2 = 5.77 -> 6 -> 12
        assert_eq!(sidebar_icon_size(9.0), 10.0); // 10.38 / 2 = 5.19 -> 5 -> 10
        source::set_theme_source(Rc::new(source::PlaceholderTheme));
        assert_eq!(sidebar_points(10.0), 10.0);
        assert_eq!(sidebar_icon_size(9.0), 9.0);
    }

    #[test]
    fn per_look_rebuilds_when_the_look_changes() {
        static CALLS: AtomicU32 = AtomicU32::new(0);
        fn make() -> f32 {
            CALLS.fetch_add(1, Ordering::SeqCst);
            radius(RadiusName::Chrome)
        }
        let per = PerLook::new(make);
        source::set_theme_source(Rc::new(source::TestThemeSource {
            look: DEFAULT_LOOK,
            ..Default::default()
        }));
        assert_eq!(*per.get(), 10.0);
        assert_eq!(*per.get(), 10.0);
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        let mut radii = RADII;
        radii.chrome = 14.0;
        source::set_theme_source(Rc::new(source::TestThemeSource {
            look: ThemeLook {
                radii,
                ..DEFAULT_LOOK
            },
            ..Default::default()
        }));
        assert_eq!(*per.get(), 14.0);
        assert_eq!(CALLS.load(Ordering::SeqCst), 2);
        source::set_theme_source(Rc::new(source::PlaceholderTheme));
    }

    #[test]
    fn a_look_with_a_family_sets_it_on_its_text() {
        let look = ThemeLook {
            family: Some(Family::Named("Iosevka")),
            ..DEFAULT_LOOK
        };
        let d = derive(&look);
        assert_eq!(d.font[4].family, Family::Named("Iosevka"));
        assert_eq!(
            d.styled(tok::TextStyle::new(22.0, 400.0)).family,
            Family::Named("Iosevka")
        );
    }
}
