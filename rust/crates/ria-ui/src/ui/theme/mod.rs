// Ported from ardia apps/browser/src/components/ui/{tokens,theme,look,toolbarColors,ThemeOverride,TintInk,nativeForm,toolbarRowContext}.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of those files, with changes.

//! The Ardia theme: colour roles, type scale, radii, shadows, the profile colours, the theme of a scope and the
//! toolbar ink over a site colour. `tokens.rs` has the constants, `roles.rs` the two role tables, `look.rs` the
//! look, `theme.rs` the theme and its caches, `scope.rs` the scopes and two contexts, `toolbar_colors.rs` the
//! site toolbar, `source.rs` the placeholder provider, and `gallery.rs` the kit gallery section (issue #218).

pub mod gallery;
pub mod look;
pub mod roles;
pub mod scope;
pub mod source;
/// The issue names the file `theme/theme.rs`, as Ardia has `ui/theme.ts`.
#[allow(clippy::module_inception)]
pub mod theme;
pub mod tokens;
pub mod toolbar_colors;

pub use roles::{DARK_ROLES, LIGHT_ROLES};
pub use scope::{TOOLBAR_ROWS, ToolbarRow, ToolbarRowKind};
pub use theme::{
    Backdrop, CustomLook, GlowLevel, LookSource, PRESET_BACKDROP, ProfileLook, SelectedTabGlow,
    Theme, ThemeMode, ThemeTexture,
};
pub use tokens::{
    BasePalette, ColorRoles, INCOGNITO_TINT, PROFILE_COLORS, ProfileColor, ProfileColorSpec,
    ShadowLevel, SiteToolbarRoles, TABULAR_NUMS, arc_selected_fill, capsule, close_on_art,
    color_roles, concentric, display, empty_state, hairline, hex, high_contrast_ink, icon_button,
    ink, is_light, luminance, mix, opacity, over, pill_height, popover_width, shadow, sheet_width,
    space, stepper_size, swatch, toast_layout, tooltip, tracking, with_alpha,
};
pub use toolbar_colors::{EasedColor, ToolbarPalette};

pub use look::{
    DEFAULT_LOOK, PerLook, RadiusName, ThemeLook, TypeSize, WeightName, active_look, derive, font,
    line_height, mono_face, radius, sidebar_font, sidebar_icon_size, sidebar_line_height,
    sidebar_points, text_style, type_face, weight, with_face, with_mono,
};
pub use scope::{
    set_window_theme, theme_override, use_native_form, use_scoped_theme, use_theme,
    use_toolbar_row, with_page_theme, with_theme_override, with_tint_ink,
};
pub use source::{PlaceholderTheme, ThemeSource, set_theme_source, theme_source};
pub use theme::{
    contrast_theme, ink_on, layout, nearest_preset, opaque_card, profile_accent,
    profile_name_color, profile_theme, scoped_theme, selected_tab_glow, shadow_opacity_of,
    surface_theme, theme_for, tint_theme,
};
pub use toolbar_colors::{site_scoped_theme, toolbar_palette};

pub use gallery::gallery;
