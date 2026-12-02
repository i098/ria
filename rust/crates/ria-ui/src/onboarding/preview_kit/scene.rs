// Ported from ardia apps/browser/src/components/onboarding/previews/scene.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The inputs of a preview scene and the ids of the previews.
//!
//! Changes from Ardia:
//! - A scene gets its progress as a number (`p`, from [`super::timeline::Demo`]) instead of an `Animated.Value`.
//! - The preview ids of `state/onboarding/previewIds.ts` live here as [`PreviewId`], as issue #229 asks.

use std::rc::Rc;

use rune::{Color, El};

use super::geometry::Geo;
use super::look::Look;
use crate::ui::theme::BasePalette;

/// `SceneOpts` (scene.ts:7).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneOpts {
    pub address_in_sidebar: bool,
    pub system_dark: bool,
    pub accent: Color,
    pub palette: Option<BasePalette>,
}

/// `SceneProps` (scene.ts:8).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneProps {
    pub g: Geo,
    pub look: Rc<Look>,
    /// The scene progress, 0 to 1.
    pub p: f32,
    pub opts: SceneOpts,
}

/// `Scene` (scene.ts:9).
pub type Scene = fn(&SceneProps) -> El;

macro_rules! preview_ids {
    ($($variant:ident => $id:literal,)*) => {
        /// `PreviewId` (`state/onboarding/previewIds.ts:1-29`).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum PreviewId {
            $($variant,)*
        }

        /// `PREVIEW_IDS` (`state/onboarding/previewIds.ts:31-60`), in Ardia's order.
        pub const PREVIEW_IDS: &[PreviewId] = &[$(PreviewId::$variant,)*];

        impl PreviewId {
            /// The id as Ardia writes it.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(PreviewId::$variant => $id,)*
                }
            }

            pub fn parse(id: &str) -> Option<PreviewId> {
                match id {
                    $($id => Some(PreviewId::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

preview_ids! {
    TabsSidebar => "tabs-sidebar",
    TabsTop => "tabs-top",
    AddressToolbar => "address-toolbar",
    AddressSidebar => "address-sidebar",
    CmdlField => "cmdl-field",
    CmdlCentred => "cmdl-centred",
    NewtabPage => "newtab-page",
    NewtabCommandbar => "newtab-commandbar",
    NewtabposBottom => "newtabpos-bottom",
    NewtabposTop => "newtabpos-top",
    NewtabposNext => "newtabpos-next",
    TidyKeep => "tidy-keep",
    TidyAuto => "tidy-auto",
    QuitRestore => "quit-restore",
    QuitFresh => "quit-fresh",
    WindowsSeparate => "windows-separate",
    WindowsShared => "windows-shared",
    AppearanceAuto => "appearance-auto",
    AppearanceLight => "appearance-light",
    AppearanceDark => "appearance-dark",
    StyleGlass => "style-glass",
    StyleClassic => "style-classic",
    SitecolorOn => "sitecolor-on",
    SitecolorOff => "sitecolor-off",
    BlockOn => "block-on",
    BlockOff => "block-off",
    LinksLittle => "links-little",
    LinksTab => "links-tab",
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_ids_round_trip_in_ardias_order() {
        assert_eq!(PREVIEW_IDS.len(), 28);
        assert_eq!(PREVIEW_IDS[0].as_str(), "tabs-sidebar");
        assert_eq!(PREVIEW_IDS[27].as_str(), "links-tab");
        for id in PREVIEW_IDS {
            assert_eq!(PreviewId::parse(id.as_str()), Some(*id));
        }
        assert_eq!(PreviewId::parse("style-frosted"), None);
    }
}
