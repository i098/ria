// Ported from ardia apps/browser/src/components/settings/ThemeEditor.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder source of the theme editor (captain order 2026-11-28: UI first, stores later): the profiles,
//! windows and settings that `state/profiles/themeActions`, `lib/profileLook` and `lib/presetLook` give in Ardia.
//! Writes change in-memory state, so the screen responds.
//!
//! Changes from Ardia:
//! - The theme types are the real ones of `ria_state::shared::profile_look` (`ProfileTheme`, `ThemeLook`, …), so
//!   this file holds no copy of them.
//! - `importArcTheme` lists the Arc spaces and opens a menu. Here it sets [`placeholder_theme`].

use std::cell::RefCell;

use ria_state::shared::preset_look::{with_own_look, with_preset_chosen};
use ria_state::shared::profile_look::{
    LookSource, PROFILE_COLOR_NAMES, PresetLookFields, ProfileColor, ProfileTheme, ThemeColor,
    ThemeLook, ThemeMode, ThemeStop, ThemeTexture, space_look_source,
};
use rune::Color;

use crate::ui::theme::tokens::{PROFILE_COLORS, profile_color_spec};

/// What the theme editor reads and writes. A store slice replaces [`PlaceholderThemes`] behind it.
pub trait ThemeSource {
    /// The colour, stored theme and own preset looks of a profile (`useProfile`).
    fn profile(&self, profile_id: &str) -> Option<PresetLookFields>;
    /// The profile of a window and whether the window is private (`useWindow`).
    fn window(&self, window_id: &str) -> Option<(String, bool)>;
    /// `useAppDark`.
    fn app_dark(&self) -> bool;
    /// `spaceLookSource(settings)`.
    fn look_source(&self) -> LookSource;
    /// `choosePresetColor`.
    fn choose_preset(&mut self, profile_id: &str, color: ProfileColor);
    /// `setProfileTheme`.
    fn set_theme(&mut self, profile_id: &str, theme: Option<ProfileTheme>);
    /// `resetPresetTheme`.
    fn reset_preset(&mut self, profile_id: &str);
    /// `importArcTheme`.
    fn import_arc_theme(&mut self, profile_id: &str);
    /// `holdThemedWindowsKeyLook`.
    fn hold_key_look(&mut self, on: bool);
}

/// One preset colour: its value, name and swatch (`PROFILE_COLORS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub color: ProfileColor,
    pub name: &'static str,
    pub swatch: Color,
}

/// The preset colours in the order the swatches draw them.
pub fn placeholder_presets() -> Vec<Preset> {
    PROFILE_COLOR_NAMES
        .into_iter()
        .zip(PROFILE_COLORS)
        .map(|(color, ui)| {
            let spec = profile_color_spec(ui);
            Preset {
                color,
                name: spec.name,
                swatch: spec.swatch,
            }
        })
        .collect()
}

/// The preset of `color`.
pub fn preset(color: ProfileColor) -> Preset {
    placeholder_presets()
        .into_iter()
        .find(|p| p.color == color)
        .expect("every profile colour has a preset")
}

fn rgb(r: f64, g: f64, b: f64) -> ThemeColor {
    ThemeColor { r, g, b, a: 1.0 }
}

/// A two-stop edited theme: plum into orange, with sand noise.
pub fn placeholder_theme() -> ProfileTheme {
    ProfileTheme {
        look: ThemeLook {
            stops: vec![
                ThemeStop {
                    color: rgb(0.78, 0.36, 0.62),
                    x: 0.28,
                    y: 0.3,
                },
                ThemeStop {
                    color: rgb(0.95, 0.62, 0.32),
                    x: 0.74,
                    y: 0.62,
                },
            ],
            intensity: 0.7,
            grain: 0.3,
            texture: ThemeTexture::Sand,
            translucency: 0.6,
            angle: Some(135.0),
        },
        mode: ThemeMode::Auto,
        dark: None,
    }
}

/// A theme at the most stops, the look of the second gallery profile.
fn three_stop_theme() -> ProfileTheme {
    ProfileTheme {
        look: ThemeLook {
            stops: vec![
                ThemeStop {
                    color: rgb(0.3, 0.72, 0.52),
                    x: 0.22,
                    y: 0.62,
                },
                ThemeStop {
                    color: rgb(0.32, 0.56, 0.86),
                    x: 0.78,
                    y: 0.4,
                },
                ThemeStop {
                    color: rgb(0.86, 0.84, 0.4),
                    x: 0.5,
                    y: 0.15,
                },
            ],
            intensity: 0.5,
            grain: 0.0,
            texture: ThemeTexture::Grain,
            translucency: 1.0,
            angle: Some(90.0),
        },
        mode: ThemeMode::Dark,
        dark: None,
    }
}

/// The in-memory theme source.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderThemes {
    pub profiles: Vec<(String, PresetLookFields)>,
    /// Window id, profile id and whether it is private.
    pub windows: Vec<(String, String, bool)>,
    pub app_dark: bool,
    /// `spacesFollowAppearance`.
    pub follows_app: bool,
    /// The last `hold_key_look` call.
    pub key_look_held: bool,
}

impl PlaceholderThemes {
    fn fields(&mut self, profile_id: &str) -> Option<&mut PresetLookFields> {
        self.profiles
            .iter_mut()
            .find(|(id, _)| id == profile_id)
            .map(|(_, p)| p)
    }
}

impl ThemeSource for PlaceholderThemes {
    fn profile(&self, profile_id: &str) -> Option<PresetLookFields> {
        self.profiles
            .iter()
            .find(|(id, _)| id == profile_id)
            .map(|(_, p)| p.clone())
    }
    fn window(&self, window_id: &str) -> Option<(String, bool)> {
        self.windows
            .iter()
            .find(|(id, _, _)| id == window_id)
            .map(|(_, profile, private)| (profile.clone(), *private))
    }
    fn app_dark(&self) -> bool {
        self.app_dark
    }
    fn look_source(&self) -> LookSource {
        space_look_source(self.follows_app)
    }
    fn choose_preset(&mut self, profile_id: &str, color: ProfileColor) {
        let Some(fields) = self.fields(profile_id) else {
            return;
        };
        if let Some(choice) = with_preset_chosen(fields, color) {
            fields.color = choice.color;
            fields.theme = choice.theme;
        }
    }
    fn set_theme(&mut self, profile_id: &str, theme: Option<ProfileTheme>) {
        let Some(fields) = self.fields(profile_id) else {
            return;
        };
        let own = with_own_look(fields, theme);
        fields.theme = own.theme;
        fields.preset_themes = Some(own.preset_themes);
    }
    fn reset_preset(&mut self, profile_id: &str) {
        if self.profile(profile_id).is_some_and(|p| p.theme.is_some()) {
            self.set_theme(profile_id, None);
        }
    }
    fn import_arc_theme(&mut self, profile_id: &str) {
        self.set_theme(profile_id, Some(placeholder_theme()));
    }
    fn hold_key_look(&mut self, on: bool) {
        self.key_look_held = on;
    }
}

/// The gallery's profiles: `p-1` plum with an edited plum and an edited blue, `p-2` green at the most stops, `p-3`
/// blue untouched. Window `w-1` shows `p-3`, `w-private` is a private window of `p-1`.
pub fn placeholder_themes() -> PlaceholderThemes {
    let profile = |id: &str, color, theme, others| {
        (
            id.to_owned(),
            PresetLookFields {
                color,
                theme,
                preset_themes: Some(others),
            },
        )
    };
    let mut blue = placeholder_theme();
    blue.look.stops[0].color = rgb(0.25, 0.45, 0.9);
    blue.look.texture = ThemeTexture::Grain;
    PlaceholderThemes {
        profiles: vec![
            profile(
                "p-1",
                ProfileColor::Plum,
                Some(placeholder_theme()),
                vec![(ProfileColor::Blue, blue)],
            ),
            profile(
                "p-2",
                ProfileColor::Green,
                Some(three_stop_theme()),
                Vec::new(),
            ),
            profile("p-3", ProfileColor::Blue, None, Vec::new()),
        ],
        windows: vec![
            ("w-1".into(), "p-3".into(), false),
            ("w-private".into(), "p-1".into(), true),
        ],
        app_dark: false,
        follows_app: false,
        key_look_held: false,
    }
}

thread_local! {
    static SOURCE: RefCell<PlaceholderThemes> = RefCell::new(placeholder_themes());
}

/// Read the theme source.
pub fn theme_source<R>(read: impl FnOnce(&dyn ThemeSource) -> R) -> R {
    SOURCE.with(|s| read(&*s.borrow()))
}

/// Write the theme source.
pub fn update_theme_source<R>(write: impl FnOnce(&mut dyn ThemeSource) -> R) -> R {
    SOURCE.with(|s| write(&mut *s.borrow_mut()))
}

/// Build `body` with the app mode and the look source set as given, then put them back: one gallery sheet per mode.
pub fn with_look<R>(app_dark: bool, follows_app: bool, body: impl FnOnce() -> R) -> R {
    let set = |look: (bool, bool)| {
        SOURCE.with(|s| {
            let mut s = s.borrow_mut();
            let outer = (s.app_dark, s.follows_app);
            s.app_dark = look.0;
            s.follows_app = look.1;
            outer
        })
    };
    let outer = set((app_dark, follows_app));
    let built = body();
    set(outer);
    built
}

/// Put the placeholder back to its first state (tests).
#[cfg(test)]
pub fn reset_placeholder() {
    SOURCE.with(|s| *s.borrow_mut() = placeholder_themes());
}
