// Ported from ardia apps/browser/src/components/ui/tokens.ts:17-215 at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The dark and the light colour roles (`darkRoles`, `lightRoles`).
//!
//! Ardia writes each role as a CSS colour string. Rune draws linear sRGB, so every value here is that string
//! decoded at port time; the comment at the end of a line is the Ardia string. `gen_roles.py` in the task
//! material regenerates this file from `tokens.ts`; do not edit a number by hand.

use rune::Color;

/// Every colour role of a mode. The names are the keys of `darkRoles`; a field that ends in `_opacity` or
/// `grain` is a number, `dark` is the mode, and the rest are colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorRoles {
    pub dark: bool,
    pub grain: f32,
    pub card: Color,
    pub card_edge: Color,
    pub divider: Color,
    pub text_primary: Color,
    pub text_tab: Color,
    pub text_secondary: Color,
    pub text_tertiary: Color,
    pub icon: Color,
    pub icon_disabled: Color,
    pub mark: Color,
    pub tab_hover: Color,
    pub tab_pressed: Color,
    pub tab_selected: Color,
    pub tab_selected_text: Color,
    pub tab_selected_border: [Color; 2],
    pub tab_selected_shadow: Color,
    pub tab_selected_shadow_radius: f32,
    pub pinned_resting: Color,
    pub pinned_resting_stroke: Color,
    pub pinned_selected_fill: Color,
    pub pinned_selected_rim: Color,
    pub pinned_selected_outline: Color,
    pub toolbar_hover: Color,
    pub toolbar_pressed: Color,
    pub url_pill: Color,
    pub panel: Color,
    pub panel_border: Color,
    pub panel_shadow_opacity: f32,
    pub scrim: Color,
    pub row_selected: Color,
    pub row_hover: Color,
    pub command_bar_selected: Color,
    pub command_bar_hover: Color,
    pub selection: Color,
    pub placeholder: Color,
    pub chip_border: Color,
    pub chip_text: Color,
    pub go_button: Color,
    pub go_button_hover: Color,
    pub go_button_pressed: Color,
    pub go_button_idle: Color,
    pub ntp_bar_solid: Color,
    pub ntp_bar_border: Color,
    pub accent: Color,
    pub favicon_tile: Color,
    pub drop_zone_fill: Color,
    pub popover_fill: Color,
    pub popover_tint: Color,
    pub popover_border: Color,
    pub popover_row_pressed: Color,
    pub prompt_fill: Color,
    pub prompt_fill_hover: Color,
    pub prompt_fill_pressed: Color,
    pub toggle_off: Color,
    pub tooltip_fill: Color,
    pub tooltip_ring: Color,
    pub tooltip_text: Color,
    pub on_primary: Color,
    pub ring_radio_fill: Color,
    pub ring_radio_border: Color,
    pub ring_radio_on: Color,
    pub hud_close_fill: Color,
    pub hud_close_hover: Color,
    pub hud_close_border: Color,
    pub hud_close_glyph: Color,
    pub group_fill: Color,
    pub group_border: Color,
    pub control: Color,
    pub control_hover: Color,
    pub control_pressed: Color,
    pub control_border: Color,
    pub field: Color,
    pub field_border: Color,
    pub switch_off: Color,
    pub knob_border: Color,
    pub form_accent: Color,
    pub form_accent_pressed: Color,
    pub on_accent: Color,
    pub destructive: Color,
    pub warning: Color,
    pub success: Color,
    pub search_flash: Color,
    pub badge_fill: Color,
    pub chip_fill: Color,
    pub progress_track: Color,
    pub toast_fill: Color,
}

/// Ardia `dark_roles` (tokens.ts:17). One line per role,
/// so that the Ardia string stays beside its value.
#[rustfmt::skip]
pub const DARK_ROLES: ColorRoles = ColorRoles {
    dark: true,
    grain: 0.006,
    card: Color { r: 0.006048833, g: 0.006048833, b: 0.006048833, a: 0.5 }, // rgba(18,18,18,0.5)
    card_edge: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.35 }, // rgba(0,0,0,0.35)
    divider: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.09 }, // rgba(255,255,255,0.09)
    text_primary: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    text_tab: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.78039217 }, // #FFFFFFC7
    text_secondary: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.5019608 }, // #FFFFFF80
    text_tertiary: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.34901962 }, // #FFFFFF59
    icon: Color { r: 0.9301109, g: 0.91309863, b: 1.0, a: 0.7764706 }, // #F7F5FFC6
    icon_disabled: Color { r: 0.9301109, g: 0.91309863, b: 1.0, a: 0.3019608 }, // #F7F5FF4D
    mark: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    tab_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.16 }, // rgba(255,255,255,0.16)
    tab_pressed: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.31 }, // rgba(255,255,255,0.31)
    tab_selected: Color { r: 0.006048833, g: 0.006048833, b: 0.006048833, a: 0.5 }, // rgba(18,18,18,0.5)
    tab_selected_text: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    tab_selected_border: [
        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.15 }, // rgba(255,255,255,0.15)
        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.15 }, // rgba(255,255,255,0.15)
    ],
    tab_selected_shadow: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.15 }, // rgba(255,255,255,0.15)
    tab_selected_shadow_radius: 15.0,
    pinned_resting: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.1 }, // rgba(255,255,255,0.1)
    pinned_resting_stroke: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }, // rgba(255,255,255,0.14)
    pinned_selected_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.25 }, // rgba(255,255,255,0.25)
    pinned_selected_rim: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.85 }, // rgba(0,0,0,0.85)
    pinned_selected_outline: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.2 }, // rgba(255,255,255,0.2)
    toolbar_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.1 }, // rgba(255,255,255,0.1)
    toolbar_pressed: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.18 }, // rgba(255,255,255,0.18)
    url_pill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.07 }, // rgba(255,255,255,0.07)
    panel: Color { r: 0.023153367, g: 0.023153367, b: 0.023153367, a: 1.0 }, // #2A2A2A
    panel_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.1 }, // rgba(255,255,255,0.1)
    panel_shadow_opacity: 0.5,
    scrim: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.35 }, // rgba(0,0,0,0.35)
    row_selected: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.22 }, // rgba(255,255,255,0.22)
    row_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.07 }, // rgba(255,255,255,0.07)
    command_bar_selected: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.145 }, // rgba(255,255,255,0.145)
    command_bar_hover: Color { r: 0.18782078, g: 0.20507874, b: 0.23839757, a: 0.32 }, // rgba(120,125,134,0.32)
    selection: Color { r: 0.18782078, g: 0.20507874, b: 0.23839757, a: 0.7 }, // rgba(120,125,134,0.7)
    placeholder: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.5294118 }, // #FFFFFF87
    chip_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.15 }, // rgba(255,255,255,0.15)
    chip_text: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.6 }, // #FFFFFF99
    go_button: Color { r: 0.7156935, g: 0.59720176, b: 0.6866853, a: 1.0 }, // #DCCBD8
    go_button_hover: Color { r: 0.7912979, g: 0.6866853, b: 0.7605245, a: 1.0 }, // #E6D8E2
    go_button_pressed: Color { r: 0.58407843, g: 0.47932017, b: 0.5583404, a: 1.0 }, // #C9B8C5
    go_button_idle: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 }, // rgba(255,255,255,0.08)
    ntp_bar_solid: Color { r: 0.026241222, g: 0.026241222, b: 0.026241222, a: 1.0 }, // #2D2D2D
    ntp_bar_border: Color { r: 0.18782078, g: 0.20507874, b: 0.23839757, a: 0.32 }, // rgba(120,125,134,0.32)
    accent: Color { r: 0.06847817, g: 0.18447499, b: 0.65837485, a: 1.0 }, // #4A77D4
    favicon_tile: Color { r: 0.9301109, g: 0.91309863, b: 1.0, a: 0.2 }, // rgba(247,245,255,0.2)
    drop_zone_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.06 }, // rgba(255,255,255,0.06)
    popover_fill: Color { r: 0.019382361, g: 0.019382361, b: 0.019382361, a: 0.94 }, // rgba(38,38,38,0.94)
    popover_tint: Color { r: 0.019382361, g: 0.019382361, b: 0.019382361, a: 0.72 }, // rgba(38,38,38,0.72)
    popover_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }, // rgba(255,255,255,0.14)
    popover_row_pressed: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.12 }, // rgba(255,255,255,0.12)
    prompt_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.1 }, // rgba(255,255,255,0.1)
    prompt_fill_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }, // rgba(255,255,255,0.14)
    prompt_fill_pressed: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.18 }, // rgba(255,255,255,0.18)
    toggle_off: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.16 }, // rgba(255,255,255,0.16)
    tooltip_fill: Color { r: 0.019382361, g: 0.019382361, b: 0.019382361, a: 1.0 }, // #262626
    tooltip_ring: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.4 }, // rgba(0,0,0,0.4)
    tooltip_text: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.85 }, // rgba(255,255,255,0.85)
    on_primary: Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, // #000000
    ring_radio_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.1 }, // rgba(255,255,255,0.1)
    ring_radio_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.25 }, // rgba(255,255,255,0.25)
    ring_radio_on: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    hud_close_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.078431375 }, // #FFFFFF14
    hud_close_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.3019608 }, // #FFFFFF4D
    hud_close_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.12156863 }, // #FFFFFF1F
    hud_close_glyph: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.9019608 }, // #FFFFFFE6
    group_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.045 }, // rgba(255,255,255,0.045)
    group_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.07 }, // rgba(255,255,255,0.07)
    control: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.1 }, // rgba(255,255,255,0.1)
    control_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }, // rgba(255,255,255,0.14)
    control_pressed: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.2 }, // rgba(255,255,255,0.2)
    control_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 }, // rgba(255,255,255,0.08)
    field: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.25 }, // rgba(0,0,0,0.25)
    field_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.12 }, // rgba(255,255,255,0.12)
    switch_off: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }, // rgba(255,255,255,0.14)
    knob_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    form_accent: Color { r: 0.00303527, g: 0.23074006, b: 1.0, a: 1.0 }, // #0A84FF
    form_accent_pressed: Color { r: 0.0, g: 0.116970666, b: 0.63075715, a: 1.0 }, // #0060D0
    on_accent: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    destructive: Color { r: 1.0, g: 0.059511237, b: 0.04231141, a: 1.0 }, // #FF453A
    warning: Color { r: 1.0, g: 0.34670407, b: 0.00303527, a: 1.0 }, // #FF9F0A
    success: Color { r: 0.029556835, g: 0.63759685, b: 0.09758735, a: 1.0 }, // #30D158
    search_flash: Color { r: 0.00303527, g: 0.23074006, b: 1.0, a: 0.22 }, // rgba(10,132,255,0.22)
    badge_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.15 }, // rgba(255,255,255,0.15)
    chip_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.1 }, // rgba(255,255,255,0.1)
    progress_track: Color { r: 0.1651322, g: 0.18447499, b: 0.22322796, a: 1.0 }, // #717782
    toast_fill: Color { r: 0.02518686, g: 0.023153367, b: 0.024157632, a: 0.9 }, // rgba(44,42,43,0.9)
};

/// Ardia `light_roles` (tokens.ts:118). One line per role,
/// so that the Ardia string stays beside its value.
#[rustfmt::skip]
pub const LIGHT_ROLES: ColorRoles = ColorRoles {
    dark: false,
    grain: 0.05,
    card: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.7 }, // rgba(255,255,255,0.7)
    card_edge: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.08 }, // rgba(0,0,0,0.08)
    divider: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.09 }, // rgba(0,0,0,0.09)
    text_primary: Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, // #000000
    text_tab: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.6784314 }, // #000000AD
    text_secondary: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.5019608 }, // #00000080
    text_tertiary: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.34901962 }, // #00000059
    icon: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.7764706 }, // #000000C6
    icon_disabled: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.3019608 }, // #0000004D
    mark: Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, // #000000
    tab_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.55 }, // rgba(255,255,255,0.55)
    tab_pressed: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.7 }, // rgba(255,255,255,0.7)
    tab_selected: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.7 }, // rgba(255,255,255,0.7)
    tab_selected_text: Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, // #000000
    tab_selected_border: [
        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.98 }, // rgba(255,255,255,0.98)
        Color { r: 0.0, g: 0.0, b: 0.0, a: 0.06 }, // rgba(0,0,0,0.06)
    ],
    tab_selected_shadow: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    tab_selected_shadow_radius: 12.5,
    pinned_resting: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.05 }, // rgba(0,0,0,0.05)
    pinned_resting_stroke: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.2 }, // rgba(0,0,0,0.2)
    pinned_selected_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.7 }, // rgba(255,255,255,0.7)
    pinned_selected_rim: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    pinned_selected_outline: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.98 }, // rgba(255,255,255,0.98)
    toolbar_hover: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.06 }, // rgba(0,0,0,0.06)
    toolbar_pressed: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.1 }, // rgba(0,0,0,0.1)
    url_pill: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.05 }, // rgba(0,0,0,0.05)
    panel: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    panel_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.1 }, // rgba(0,0,0,0.1)
    panel_shadow_opacity: 0.18,
    scrim: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.15 }, // rgba(0,0,0,0.15)
    row_selected: Color { r: 0.0047769533, g: 0.009134059, b: 0.02518686, a: 0.08 }, // rgba(15,24,44,0.08)
    row_hover: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.07 }, // rgba(0,0,0,0.07)
    command_bar_selected: Color { r: 0.0047769533, g: 0.009134059, b: 0.02518686, a: 0.08 }, // rgba(15,24,44,0.08)
    command_bar_hover: Color { r: 0.0047769533, g: 0.009134059, b: 0.02518686, a: 0.05 }, // rgba(15,24,44,0.05)
    selection: Color { r: 0.18782078, g: 0.20507874, b: 0.23839757, a: 0.4 }, // rgba(120,125,134,0.4)
    placeholder: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.4 }, // #00000066
    chip_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    chip_text: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.6 }, // #00000099
    go_button: Color { r: 0.0047769533, g: 0.009134059, b: 0.02518686, a: 1.0 }, // #0F182C
    go_button_hover: Color { r: 0.010960094, g: 0.019382361, b: 0.051269457, a: 1.0 }, // #1B2640
    go_button_pressed: Color { r: 0.019382361, g: 0.030713445, b: 0.06847817, a: 1.0 }, // #26314A
    go_button_idle: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.06 }, // rgba(0,0,0,0.06)
    ntp_bar_solid: Color { r: 0.9911021, g: 1.0, b: 1.0, a: 1.0 }, // #FEFFFF
    ntp_bar_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.07 }, // rgba(0,0,0,0.07)
    accent: Color { r: 0.12477182, g: 0.30054379, b: 0.9734453, a: 1.0 }, // #6395FC
    favicon_tile: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.13 }, // rgba(0,0,0,0.13)
    drop_zone_fill: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.04 }, // rgba(0,0,0,0.04)
    popover_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.96 }, // rgba(255,255,255,0.96)
    popover_tint: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.7 }, // rgba(255,255,255,0.7)
    popover_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    popover_row_pressed: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.1 }, // rgba(0,0,0,0.1)
    prompt_fill: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.06 }, // rgba(0,0,0,0.06)
    prompt_fill_hover: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.09 }, // rgba(0,0,0,0.09)
    prompt_fill_pressed: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    toggle_off: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    tooltip_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    tooltip_ring: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    tooltip_text: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.85 }, // rgba(0,0,0,0.85)
    on_primary: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    ring_radio_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    ring_radio_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.2 }, // rgba(0,0,0,0.2)
    ring_radio_on: Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, // #000000
    hud_close_fill: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.2 }, // #00000033
    hud_close_hover: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.3019608 }, // #0000004D
    hud_close_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.078431375 }, // #00000014
    hud_close_glyph: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.9019608 }, // #FFFFFFE6
    group_fill: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.028 }, // rgba(0,0,0,0.028)
    group_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.07 }, // rgba(0,0,0,0.07)
    control: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    control_hover: Color { r: 0.9301109, g: 0.9301109, b: 0.9301109, a: 1.0 }, // #F7F7F7
    control_pressed: Color { r: 0.8307699, g: 0.8307699, b: 0.8307699, a: 1.0 }, // #EBEBEB
    control_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.14 }, // rgba(0,0,0,0.14)
    field: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    field_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.14 }, // rgba(0,0,0,0.14)
    switch_off: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.1 }, // rgba(0,0,0,0.1)
    knob_border: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }, // rgba(0,0,0,0.12)
    form_accent: Color { r: 0.0, g: 0.19461784, b: 1.0, a: 1.0 }, // #007AFF
    form_accent_pressed: Color { r: 0.0, g: 0.116970666, b: 0.63075715, a: 1.0 }, // #0060D0
    on_accent: Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, // #FFFFFF
    destructive: Color { r: 1.0, g: 0.04373503, b: 0.029556835, a: 1.0 }, // #FF3B30
    warning: Color { r: 1.0, g: 0.30054379, b: 0.0, a: 1.0 }, // #FF9500
    success: Color { r: 0.034339808, g: 0.57112485, b: 0.099898726, a: 1.0 }, // #34C759
    search_flash: Color { r: 0.0, g: 0.19461784, b: 1.0, a: 0.16 }, // rgba(0,122,255,0.16)
    badge_fill: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.15 }, // rgba(0,0,0,0.15)
    chip_fill: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.06 }, // rgba(0,0,0,0.06)
    progress_track: Color { r: 0.6172066, g: 0.6795425, b: 0.7991027, a: 1.0 }, // #CED7E7
    toast_fill: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.92 }, // rgba(255,255,255,0.92)
};

/// Every colour role with its Ardia key, in the order of `darkRoles`; a two-colour role gives two rows with
/// the suffix `1` and `2`. For a gallery that draws every role.
pub fn colors(roles: &ColorRoles) -> Vec<(&'static str, Color)> {
    vec![
        ("card", roles.card),
        ("cardEdge", roles.card_edge),
        ("divider", roles.divider),
        ("textPrimary", roles.text_primary),
        ("textTab", roles.text_tab),
        ("textSecondary", roles.text_secondary),
        ("textTertiary", roles.text_tertiary),
        ("icon", roles.icon),
        ("iconDisabled", roles.icon_disabled),
        ("mark", roles.mark),
        ("tabHover", roles.tab_hover),
        ("tabPressed", roles.tab_pressed),
        ("tabSelected", roles.tab_selected),
        ("tabSelectedText", roles.tab_selected_text),
        ("tabSelectedBorder1", roles.tab_selected_border[0]),
        ("tabSelectedBorder2", roles.tab_selected_border[1]),
        ("tabSelectedShadow", roles.tab_selected_shadow),
        ("pinnedResting", roles.pinned_resting),
        ("pinnedRestingStroke", roles.pinned_resting_stroke),
        ("pinnedSelectedFill", roles.pinned_selected_fill),
        ("pinnedSelectedRim", roles.pinned_selected_rim),
        ("pinnedSelectedOutline", roles.pinned_selected_outline),
        ("toolbarHover", roles.toolbar_hover),
        ("toolbarPressed", roles.toolbar_pressed),
        ("urlPill", roles.url_pill),
        ("panel", roles.panel),
        ("panelBorder", roles.panel_border),
        ("scrim", roles.scrim),
        ("rowSelected", roles.row_selected),
        ("rowHover", roles.row_hover),
        ("commandBarSelected", roles.command_bar_selected),
        ("commandBarHover", roles.command_bar_hover),
        ("selection", roles.selection),
        ("placeholder", roles.placeholder),
        ("chipBorder", roles.chip_border),
        ("chipText", roles.chip_text),
        ("goButton", roles.go_button),
        ("goButtonHover", roles.go_button_hover),
        ("goButtonPressed", roles.go_button_pressed),
        ("goButtonIdle", roles.go_button_idle),
        ("ntpBarSolid", roles.ntp_bar_solid),
        ("ntpBarBorder", roles.ntp_bar_border),
        ("accent", roles.accent),
        ("faviconTile", roles.favicon_tile),
        ("dropZoneFill", roles.drop_zone_fill),
        ("popoverFill", roles.popover_fill),
        ("popoverTint", roles.popover_tint),
        ("popoverBorder", roles.popover_border),
        ("popoverRowPressed", roles.popover_row_pressed),
        ("promptFill", roles.prompt_fill),
        ("promptFillHover", roles.prompt_fill_hover),
        ("promptFillPressed", roles.prompt_fill_pressed),
        ("toggleOff", roles.toggle_off),
        ("tooltipFill", roles.tooltip_fill),
        ("tooltipRing", roles.tooltip_ring),
        ("tooltipText", roles.tooltip_text),
        ("onPrimary", roles.on_primary),
        ("ringRadioFill", roles.ring_radio_fill),
        ("ringRadioBorder", roles.ring_radio_border),
        ("ringRadioOn", roles.ring_radio_on),
        ("hudCloseFill", roles.hud_close_fill),
        ("hudCloseHover", roles.hud_close_hover),
        ("hudCloseBorder", roles.hud_close_border),
        ("hudCloseGlyph", roles.hud_close_glyph),
        ("groupFill", roles.group_fill),
        ("groupBorder", roles.group_border),
        ("control", roles.control),
        ("controlHover", roles.control_hover),
        ("controlPressed", roles.control_pressed),
        ("controlBorder", roles.control_border),
        ("field", roles.field),
        ("fieldBorder", roles.field_border),
        ("switchOff", roles.switch_off),
        ("knobBorder", roles.knob_border),
        ("formAccent", roles.form_accent),
        ("formAccentPressed", roles.form_accent_pressed),
        ("onAccent", roles.on_accent),
        ("destructive", roles.destructive),
        ("warning", roles.warning),
        ("success", roles.success),
        ("searchFlash", roles.search_flash),
        ("badgeFill", roles.badge_fill),
        ("chipFill", roles.chip_fill),
        ("progressTrack", roles.progress_track),
        ("toastFill", roles.toast_fill),
    ]
}
