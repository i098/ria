// Ported from ardia apps/browser/src/components/onboarding/LayoutSteps.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use ria_state::settings::{
    Settings, SettingsAddressBar as A, SettingsCommandBarPlacement as C, SettingsTabLayout as T,
};

use super::questions::{Preset, new_tab_position_options, style_of, tidy_label};

fn layout(tabs: T, address: A, cmdl: C) -> Settings {
    Settings {
        tab_layout: tabs,
        address_bar: address,
        command_bar_placement: cmdl,
        ..Settings::default()
    }
}

#[test]
fn the_style_tag_names_the_matching_preset_or_says_your_mix() {
    let dia = Preset::Dia;
    assert_eq!(
        style_of(&layout(T::Sidebar, A::Sidebar, C::Centred), dia),
        "Arc-style"
    );
    assert_eq!(
        style_of(&layout(T::Sidebar, A::Toolbar, C::Field), dia),
        "Dia-style"
    );
    assert_eq!(
        style_of(&layout(T::Sidebar, A::Sidebar, C::Field), dia),
        "Your mix"
    );
    assert_eq!(
        style_of(
            &layout(T::Top, A::Sidebar, C::Field),
            Preset::Classic("Chrome")
        ),
        "Chrome-style",
        "the top layout does not compare the address bar"
    );
    assert_eq!(
        style_of(&layout(T::Top, A::Toolbar, C::Field), dia),
        "Your mix"
    );
}

#[test]
fn new_tab_positions_read_right_and_left_along_the_top() {
    let titles = |top| -> Vec<String> {
        new_tab_position_options(top)
            .into_iter()
            .map(|o| o.title)
            .collect()
    };
    assert_eq!(
        titles(true),
        ["On the right", "On the left", "Next to the current tab"]
    );
    assert_eq!(
        titles(false),
        ["At the bottom", "At the top", "Below the current tab"]
    );
}

#[test]
fn the_tidy_label_spells_out_the_first_chip_and_custom_values() {
    assert_eq!(tidy_label(12.0 * 60.0), "12 hours");
    assert_eq!(tidy_label(24.0 * 60.0), "1 day");
    assert_eq!(tidy_label(90.0), "90 minutes");
}
