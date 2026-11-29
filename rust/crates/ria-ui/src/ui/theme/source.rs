// Ria original, no Ardia source.
// The placeholder provider of the theme (issue #218). Ardia reads these values from its stores.

//! The data the theme reads from the state, behind one trait that a store replaces later.
//!
//! Ardia reads the appearance, the profile look, incognito, the two text settings and the look from its stores
//! (`state/config/basePalette.ts`, `state/profiles/hooks.ts`, `lib/activeLook.ts`). Ria has no such store yet, so
//! [`PlaceholderTheme`] gives fixed values. A screen reads the source through [`theme_source`], never through the
//! placeholder type.

use std::cell::RefCell;
use std::rc::Rc;

use super::look::ThemeLook;
use super::theme::{GlowLevel, ProfileLook};
use super::tokens::ProfileColor;

/// Where the theme reads the state.
pub trait ThemeSource {
    /// The appearance of the app: `true` for dark. Later: the settings appearance and the system appearance.
    fn app_dark(&self) -> bool;

    /// The look of the profile of the window. Later: `state/profiles`.
    fn profile(&self) -> ProfileLook;

    /// The window is an incognito window. Later: `state/browser` (the window).
    fn incognito(&self) -> bool;

    /// The setting that raises the alpha of the text. Later: `state/settings`.
    fn high_contrast_text(&self) -> bool;

    /// The setting for the glow of the selected tab. Later: `state/settings`.
    fn selected_tab_glow(&self) -> GlowLevel;

    /// The look of the type, the radii and the sidebar. Later: `lib/themeLook.ts` through `state/settings`.
    fn look(&self) -> ThemeLook;
}

thread_local! {
    static SOURCE: RefCell<Rc<dyn ThemeSource>> = RefCell::new(Rc::new(PlaceholderTheme));
}

/// The theme source of this thread.
pub fn theme_source() -> Rc<dyn ThemeSource> {
    SOURCE.with(|s| Rc::clone(&s.borrow()))
}

/// Replaces the theme source of this thread. A store calls this once when it starts; a test or the gallery calls
/// it to give a source with other values.
pub fn set_theme_source(source: Rc<dyn ThemeSource>) {
    SOURCE.with(|s| *s.borrow_mut() = source);
}

/// The placeholder source: a dark app, a plum profile with no custom look, and the default Ardia look.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlaceholderTheme;

impl ThemeSource for PlaceholderTheme {
    fn app_dark(&self) -> bool {
        true
    }

    fn profile(&self) -> ProfileLook {
        ProfileLook {
            color: ProfileColor::Plum,
            custom: None,
        }
    }

    fn incognito(&self) -> bool {
        false
    }

    fn high_contrast_text(&self) -> bool {
        false
    }

    fn selected_tab_glow(&self) -> GlowLevel {
        GlowLevel::Full
    }

    fn look(&self) -> ThemeLook {
        super::look::DEFAULT_LOOK
    }
}

/// A source with fixed values, for a test or the gallery.
#[derive(Clone, Debug)]
pub struct TestThemeSource {
    pub dark: bool,
    pub profile: ProfileLook,
    pub incognito: bool,
    pub high_contrast: bool,
    pub glow: GlowLevel,
    pub look: ThemeLook,
}

impl Default for TestThemeSource {
    fn default() -> TestThemeSource {
        TestThemeSource {
            dark: true,
            profile: ProfileLook {
                color: ProfileColor::Plum,
                custom: None,
            },
            incognito: false,
            high_contrast: false,
            glow: GlowLevel::Full,
            look: super::look::DEFAULT_LOOK,
        }
    }
}

impl ThemeSource for TestThemeSource {
    fn app_dark(&self) -> bool {
        self.dark
    }

    fn profile(&self) -> ProfileLook {
        self.profile.clone()
    }

    fn incognito(&self) -> bool {
        self.incognito
    }

    fn high_contrast_text(&self) -> bool {
        self.high_contrast
    }

    fn selected_tab_glow(&self) -> GlowLevel {
        self.glow
    }

    fn look(&self) -> ThemeLook {
        self.look
    }
}
