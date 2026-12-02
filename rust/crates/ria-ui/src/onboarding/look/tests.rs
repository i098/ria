// Ported from ardia apps/browser/src/components/onboarding/LookStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use ria_state::settings::SettingsInterfaceStyle as Style;
use ria_state::shared::profile_look::ProfileColor;

use super::look_step::{
    accent, color_picked, frame_from_slider, frame_picked, style_picked, tint_amount,
};
use crate::settings::theme::placeholder::{placeholder_theme, preset};

#[test]
fn the_frame_picked_line_is_empty_for_the_default_and_names_edge_to_edge_and_other_widths() {
    assert!(frame_picked(9.0).is_empty(), "9 pt is PAGE_FRAME.default");
    assert_eq!(frame_picked(0.0), ["Edge-to-edge page"]);
    assert_eq!(frame_picked(4.0), ["Page frame 4 pt"]);
}

#[test]
fn the_thickness_slider_maps_to_whole_points_up_to_the_maximum() {
    assert_eq!(frame_from_slider(0.0), 0.0);
    assert_eq!(frame_from_slider(0.34), 4.0, "0.34 × 12 = 4.08");
    assert_eq!(frame_from_slider(1.0), 12.0);
}

#[test]
fn the_tint_amount_rounds_to_two_decimals_and_the_picked_line_shows_percent() {
    assert_eq!(tint_amount(0.456), 0.46);
    assert_eq!(tint_amount(0.004), 0.0);
    assert_eq!(
        style_picked(Style::Glass, true, 0.46),
        ["Glass tinted 46 %"]
    );
    assert!(style_picked(Style::Glass, false, 0.46).is_empty());
    assert_eq!(style_picked(Style::Classic, true, 0.46), ["Classic style"]);
}

#[test]
fn the_color_picked_line_names_the_theme_and_marks_an_edit() {
    assert_eq!(color_picked(Some("Blue"), false), ["Blue theme"]);
    assert_eq!(color_picked(Some("Blue"), true), ["Blue theme, edited"]);
    assert!(color_picked(None, false).is_empty());
}

#[test]
fn the_preview_accent_is_the_swatch_of_the_color_unless_a_theme_gives_its_own() {
    assert_eq!(
        accent(None, Some(ProfileColor::Blue)),
        preset(ProfileColor::Blue).swatch
    );
    assert_eq!(accent(None, None), preset(ProfileColor::Plum).swatch);
    assert_ne!(
        accent(Some(&placeholder_theme()), Some(ProfileColor::Blue)),
        preset(ProfileColor::Blue).swatch,
        "an edited theme wins over the color"
    );
}
