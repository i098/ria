// Ported from ardia apps/browser/src/components/onboarding/previews/Gallery.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The animated scenes of the onboarding choices (`components/onboarding/previews/scenes` and `demos.ts` of
//! Ardia), and [`frames`]: the frames page of Ardia's development gallery, each scene at four points of its clock.
//!
//! Changes from Ardia:
//! - Ardia's gallery is a settings sheet with pages. Ria shows the frames page as [`view`] until the preview
//!   window (issue #259) takes the gallery route.

pub mod blocking_scenes;
pub mod command_bar_scenes;
pub mod demos;
pub mod lifecycle_scenes;
pub mod link_scenes;
pub mod look_scenes;
pub mod scene_parts;
pub mod style_scenes;
pub mod tab_scenes;

use rune::{Cx, El, ScrollSpec, col, el, row, text, tok};

use crate::host::Host;
use crate::onboarding::preview_kit::geometry::{HAIRLINE, geo};
use crate::onboarding::preview_kit::look::{look_for, pick};
use crate::onboarding::preview_kit::scene::{PREVIEW_IDS, PreviewId, SceneOpts, SceneProps};
use crate::onboarding::preview_kit::tokens::{hx, mock_ink};
use crate::ui::theme::{RadiusName, radius, space};
use demos::{demo_for, sample_scene_options};

/// `FRAME_POINTS` (Gallery.tsx:28): the progress of each frame.
const FRAME_POINTS: [f32; 4] = [0.2, 0.4, 0.65, 1.0];
/// `FRAME` (Gallery.tsx:30): the size of one frame in points.
const FRAME: (f32, f32) = (186.0, 130.0);

/// `FixedFrame` (Gallery.tsx:58-68): scene `id` held at progress `at`.
fn fixed_frame(id: PreviewId, at: f32, dark: bool, opts: &SceneOpts) -> El {
    let g = geo(FRAME.0, FRAME.1);
    let look = look_for(dark, opts.accent, opts.palette.as_ref());
    let edge = hx(pick(&look, mock_ink::FRAME_EDGE));
    let props = SceneProps {
        g,
        look,
        p: at,
        opts: opts.clone(),
    };
    el().size(FRAME.0, FRAME.1)
        .radius(radius(RadiusName::Tile))
        .clip_rounded(radius(RadiusName::Tile))
        .border(HAIRLINE, edge)
        .child((demo_for(id).scene)(&props))
}

/// `FramesPage` (Gallery.tsx:70-90) over every preview id: a caption with the clock times, and the four frames.
pub fn frames(dark: bool, address_in_sidebar: bool) -> El {
    let theme = tok::theme(dark);
    let opts = sample_scene_options(address_in_sidebar, dark);
    col().gap(space::S).children(PREVIEW_IDS.iter().map(|&id| {
        let ms = demo_for(id).duration;
        let times: Vec<String> = FRAME_POINTS
            .iter()
            .map(|f| format!("{}", (f * ms).round()))
            .collect();
        let place = if address_in_sidebar {
            " · sidebar address"
        } else {
            ""
        };
        let caption = format!(
            "{} · {ms} ms · {} ms{place}",
            id.as_str(),
            times.join(" / ")
        );
        col()
            .gap(space::XXS)
            .child(text(caption).font(tok::type_::LABEL).color(theme.text))
            .child(
                row()
                    .gap(space::M)
                    .children(FRAME_POINTS.map(|at| fixed_frame(id, at, dark, &opts))),
            )
    }))
}

/// The frames page with the address in the toolbar, then in the sidebar, scrolling.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let dark = cx.system_dark();
    col()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .min_h(0.0)
        .child(
            col()
                .gap(space::XL)
                .padding(space::XL)
                .child(frames(dark, false))
                .child(frames(dark, true)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_draws_through_its_clock_in_both_placements() {
        for sidebar in [false, true] {
            for dark in [false, true] {
                let opts = sample_scene_options(sidebar, dark);
                for &id in PREVIEW_IDS {
                    for at in [0.0, 0.5, 1.0] {
                        fixed_frame(id, at, dark, &opts);
                    }
                }
            }
        }
    }
}
