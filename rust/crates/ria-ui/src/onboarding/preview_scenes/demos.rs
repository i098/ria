// Ported from ardia apps/browser/src/components/onboarding/previews/demos.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scene and clock length of each preview id.
//!
//! Changes from Ardia:
//! - `DEMOS` is a `match` in [`demo_for`] instead of a record, so a new id cannot miss its scene.
//! - [`sample_scene_options`] is the placeholder input of issue #242: the address in the toolbar, plum and the
//!   built-in palette. Later it reads `state/settings`, `state/profiles` and `state/config`.

use super::blocking_scenes::{block_off, block_on};
use super::command_bar_scenes::{
    cmdl_centred, cmdl_field, new_tab_at_bottom, new_tab_at_next, new_tab_at_top,
    new_tab_opens_bar, new_tab_opens_page,
};
use super::lifecycle_scenes::{
    quit_fresh, quit_restore, tidy_auto, tidy_keep, windows_separate, windows_shared,
};
use super::link_scenes::{links_little, links_tab};
use super::look_scenes::{
    appearance_auto, appearance_dark, appearance_light, site_color_off, site_color_on,
};
use super::style_scenes::{style_classic, style_glass};
use super::tab_scenes::{address_sidebar, address_toolbar, tabs_sidebar, tabs_top};
use crate::onboarding::preview_kit::scene::{PreviewId, Scene, SceneOpts};
use crate::onboarding::preview_kit::tokens::scene_ms;
use crate::ui::theme::ProfileColor;
use crate::ui::theme::tokens::profile_color_spec;

/// One entry of `DEMOS` (demos.ts:12): the scene and its clock length in milliseconds. A
/// [`crate::onboarding::preview_kit::timeline::Demo`] of `duration` drives its progress.
#[derive(Clone, Copy, Debug)]
pub struct SceneDemo {
    pub duration: f32,
    pub scene: Scene,
}

const fn demo(duration: f32, scene: Scene) -> SceneDemo {
    SceneDemo { duration, scene }
}

/// `DEMOS[id]` (demos.ts:12-41).
pub fn demo_for(id: PreviewId) -> SceneDemo {
    use PreviewId as P;
    match id {
        P::TabsSidebar => demo(scene_ms::TABS, tabs_sidebar),
        P::TabsTop => demo(scene_ms::TABS, tabs_top),
        P::AddressToolbar => demo(scene_ms::ADDRESS, address_toolbar),
        P::AddressSidebar => demo(scene_ms::ADDRESS, address_sidebar),
        P::CmdlField => demo(scene_ms::COMMAND_BAR, cmdl_field),
        P::CmdlCentred => demo(scene_ms::COMMAND_BAR, cmdl_centred),
        P::NewtabPage => demo(scene_ms::NEW_TAB, new_tab_opens_page),
        P::NewtabCommandbar => demo(scene_ms::NEW_TAB, new_tab_opens_bar),
        P::NewtabposBottom => demo(scene_ms::NEW_TAB_POSITION, new_tab_at_bottom),
        P::NewtabposTop => demo(scene_ms::NEW_TAB_POSITION, new_tab_at_top),
        P::NewtabposNext => demo(scene_ms::NEW_TAB_POSITION, new_tab_at_next),
        P::TidyKeep => demo(scene_ms::TIDY, tidy_keep),
        P::TidyAuto => demo(scene_ms::TIDY, tidy_auto),
        P::QuitRestore => demo(scene_ms::QUIT, quit_restore),
        P::QuitFresh => demo(scene_ms::QUIT, quit_fresh),
        P::WindowsSeparate => demo(scene_ms::WINDOWS, windows_separate),
        P::WindowsShared => demo(scene_ms::WINDOWS, windows_shared),
        P::AppearanceAuto => demo(scene_ms::APPEARANCE, appearance_auto),
        P::AppearanceLight => demo(scene_ms::APPEARANCE, appearance_light),
        P::AppearanceDark => demo(scene_ms::APPEARANCE, appearance_dark),
        P::StyleGlass => demo(scene_ms::STYLE, style_glass),
        P::StyleClassic => demo(scene_ms::STYLE, style_classic),
        P::SitecolorOn => demo(scene_ms::SITE_COLOR, site_color_on),
        P::SitecolorOff => demo(scene_ms::SITE_COLOR, site_color_off),
        P::BlockOn => demo(scene_ms::BLOCK, block_on),
        P::BlockOff => demo(scene_ms::BLOCK, block_off),
        P::LinksLittle => demo(scene_ms::LINKS, links_little),
        P::LinksTab => demo(scene_ms::LINKS, links_tab),
    }
}

/// The placeholder scene options: the address placement `address_in_sidebar`, the system appearance
/// `system_dark`, the plum profile accent and the built-in palette.
pub fn sample_scene_options(address_in_sidebar: bool, system_dark: bool) -> SceneOpts {
    SceneOpts {
        address_in_sidebar,
        system_dark,
        accent: profile_color_spec(ProfileColor::Plum).swatch,
        palette: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::onboarding::preview_kit::scene::PREVIEW_IDS;

    #[test]
    fn every_preview_id_has_ardias_clock_length() {
        let total: f32 = PREVIEW_IDS.iter().map(|&id| demo_for(id).duration).sum();
        // demos.ts: each id at its scene length, from tabs (2 × 1200) to links (2 × 1500).
        assert_eq!(total, 36_100.0);
        assert_eq!(demo_for(PreviewId::TidyAuto).duration, 1500.0);
        assert_eq!(demo_for(PreviewId::NewtabposNext).duration, 1100.0);
    }
}
